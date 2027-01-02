use crate::settings::Settings;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Open,
    Hide,
    Quit,
    Volume,
    Settings,
    Updates,
    Start,
    Wheel(i32),
    Mute,
}
#[derive(Clone, Copy, PartialEq, Default)]
pub struct State {
    pub prefs: Settings,
    pub update: bool,
    pub sim: bool,
    pub start: bool,
    pub live: bool,
    pub mute: [bool; 2],
    pub gain: [i32; 2],
}

#[cfg(target_os = "linux")]
pub use linux::Tray;
#[cfg(target_os = "linux")]
mod linux;

// The simulator has no StatusNotifier host outside Linux.
#[cfg(not(target_os = "linux"))]
pub struct Tray {
    pub rx: std::sync::mpsc::Receiver<Action>,
}
#[cfg(not(target_os = "linux"))]
impl Tray {
    pub fn new(_: State) -> Self {
        Self {
            rx: std::sync::mpsc::channel().1,
        }
    }
    pub fn available(&self) -> bool {
        false
    }
    pub fn sync(&mut self, _: State) {}
}
