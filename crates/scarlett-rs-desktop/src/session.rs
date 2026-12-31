use scarlett_rs_core::{Backend, Edit, Mixer, Profile, Result, Simulator, commit, connect};
use std::{
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, Instant},
};

pub enum Command {
    Select(&'static Profile),
    Arm,
    Edit(Edit),
    Reload,
}
#[derive(Default)]
pub struct Session {
    pub startup: Option<crate::settings::StartupControl>,
    pub mixer: Option<Mixer>,
    pub live: bool,
    pub message: String,
    pub pending: Option<Command>,
    pub generation: u64,
}
pub type Shared = Arc<(Mutex<Session>, Condvar)>;
pub fn start(sim: Option<&'static Profile>) -> Shared {
    let session = Shared::default();
    let shared = session.clone();
    thread::spawn(move || {
        loop {
            if let Err(e) = run(&shared, sim) {
                let mut s = shared.0.lock().unwrap();
                s.pending = None;
                s.live = false;
                s.mixer = None;
                s.startup = None;
                s.message = e;
                shared.1.notify_all();
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
    session
}
fn arm(dev: &mut dyn Backend, mixer: &Mixer) -> Result<()> {
    if !dev.state()?.same_controls(&mixer.effective()) {
        return Err("Controls changed. Reconnecting read-only.".into());
    }
    dev.enable()
}

fn arm_on_start(
    dev: &mut dyn Backend,
    mixer: &Mixer,
    generation: u64,
    enabled: bool,
) -> Result<bool> {
    if generation != 0 || !enabled {
        return Ok(false);
    }
    arm(dev, mixer)?;
    Ok(true)
}

fn run(shared: &Shared, sim: Option<&'static Profile>) -> Result<()> {
    let mut dev: Box<dyn Backend> = if let Some(p) = sim {
        Box::new(Simulator::new(p))
    } else {
        Box::new(connect()?)
    };
    let sim = sim.is_some();
    let mut path = dev
        .recovery_key()
        .map(|id| crate::settings::data().join(format!("listen-{id}.json")));
    let mut mixer = crate::recovery::load(path.as_deref(), dev.state()?);
    let mut last = Instant::now();
    let mut lease = if !sim && mixer.isolated() {
        Some(crate::settings::control_lock().map_err(|e| e.to_string())?)
    } else {
        None
    };
    {
        let mut s = shared.0.lock().unwrap();
        s.pending = None;
        s.startup = dev
            .recovery_key()
            .map(|key| crate::settings::StartupControl::for_device(&key));
        let enabled = s.startup.as_ref().is_some_and(|pref| pref.enabled);
        let generation = s.generation;
        // Consume the startup opportunity even if opening writable access fails.
        s.generation += 1;
        s.live = false;
        s.live = sim || arm_on_start(dev.as_mut(), &mixer, generation, enabled)?;
        s.message.clear();
    }
    loop {
        let mut s = shared.0.lock().unwrap();
        match s.pending.take() {
            Some(Command::Select(profile)) if sim => {
                dev = Box::new(Simulator::new(profile));
                mixer = Mixer::new(dev.state()?);
                s.message.clear();
                s.generation += 1;
            }
            Some(Command::Arm) if !s.live => {
                arm(dev.as_mut(), &mixer)?;
                s.live = true;
                s.message.clear();
            }
            Some(Command::Edit(edit)) if s.live => {
                if !sim && lease.is_none() {
                    match crate::settings::control_lock() {
                        Ok(file) => lease = Some(file),
                        Err(e) => {
                            s.message = if e.kind() == std::io::ErrorKind::WouldBlock {
                                "Another mixer is writing or using mute/solo.".into()
                            } else {
                                e.to_string()
                            };
                            shared.1.notify_all();
                            continue;
                        }
                    }
                }
                match commit(dev.as_mut(), &mixer, edit) {
                    Ok(new) => {
                        s.message.clear();
                        if !sim
                            && (mixer.isolated() || new.isolated())
                            && crate::recovery::save(path.as_deref(), &new).is_err()
                        {
                            s.message =
                                "Recovery unavailable. Keep the mixer open during mute or solo."
                                    .into();
                        }
                        mixer = new;
                    }
                    Err(e) => {
                        s.message = e;
                        shared.1.notify_all();
                        if !dev.state()?.same_controls(&mixer.effective()) {
                            s.live = false;
                            s.message
                                .push_str("  Controls changed. Reload and check levels.");
                        }
                    }
                }
                if !mixer.isolated() {
                    lease = None;
                }
            }
            Some(Command::Reload) => {
                if !sim {
                    dev = Box::new(connect()?);
                }
                s.startup = dev
                    .recovery_key()
                    .map(|key| crate::settings::StartupControl::for_device(&key));
                path = dev
                    .recovery_key()
                    .map(|id| crate::settings::data().join(format!("listen-{id}.json")));
                mixer = crate::recovery::load(path.as_deref(), dev.state()?);
                if !mixer.isolated() {
                    lease = None;
                }
                s.live = sim;
                s.message.clear();
                s.generation += 1;
            }
            _ => {}
        }
        if last.elapsed() >= Duration::from_millis(500) {
            let observed = dev.state()?;
            mixer.state.sync.clone_from(&observed.sync);
            if !observed.same_controls(&mixer.effective()) {
                let mut reconciled = mixer.clone();
                reconciled.state.gain.clone_from(&observed.gain);
                reconciled.state.pad.clone_from(&observed.pad);
                reconciled.state.mode.clone_from(&observed.mode);
                if !mixer.outputs.contains(&scarlett_rs_core::Listen::Solo) {
                    reconciled.state.mute.clone_from(&observed.mute);
                }
                if reconciled.effective().same_controls(&observed) {
                    mixer = reconciled;
                    s.message = "External monitor or input settings loaded.".into();
                } else if mixer.isolated() {
                    s.live = false;
                    s.message =
                        "External change during solo/mute. Reload adopts actual hardware gains."
                            .into();
                } else {
                    mixer = Mixer::new(observed);
                    s.generation += 1;
                    s.message = "External settings loaded. Routing preview reset.".into();
                }
            }

            last = Instant::now();
        }
        mixer.state.meters = dev.meters()?;
        s.mixer = Some(mixer.clone());
        shared.1.notify_all();
        drop(
            shared
                .1
                .wait_timeout_while(s, Duration::from_millis(40), |s| s.pending.is_none())
                .unwrap(),
        );
    }
}

#[test]
fn automatic_control_is_startup_only_and_checks_the_snapshot() {
    use scarlett_rs_core::{Change, Snapshot};
    struct Device(Simulator, usize);
    impl Backend for Device {
        fn state(&mut self) -> Result<Snapshot> {
            self.0.state()
        }
        fn meters(&mut self) -> Result<Vec<u16>> {
            self.0.meters()
        }
        fn enable(&mut self) -> Result<()> {
            self.1 += 1;
            Ok(())
        }
        fn set(&mut self, _: &Change) -> Result<()> {
            panic!("Startup must never write controls")
        }
    }
    let mut dev = Device(Simulator::default(), 0);
    let mut m = Mixer::new(dev.state().unwrap());
    assert!(!arm_on_start(&mut dev, &m, 0, false).unwrap());
    assert!(!arm_on_start(&mut dev, &m, 1, true).unwrap());
    assert_eq!(dev.1, 0);
    assert!(arm_on_start(&mut dev, &m, 0, true).unwrap());
    m.state.pad[0] = !m.state.pad[0];
    assert!(arm_on_start(&mut dev, &m, 0, true).is_err());
    assert_eq!(dev.1, 1);
}
