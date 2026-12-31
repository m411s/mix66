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
    config().join(if crate::gtk() {
        "mix66-gtk"
    } else {
        "mix66-rust"
    })
}
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, bytes)?;
    fs::rename(tmp, path)
}
fn entry() -> PathBuf {
    config().join(if crate::gtk() {
        "autostart/io.github.m411s.mix66-gtk.desktop"
    } else {
        "autostart/io.github.m411s.mix66-rust.desktop"
    })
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
    let frontend = if crate::gtk() { "GTK" } else { "Rust" };
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=Mix 6i6 ({frontend})\nExec=\"{quoted}\" --tray\nIcon=audio-card\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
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
    pub fn save(&mut self, enabled: bool) -> io::Result<()> {
        write(&self.path, if enabled { b"true" } else { b"false" })?;
        self.enabled = enabled;
        Ok(())
    }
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
