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
pub enum Scheme {
    #[default]
    Scarlett,
    Graphite,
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
    pub scheme: Scheme,
    pub icon: Icon,
    pub monitor_link: bool,
    pub link_34: bool,
    pub link_56: bool,
    pub output_pair: usize,
    pub sync_display: bool,
}
fn config() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Some(path) = env::var_os("APPDATA") {
        return PathBuf::from(path);
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = env::var_os("HOME") {
        return PathBuf::from(home).join("Library/Application Support");
    }
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .expect("No user config directory")
}
pub fn data() -> PathBuf {
    config().join(if crate::gtk() {
        "scarlett-rs"
    } else {
        "scarlett-rs-egui"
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
        "autostart/io.github.m411s.ScarlettRs.desktop"
    } else {
        "autostart/io.github.m411s.ScarlettRsEgui.desktop"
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
    let frontend = if crate::gtk() { "GTK" } else { "egui" };
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=scarlett-rs ({frontend})\nExec=\"{quoted}\" --tray\nIcon=scarlett-rs\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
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

fn shared() -> PathBuf {
    config().join("scarlett-shared")
}
pub fn control_lock() -> io::Result<fs::File> {
    lock_in(&shared())
}
fn lock_in(dir: &Path) -> io::Result<fs::File> {
    fs::create_dir_all(dir)?;
    let file = fs::OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .open(dir.join("control.lock"))?;
    file.try_lock().map_err(io::Error::from)?;
    Ok(file)
}
pub fn last_tab() -> usize {
    fs::read_to_string(data().join("tab"))
        .ok()
        .and_then(|s| s.parse().ok())
        .filter(|&i| i < 8)
        .unwrap_or_default()
}
pub fn remember(i: usize) -> io::Result<()> {
    write(&data().join("tab"), i.to_string().as_bytes())
}
#[derive(Serialize, Deserialize, PartialEq)]
struct Appearance {
    language: Lang,
    theme: Theme,
    #[serde(default)]
    scheme: Scheme,
    icon: Icon,
}
impl Settings {
    pub fn selected_output(&self, count: usize) -> usize {
        if self.output_pair < count && self.output_pair.is_multiple_of(2) {
            self.output_pair
        } else {
            0
        }
    }
    pub fn linked(&self, first: usize) -> bool {
        match first {
            0 => self.monitor_link,
            2 => self.link_34,
            4 => self.link_56,
            _ => false,
        }
    }
    pub fn toggle_link(&mut self, first: usize) {
        let value = !self.linked(first);
        match first {
            0 => self.monitor_link = value,
            2 => self.link_34 = value,
            4 => self.link_56 = value,
            _ => (),
        }
    }
    pub fn pull(&mut self) -> bool {
        if !self.sync_display {
            return false;
        }
        let Ok(bytes) = fs::read(shared().join("appearance.json")) else {
            return false;
        };
        let Ok(Appearance {
            language,
            theme,
            scheme,
            icon,
        }) = serde_json::from_slice(&bytes)
        else {
            return false;
        };
        let old = *self;
        (self.language, self.theme, self.scheme, self.icon) = (language, theme, scheme, icon);
        old != *self
    }
    pub fn update(&mut self, old: Self) -> io::Result<()> {
        let path = shared().join("appearance.json");
        if self.sync_display && !old.sync_display && path.exists() {
            self.pull();
        } else if self.sync_display
            && (!old.sync_display
                || (self.language, self.theme, self.scheme, self.icon)
                    != (old.language, old.theme, old.scheme, old.icon))
        {
            write(
                &path,
                &serde_json::to_vec(&Appearance {
                    language: self.language,
                    theme: self.theme,
                    scheme: self.scheme,
                    icon: self.icon,
                })?,
            )?;
        }
        self.save()
    }

    pub fn load() -> Self {
        let path = data().join("settings.json");
        let local = path.exists();
        let mut prefs: Self = fs::read(if local {
            path
        } else {
            config().join("scarlett-py/settings.json")
        })
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
        prefs.sync_display &= local;
        prefs.pull();
        prefs
    }
    pub fn save(self) -> io::Result<()> {
        write(&data().join("settings.json"), &serde_json::to_vec(&self)?)
    }
}
#[test]
fn controller_lock_excludes_other_handles_and_releases_on_drop() {
    let dir = env::temp_dir().join(format!("scarlett-rs-lock-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let guard = lock_in(&dir).unwrap();
    assert_eq!(lock_in(&dir).unwrap_err().kind(), io::ErrorKind::WouldBlock);
    drop(guard);
    drop(lock_in(&dir).unwrap());
    fs::remove_file(dir.join("control.lock")).unwrap();
    fs::remove_dir(dir).unwrap();
}
#[test]
fn appearance_excludes_device_preferences() {
    let bytes = serde_json::to_value(Appearance {
        language: Lang::De,
        theme: Theme::Light,
        scheme: Scheme::Graphite,
        icon: Icon::White,
    })
    .unwrap();
    assert_eq!(
        bytes,
        serde_json::json!({"language":"de","theme":"light","scheme":"graphite","icon":"white"})
    );
    let old: Settings = serde_json::from_str(r#"{"monitor_link":true}"#).unwrap();
    assert_eq!(old.scheme, Scheme::Scarlett);
    let shared: Appearance =
        serde_json::from_str(r#"{"language":"de","theme":"light","icon":"white"}"#).unwrap();
    assert_eq!(shared.scheme, Scheme::Scarlett);
    assert!(old.monitor_link && !old.sync_display);
}
#[test]
fn settings_and_desktop_entry() {
    let prefs = Settings {
        language: Lang::En,
        theme: Theme::Dark,
        scheme: Scheme::Graphite,
        icon: Icon::Speaker,
        monitor_link: true,
        link_34: true,
        link_56: false,
        output_pair: 2,
        sync_display: false,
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
    let dir = std::env::temp_dir().join(format!("scarlett-rs-controls-{}", std::process::id()));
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
