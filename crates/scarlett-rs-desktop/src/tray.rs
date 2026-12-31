use crate::settings::{Icon, Settings};
use ksni::{
    blocking::{Handle, TrayMethods},
    menu::*,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, Sender},
};
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Open,
    Hide,
    Quit,
    Volume,
    Settings,
    Start,
    Wheel(i32),
    Mute,
}
#[derive(Clone, Copy, PartialEq, Default)]
pub struct State {
    pub prefs: Settings,
    pub sim: bool,
    pub start: bool,
    pub live: bool,
    pub mute: [bool; 2],
    pub gain: [i32; 2],
}
struct Item {
    online: Arc<AtomicBool>,
    state: State,
    tx: Sender<Action>,
}
impl Item {
    fn send(&self, a: Action) {
        let _ = self.tx.send(a);
    }
}
impl ksni::Tray for Item {
    fn id(&self) -> String {
        if crate::gtk() {
            return if self.state.sim {
                "scarlett-rs-sim"
            } else {
                "scarlett-rs"
            }
            .into();
        }
        if self.state.sim {
            "scarlett-rs-simulator"
        } else {
            "scarlett-rs-egui"
        }
        .into()
    }
    fn title(&self) -> String {
        if crate::gtk() {
            return if self.state.sim {
                "scarlett-rs · GTK Simulator"
            } else {
                "scarlett-rs · GTK"
            }
            .into();
        }
        if self.state.sim {
            "scarlett-rs · egui Simulator"
        } else {
            "scarlett-rs · egui"
        }
        .into()
    }
    fn activate(&mut self, _: i32, _: i32) {
        self.send(Action::Open)
    }
    fn secondary_activate(&mut self, _: i32, _: i32) {
        self.send(Action::Mute)
    }
    fn scroll(&mut self, d: i32, o: ksni::Orientation) {
        if matches!(o, ksni::Orientation::Vertical) && d != 0 {
            self.send(Action::Wheel(d.signum()))
        }
    }
    fn watcher_online(&self) {
        self.online.store(true, Ordering::Release);
    }
    fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
        self.online.store(false, Ordering::Release);
        self.send(Action::Open);
        true
    }
    fn icon_name(&self) -> String {
        if self.state.prefs.icon != Icon::Speaker {
            return String::new();
        }
        if self.state.mute == [true, true] {
            "audio-volume-muted-symbolic"
        } else {
            "audio-volume-high-symbolic"
        }
        .into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let white = self.state.prefs.icon == Icon::White;
        if self.state.prefs.icon == Icon::Speaker {
            return vec![];
        }
        let mut data = Vec::with_capacity(4096);
        for y in 0i32..32 {
            for x in 0i32..32 {
                let rail = [(9, 13), (16, 20), (23, 12)].iter().any(|&(a, b)| {
                    (x - a).abs() <= 1 && (7..25).contains(&y)
                        || (x - a).abs() <= 3 && (y - b).abs() <= 2
                });
                let inside = (x - x.clamp(7, 24)).pow(2) + (y - y.clamp(9, 22)).pow(2) <= 36;
                data.extend(if rail {
                    [255, 255, 255, 255]
                } else if inside && !white {
                    [255, 211, 46, 72]
                } else {
                    [0; 4]
                });
            }
        }
        vec![ksni::Icon {
            width: 32,
            height: 32,
            data,
        }]
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        let s = self.state;
        let l = s.prefs.language;
        let button = |name: &str, a| {
            StandardItem {
                label: name.into(),
                activate: Box::new(move |t: &mut Self| t.send(a)),
                ..Default::default()
            }
            .into()
        };
        let check = |name: &str, a, checked| {
            CheckmarkItem {
                label: name.into(),
                checked,
                activate: Box::new(move |t: &mut Self| t.send(a)),
                ..Default::default()
            }
            .into()
        };
        let gain = if s.live {
            format!("L {}   R {} dB", s.gain[0], s.gain[1])
        } else {
            l.text("Read only", "Nur lesen").into()
        };
        let mute = if s.mute[0] != s.mute[1] {
            l.text(
                "Mute monitors (mixed)",
                "Monitore stummschalten (teilweise)",
            )
        } else {
            l.text("Mute monitors", "Monitore stummschalten")
        };
        let mut menu = vec![
            button(
                &format!("{} · {}", self.title(), l.text("Open", "Öffnen")),
                Action::Open,
            ),
            button(l.text("Hide window", "Fenster ausblenden"), Action::Hide),
            MenuItem::Separator,
            button(
                &format!("{}   {gain}", l.text("Monitor volume", "Monitorlautstärke")),
                Action::Volume,
            ),
            check(mute, Action::Mute, s.mute == [true, true]),
            MenuItem::Separator,
            button(l.text("Settings", "Einstellungen"), Action::Settings),
        ];
        if !s.sim {
            menu.push(check(
                l.text("Start at login", "Bei Anmeldung starten"),
                Action::Start,
                s.start,
            ));
        }
        menu.push(button(l.text("Quit", "Beenden"), Action::Quit));
        menu
    }
}
pub struct Tray {
    online: Arc<AtomicBool>,
    handle: Option<Handle<Item>>,
    last: State,
    pub rx: Receiver<Action>,
}
impl Drop for Tray {
    fn drop(&mut self) {
        if let Some(h) = self.handle.take() {
            h.shutdown().wait();
        }
    }
}
impl Tray {
    pub fn new(state: State) -> Self {
        let (tx, rx) = mpsc::channel();
        // Stay subscribed when the desktop starts the watcher after login.
        // Never hide the mixer until a watcher is available.
        let online = Arc::new(AtomicBool::new(true));
        let handle = Item {
            state,
            tx,
            online: online.clone(),
        }
        .assume_sni_available(true)
        .spawn()
        .map_err(|e| eprintln!("Tray unavailable: {e}"))
        .ok();
        Self {
            handle,
            online,
            rx,
            last: state,
        }
    }
    pub fn available(&self) -> bool {
        self.online.load(Ordering::Acquire) && self.handle.as_ref().is_some_and(|h| !h.is_closed())
    }
    pub fn sync(&mut self, state: State) {
        if state != self.last
            && let Some(h) = &self.handle
        {
            h.update(|t| t.state = state);
            self.last = state;
        }
    }
}
#[test]
fn gestures_and_icons() {
    use ksni::Tray as _;
    let (tx, rx) = mpsc::channel();
    let mut t = Item {
        state: State::default(),
        online: Arc::default(),
        tx,
    };
    t.scroll(120, ksni::Orientation::Vertical);
    t.scroll(-1, ksni::Orientation::Vertical);
    t.scroll(1, ksni::Orientation::Horizontal);
    t.secondary_activate(0, 0);
    assert_eq!(
        rx.try_iter().collect::<Vec<_>>(),
        [Action::Wheel(1), Action::Wheel(-1), Action::Mute]
    );
    assert_eq!(t.icon_pixmap()[0].data.len(), 4096);
    t.state.prefs.icon = Icon::Speaker;
    t.state.mute = [true, true];
    assert!(t.icon_name().contains("muted"));
}

#[test]
fn desktop_watcher_loss_keeps_the_service_alive_and_reopens_the_mixer() {
    use ksni::Tray as _;
    let (tx, rx) = mpsc::channel();
    let t = Item {
        state: State::default(),
        tx,
        online: Arc::default(),
    };
    t.watcher_online();
    assert!(t.online.load(Ordering::Acquire));
    assert!(t.watcher_offline(ksni::OfflineReason::No));
    assert!(!t.online.load(Ordering::Acquire));
    assert_eq!(rx.try_recv().unwrap(), Action::Open);
    t.watcher_online();
    assert!(t.online.load(Ordering::Acquire));
}
