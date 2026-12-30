use mix66_core::{Backend, Edit, Mixer, Profile, Result, Simulator, commit, connect};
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
                s.message = e;
                shared.1.notify_all();
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
    session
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
    {
        let mut s = shared.0.lock().unwrap();
        s.pending = None;
        s.live = sim;
        s.message.clear();
        s.generation += 1;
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
                if !dev.state()?.same_controls(&mixer.effective()) {
                    return Err("Controls changed. Reconnecting read-only.".into());
                }
                dev.enable()?;
                s.live = true;
                s.message.clear();
            }
            Some(Command::Edit(edit)) if s.live => match commit(dev.as_mut(), &mixer, edit) {
                Ok(new) => {
                    s.message.clear();
                    if !sim
                        && (mixer.isolated() || new.isolated())
                        && crate::recovery::save(path.as_deref(), &new).is_err()
                    {
                        s.message =
                            "Recovery unavailable. Keep the mixer open during mute or solo.".into();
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
            },
            Some(Command::Reload) => {
                if !sim {
                    dev = Box::new(connect()?);
                }
                path = dev
                    .recovery_key()
                    .map(|id| crate::settings::data().join(format!("listen-{id}.json")));
                mixer = crate::recovery::load(path.as_deref(), dev.state()?);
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
                if !mixer.outputs.contains(&mix66_core::Listen::Solo) {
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
