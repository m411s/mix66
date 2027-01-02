//! Shared desktop logic. Each frontend has its own preferences and tray identity.
pub mod i18n;
mod recovery;
pub mod session;
pub mod settings;
pub mod tray;
pub mod updates;

use std::sync::OnceLock;
static GTK: OnceLock<bool> = OnceLock::new();

/// Select the GTK namespace before opening settings or starting a session.
pub fn init_gtk() {
    GTK.set(true).expect("Desktop identity already selected");
}
fn gtk() -> bool {
    *GTK.get_or_init(|| false)
}
