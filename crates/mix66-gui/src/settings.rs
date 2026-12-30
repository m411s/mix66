use crate::design::{self, Section};
use crate::egui;
use serde::{Deserialize, Serialize};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

#[derive(Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Icon {
    #[default]
    Red,
    White,
    Speaker,
}
#[derive(Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Dark,
    Light,
}
#[derive(Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    De,
    En,
}
impl Lang {
    pub fn text<'a>(self, en: &'a str, de: &'a str) -> &'a str {
        if self == Self::De { de } else { en }
    }
}
#[derive(Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Settings {
    pub language: Lang,
    pub theme: Theme,
    pub icon: Icon,
    pub monitor_link: bool,
}
fn config() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .expect("No user config directory")
}
pub fn data() -> PathBuf {
    config().join("mix66-rust")
}
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, path)
}
fn entry() -> PathBuf {
    config().join("autostart/io.github.m411s.mix66-rust.desktop")
}
pub fn enabled() -> bool {
    entry().is_file()
}
fn desktop(exe: &Path) -> io::Result<String> {
    let path = exe
        .to_str()
        .filter(|s| !s.contains(['\n', '\r']))
        .ok_or(io::ErrorKind::InvalidInput)?;
    let mut quoted = String::new();
    for c in path.chars() {
        if matches!(c, '\\' | '"' | '$' | '`') {
            quoted.push_str("\\\\");
        }
        if c == '%' {
            quoted.push('%');
        }
        if c == '\\' {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=Mix 6i6 (Rust)\nExec=\"{quoted}\" --tray\nIcon=audio-card\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    ))
}
pub fn autostart(on: bool) -> io::Result<()> {
    if on {
        write(&entry(), desktop(&env::current_exe()?)?.as_bytes())
    } else if enabled() {
        fs::remove_file(entry())
    } else {
        Ok(())
    }
}
impl Settings {
    pub fn load() -> Self {
        let path = data().join("settings.json");
        fs::read(if path.exists() {
            path
        } else {
            config().join("mix66/settings.json")
        })
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
    }
    pub fn save(self) -> io::Result<()> {
        write(&data().join("settings.json"), &serde_json::to_vec(&self)?)
    }
    pub fn apply(self, ctx: &egui::Context) {
        use egui::ThemePreference::*;
        ctx.set_theme(match self.theme {
            Theme::Dark => Dark,
            Theme::Light => Light,
            Theme::System => System,
        });
        crate::i18n::set(self.language);
    }
    pub fn show(&mut self, ui: &mut egui::Ui, start: &mut bool, sim: bool) {
        let l = self.language;
        ui.spacing_mut().interact_size.y = 30.;
        ui.heading(l.text("Settings", "Einstellungen"));
        ui.add_space(9.);
        design::panel(
            ui,
            Section::Input,
            l.text("Interface", "Oberfläche"),
            |ui| {
                choice(
                    ui,
                    l.text("Language", "Sprache"),
                    &mut self.language,
                    &[(Lang::De, "Deutsch"), (Lang::En, "English")],
                );
                ui.separator();
                choice(
                    ui,
                    l.text("Appearance", "Darstellung"),
                    &mut self.theme,
                    &[
                        (Theme::System, "System"),
                        (Theme::Dark, l.text("Dark", "Dunkel")),
                        (Theme::Light, l.text("Light", "Hell")),
                    ],
                );
            },
        );
        design::panel(
            ui,
            Section::Usb,
            l.text("System tray", "Infobereich"),
            |ui| {
                choice(
                    ui,
                    l.text("Tray icon", "Tray-Symbol"),
                    &mut self.icon,
                    &[
                        (Icon::Red, l.text("Mixer · Red", "Mixer · Rot")),
                        (Icon::White, l.text("Mixer · White", "Mixer · Weiss")),
                        (Icon::Speaker, l.text("Speaker", "Lautsprecher")),
                    ],
                );
                ui.add_space(5.);
                design::caption(
                    ui,
                    l.text(
                        "Scroll ±1 dB · Middle-click toggles monitor mute",
                        "Mausrad ±1 dB · Mittelklick schaltet die Monitore stumm oder wieder ein",
                    ),
                );
            },
        );
        design::panel(ui, Section::Digital, "Autostart", |ui| {
            ui.add_enabled(
                !sim,
                egui::Checkbox::new(start, l.text("Start at login", "Bei Anmeldung starten")),
            );
            if sim {
                design::caption(
                    ui,
                    l.text(
                        "Autostart is available in hardware mode.",
                        "Autostart ist im Gerätemodus verfügbar.",
                    ),
                );
            }
        });
    }
}

fn choice<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    title: &str,
    value: &mut T,
    options: &[(T, &str)],
) {
    ui.horizontal_wrapped(|ui| {
        ui.allocate_ui(egui::vec2(140., 30.), |ui| {
            ui.strong(title);
        });
        for &(v, label) in options {
            if ui
                .add_sized([110., 30.], egui::Button::selectable(*value == v, label))
                .clicked()
            {
                *value = v;
            }
        }
    });
}
#[test]
fn settings_and_desktop_entry() {
    let prefs = Settings {
        language: Lang::En,
        theme: Theme::Dark,
        icon: Icon::Speaker,
        monitor_link: true,
    };
    assert_eq!(
        serde_json::from_slice::<Settings>(&serde_json::to_vec(&prefs).unwrap()).unwrap(),
        prefs
    );
    assert!(
        desktop(Path::new("/a b/100%"))
            .unwrap()
            .contains("Exec=\"/a b/100%%\" --tray")
    );
    assert!(desktop(Path::new("/a\nb")).is_err());
}

/// Per-unit opt-in, deliberately separate from imported Python preferences.
pub struct StartupControl {
    path: PathBuf,
    pub enabled: bool,
}
impl StartupControl {
    pub fn for_device(key: &str) -> Self {
        Self::load(data().join(format!("startup-{key}.json")))
    }
    fn load(path: PathBuf) -> Self {
        let enabled = fs::read(&path).is_ok_and(|bytes| bytes == b"true");
        Self { path, enabled }
    }
    fn save(&mut self, enabled: bool) -> io::Result<()> {
        write(&self.path, if enabled { b"true" } else { b"false" })?;
        self.enabled = enabled;
        Ok(())
    }
}

pub fn startup_option(
    ui: &mut egui::Ui,
    lang: Lang,
    control: Option<&mut StartupControl>,
    error: &mut String,
) {
    let Some(control) = control else {
        ui.weak(lang.text(
            "Connect an identifiable Scarlett to configure startup control.",
            "Für diese Option muss ein eindeutig erkennbares Scarlett angeschlossen sein.",
        ));
        return;
    };
    let mut enabled = control.enabled;
    if ui
        .checkbox(
            &mut enabled,
            lang.text(
                "Automatically enable controls for this device at startup",
                "Steuerung für dieses Gerät beim Start automatisch aktivieren",
            ),
        )
        .changed()
        && let Err(e) = control.save(enabled)
    {
        *error = format!("{} {e}", crate::i18n::tr("Settings could not be saved."));
    }
    ui.weak(lang.text("Takes effect at the next launch, including tray startup. Use only one controller at a time.",
        "Gilt ab dem nächsten Start, auch im Tray. Nur eine App gleichzeitig zur Steuerung verwenden."));
}

#[test]
fn startup_permission_is_explicit_persistent_and_device_specific() {
    let dir = std::env::temp_dir().join(format!("mix66-controls-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("first.json");
    let mut pref = StartupControl::load(path.clone());
    assert!(!pref.enabled);
    pref.save(true).unwrap();
    assert!(StartupControl::load(path.clone()).enabled);
    assert!(!StartupControl::load(dir.join("second.json")).enabled);
    pref.save(false).unwrap();
    assert!(!StartupControl::load(path.clone()).enabled);
    fs::write(&path, b"invalid").unwrap();
    assert!(!StartupControl::load(path.clone()).enabled);
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn monitor_link_accepts_old_and_python_settings() {
    let old: Settings = serde_json::from_str(r#"{"language":"de"}"#).unwrap();
    assert!(!old.monitor_link);
    let imported: Settings = serde_json::from_str(
        r#"{"language":"en","theme":"system","icon":"red","monitor_link":true}"#,
    )
    .unwrap();
    assert!(imported.monitor_link);
}
