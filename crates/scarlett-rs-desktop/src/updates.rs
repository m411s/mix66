//! Shared, opt-out GitHub update checks. Installation always requires a UI action.
use crate::{i18n::tr, settings};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;

#[cfg(target_os = "linux")]
pub mod rollback;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const API: &str = "https://api.github.com/repos/m411s/scarlett-rs/releases/latest";
const PERIOD: Duration = Duration::from_secs(4 * 3600);
const MAX: u64 = 160 * 1024 * 1024;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[derive(Deserialize, Clone)]
struct Release {
    tag_name: String,
    body: Option<String>,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize, Clone)]
struct Asset {
    name: String,
    digest: Option<String>,
}

impl Release {
    fn version(&self) -> Result<Version> {
        let v = Version::parse(self.tag_name.strip_prefix('v').ok_or("Invalid tag")?)?;
        if self.draft || self.prerelease || !v.pre.is_empty() || !v.build.is_empty() {
            return Err("Expected a stable release".into());
        }
        Ok(v)
    }
    fn newer(&self) -> bool {
        self.version()
            .is_ok_and(|v| v > Version::parse(VERSION).unwrap())
    }
    fn download(&self, name: &str, limit: u64) -> Result<Vec<u8>> {
        let asset = self
            .assets
            .iter()
            .find(|a| a.name == name)
            .ok_or("Missing release file")?;
        let url = format!(
            "https://github.com/m411s/scarlett-rs/releases/download/v{}/{name}",
            self.version()?
        );
        let data = fetch(&url, limit)?;
        if let Some(hash) = &asset.digest
            && *hash != format!("sha256:{:x}", Sha256::digest(&data))
        {
            return Err("GitHub digest mismatch".into());
        }
        Ok(data)
    }
}

fn fetch(url: &str, limit: u64) -> Result<Vec<u8>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(if limit == MAX {
            180
        } else {
            25
        })))
        .build()
        .into();
    let mut response = agent
        .get(url)
        .header(
            "User-Agent",
            concat!("scarlett-rs/", env!("CARGO_PKG_VERSION")),
        )
        .call()?;
    let mut data = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(limit + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > limit {
        return Err("Download too large".into());
    }
    Ok(data)
}
fn verify(manifest: &[u8], name: &str, bytes: &[u8]) -> Result<()> {
    let digest = format!("{:x}", Sha256::digest(bytes));
    let lines = std::str::from_utf8(manifest)?
        .lines()
        .filter_map(|line| line.split_once("  "))
        .filter(|(_, file)| *file == name)
        .collect::<Vec<_>>();
    if lines.len() != 1 || lines[0].0 != digest {
        return Err("SHA-256 mismatch".into());
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Format {
    Zip,
    AppImage,
    Deb,
    Dmg,
}
fn format() -> Format {
    if cfg!(target_os = "macos") {
        Format::Dmg
    } else if cfg!(target_os = "linux") && image_path().is_ok() {
        Format::AppImage
    } else if env::current_exe().is_ok_and(|p| p.starts_with("/usr/bin")) {
        Format::Deb
    } else {
        Format::Zip
    }
}
fn package(kind: Format, v: &Version) -> String {
    match kind {
        Format::AppImage => format!("scarlett-rs-{v}-x86_64.AppImage"),
        Format::Deb => format!("scarlett-rs_{v}_amd64.deb"),
        Format::Dmg => format!("scarlett-rs-{v}-macos-universal.dmg"),
        Format::Zip => format!("scarlett-rs-{v}-{}-x86_64.zip", env::consts::OS),
    }
}
fn unpack(data: Vec<u8>, package: &str, binary: &str) -> Result<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data))?;
    let path = format!("{}/{binary}", package.trim_end_matches(".zip"));
    let entry = zip.by_name(&path)?;
    if !entry.is_file() || entry.size() > MAX || entry.size() == 0 {
        return Err("Invalid executable".into());
    }
    let mut bytes = Vec::new();
    entry.take(MAX + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX {
        return Err("Executable too large".into());
    }
    Ok(bytes)
}

fn replace(path: &Path, data: &[u8], _expected: Option<&Version>) -> Result<()> {
    let parent = path.parent().ok_or("Invalid installation path")?;
    let mut staged = NamedTempFile::new_in(parent)?;
    staged.write_all(data)?;
    staged
        .as_file()
        .set_permissions(fs::metadata(path)?.permissions())?;
    staged.as_file().sync_all()?;
    #[cfg(target_os = "linux")]
    {
        let staged = if let Some(v) = _expected {
            rollback::preflight(staged, v)?
        } else {
            staged
        };
        rollback::install_file(path, staged)?;
    }
    #[cfg(not(target_os = "linux"))]
    let backup = parent.join(format!(
        "{}.old",
        path.file_name().unwrap().to_string_lossy()
    ));
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        // Keep the previous inode reachable even if the app is interrupted.
        let dir = tempfile::tempdir_in(parent)?;
        let old = dir.path().join("previous");
        fs::hard_link(path, &old)?;
        fs::rename(old, &backup)?;
        staged.persist(path)?;
    }
    #[cfg(not(unix))]
    {
        fs::rename(path, &backup)?;
        if let Err(err) = staged.persist(path) {
            fs::rename(backup, path)?;
            return Err(err.into());
        }
    }
    Ok(())
}

/// Update an installed, writable app bundle. Leave read-only installations
/// to Finder, including launches from a mounted release image.
#[cfg(target_os = "macos")]
fn install_bundle(dmg: &Path) -> Result<bool> {
    let exe = env::current_exe()?;
    let Some(bundle) = exe.ancestors().nth(3) else {
        return Ok(false);
    };
    if !bundle.ends_with("scarlett-rs.app")
        || !exe.ends_with("Contents/MacOS/scarlett-rs-egui")
        || bundle.starts_with("/Volumes")
    {
        return Ok(false);
    }
    let Some(parent) = bundle.parent() else {
        return Ok(false);
    };
    let Ok(stage) = tempfile::tempdir_in(parent) else {
        return Ok(false);
    };
    let mount = tempfile::tempdir()?;
    if !Command::new("/usr/bin/hdiutil")
        .args(["attach", "-readonly", "-nobrowse", "-mountpoint"])
        .arg(mount.path())
        .arg(dmg)
        .status()?
        .success()
    {
        return Err("Cannot mount DMG".into());
    }
    let copy = stage.path().join("scarlett-rs.app");
    let copied = Command::new("/usr/bin/ditto")
        .arg(mount.path().join("scarlett-rs.app"))
        .arg(&copy)
        .status();
    if !Command::new("/usr/bin/hdiutil")
        .arg("detach")
        .arg(mount.path())
        .status()?
        .success()
    {
        return Err("Cannot unmount DMG".into());
    }
    if !copied?.success()
        || !copy.join("Contents/MacOS/scarlett-rs-egui").is_file()
        || !Command::new("/usr/bin/codesign")
            .args(["--verify", "--strict"])
            .arg(&copy)
            .status()?
            .success()
    {
        return Err("Invalid app bundle".into());
    }
    let backup = tempfile::Builder::new()
        .prefix("scarlett-rs-backup-")
        .tempdir_in(parent)?
        .keep()
        .join("scarlett-rs.app");
    fs::rename(bundle, &backup)?;
    if let Err(e) = fs::rename(&copy, bundle) {
        fs::rename(backup, bundle)?;
        return Err(e.into());
    }
    Ok(true)
}

fn install(release: &Release) -> Result<Outcome> {
    if !release.newer() {
        return Err("Expected a newer release".into());
    }
    if !cfg!(any(target_arch = "x86_64", target_os = "macos")) {
        return Err("No compatible package".into());
    }
    let kind = format();
    let name = package(kind, &release.version()?);
    let sums = release.download("SHA256SUMS.txt", 128 * 1024)?;
    let data = release.download(&name, MAX)?;
    verify(&sums, &name, &data)?;
    match kind {
        Format::Deb | Format::Dmg => {
            let dir = settings::data().join("downloads");
            fs::create_dir_all(&dir)?;
            let path = dir.join(name);
            settings::write(&path, &data)?;
            #[cfg(target_os = "macos")]
            if kind == Format::Dmg && install_bundle(&path)? {
                return Ok(Outcome::Installed);
            }
            let opener = if kind == Format::Deb {
                "xdg-open"
            } else {
                "open"
            };
            if !Command::new(opener).arg(&path).status()?.success() {
                return Err(format!("Open {}", path.display()).into());
            }
            return Ok(Outcome::External);
        }
        Format::AppImage => replace(&image_path()?, &data, Some(&release.version()?))?,
        Format::Zip => {
            let path = env::current_exe()?;
            let binary = if crate::gtk() {
                "scarlett-rs"
            } else if cfg!(windows) {
                "scarlett-rs-egui.exe"
            } else {
                "scarlett-rs-egui"
            };
            if path.file_name() != Some(std::ffi::OsStr::new(binary))
                || path
                    .ancestors()
                    .any(|p| p.join("Cargo.toml").exists() && p.join("target").exists())
            {
                return Err("Use an installed copy".into());
            }
            let bytes = unpack(data, &name, binary)?;
            replace(&path, &bytes, Some(&release.version()?))?;
        }
    }
    Ok(Outcome::Installed)
}
fn image_path() -> io::Result<PathBuf> {
    let appdir = env::var_os("APPDIR")
        .map(PathBuf::from)
        .ok_or(io::ErrorKind::NotFound)?;
    if !env::current_exe()?.starts_with(appdir.join("usr/bin")) {
        return Err(io::ErrorKind::NotFound.into());
    }
    env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or(io::ErrorKind::NotFound.into())
}
fn restart(original: Option<&Path>) -> io::Result<()> {
    let image = format() == Format::AppImage;
    let mut cmd = Command::new(if image {
        image_path()?
    } else {
        original.ok_or(io::ErrorKind::NotFound)?.to_path_buf()
    });
    if image && !crate::gtk() {
        cmd.arg("--egui");
    }
    cmd.args(env::args_os().skip(1));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(cmd.exec())
    }
    #[cfg(not(unix))]
    {
        cmd.env_remove("SCARLETT_EGUI_CHILD").spawn()?;
        std::process::exit(0)
    }
}

enum Outcome {
    Checked(Release),
    Installed,
    #[cfg(target_os = "linux")]
    Restored,
    External,
}
#[derive(Clone, Copy)]
pub enum Action {
    Check,
    Automatic(bool),
    Install,
    #[cfg(target_os = "linux")]
    Restore,
    Restart,
}
pub struct Updates {
    original: Option<PathBuf>,
    pub automatic: bool,
    pub ready: bool,
    pub external: bool,
    pub message: &'static str,
    pub error: String,
    release: Option<Release>,
    next: Instant,
    worker: Option<thread::JoinHandle<Result<Outcome>>>,
}
impl Default for Updates {
    fn default() -> Self {
        Self {
            original: env::current_exe().ok(),
            automatic: fs::read(settings::data().join("auto-update")).map_or(true, |s| s != b"off"),
            ready: false,
            external: false,
            message: "",
            error: String::new(),
            release: None,
            next: Instant::now() + Duration::from_secs(60),
            worker: None,
        }
    }
}
impl Updates {
    pub fn can_restore(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            !self.ready
                && !self.busy()
                && rollback::target().is_some_and(|p| rollback::available(&p))
        }
        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }
    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }
    pub fn available(&self) -> bool {
        self.release.as_ref().is_some_and(Release::newer) && !self.ready
    }
    pub fn notes(&self) -> &str {
        self.release
            .as_ref()
            .and_then(|r| r.body.as_deref())
            .unwrap_or("")
    }
    pub fn summary(&self) -> String {
        let mut text = format!("{}  v{VERSION}", tr("Installed"));
        if let Some(r) = &self.release {
            text += &format!("    {}  {}", tr("Latest release"), r.tag_name);
        }
        if !self.message.is_empty() {
            text += &format!("\n{}", tr(self.message));
        }
        if !self.error.is_empty() {
            text += &format!("\n{}", self.error);
        }
        text
    }
    pub fn install_label(&self) -> &'static str {
        match format() {
            Format::Deb => "Open DEB in package manager",
            Format::Dmg => "Update now",
            _ => "Update now",
        }
    }
    pub fn act(&mut self, action: Action, blocked: bool) {
        self.error.clear();
        match action {
            Action::Automatic(on) => {
                match settings::write(
                    &settings::data().join("auto-update"),
                    if on { b"on" } else { b"off" },
                ) {
                    Ok(()) => {
                        self.automatic = on;
                        self.next = Instant::now() + Duration::from_secs(60);
                    }
                    Err(e) => self.error = e.to_string(),
                }
            }
            Action::Check if !self.busy() && !self.ready => {
                self.next = Instant::now() + PERIOD;
                self.message = "Checking GitHub…";
                self.worker = Some(thread::spawn(|| {
                    let release: Release = serde_json::from_slice(&fetch(API, 2 * 1024 * 1024)?)?;
                    release.version()?;
                    Ok(Outcome::Checked(release))
                }));
            }
            Action::Install if self.available() && !self.busy() => {
                let release = self.release.clone().unwrap();
                self.message = "Downloading and verifying…";
                self.worker = Some(thread::spawn(move || install(&release)));
            }
            #[cfg(target_os = "linux")]
            Action::Restore if self.can_restore() => {
                if blocked {
                    self.message = "Finish pending edits and clear mute/solo before restarting.";
                    return;
                }
                if let Some(path) = rollback::target() {
                    self.message = "Restoring previous version…";
                    self.worker = Some(thread::spawn(move || rollback::manual(&path)));
                }
            }
            Action::Restart if self.ready || self.external => {
                if blocked {
                    self.message = "Finish pending edits and clear mute/solo before restarting.";
                    return;
                }
                if let Err(e) = restart(self.original.as_deref()) {
                    self.error = e.to_string();
                }
            }
            _ => {}
        }
    }
    pub fn poll(&mut self) -> bool {
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            match self
                .worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Worker stopped".into()))
            {
                Ok(Outcome::Checked(r)) => {
                    self.message = if r.newer() {
                        "Update available"
                    } else {
                        "Up to date"
                    };
                    self.release = Some(r);
                }
                Ok(Outcome::Installed) => {
                    self.ready = true;
                    self.message = "Installed. Restart when ready.";
                }
                #[cfg(target_os = "linux")]
                Ok(Outcome::Restored) => {
                    self.ready = true;
                    self.message = "Previous version restored. Restart when ready.";
                }
                Ok(Outcome::External) => {
                    self.external = true;
                    self.message = "Finish installation before restarting.";
                }
                Err(e) => {
                    self.message = "Update failed";
                    self.error = e.to_string();
                }
            }
            return true;
        }
        if self.automatic
            && !self.busy()
            && !self.ready
            && !self.external
            && Instant::now() >= self.next
        {
            self.act(Action::Check, false);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(tag: &str) -> Release {
        Release {
            tag_name: tag.into(),
            body: Some("Notes".into()),
            draft: false,
            prerelease: false,
            assets: vec![],
        }
    }

    #[test]
    fn only_newer_stable_releases() {
        let mut r = sample("v99.10.0");
        assert!(r.newer());
        r.draft = true;
        assert!(!r.newer());
        r.draft = false;
        r.prerelease = true;
        assert!(!r.newer());
        for tag in [
            "v0.2.0",
            "v99.0.0-alpha",
            "v99.0.0+test",
            "v1/../2",
            "99.0.0",
        ] {
            assert!(!sample(tag).newer());
        }
        assert!(!sample(&format!("v{VERSION}")).newer());
    }

    #[test]
    fn exact_filename_and_digest_required() {
        let sums = format!("{:x}  package.zip\n", Sha256::digest(b"correct"));
        assert!(verify(sums.as_bytes(), "package.zip", b"correct").is_ok());
        assert!(verify(sums.as_bytes(), "other.zip", b"correct").is_err());
        assert!(verify(sums.as_bytes(), "package.zip", b"corrupt").is_err());
        assert!(verify(sums.repeat(2).as_bytes(), "package.zip", b"correct").is_err());
    }

    #[test]
    fn only_extract_requested_program_and_preserve_backup() {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file("archive/app", zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"new").unwrap();
        let data = writer.finish().unwrap().into_inner();
        assert!(unpack(data.clone(), "archive.zip", "missing").is_err());
        let bytes = unpack(data, "archive.zip", "app").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("app");
        fs::write(&target, b"old").unwrap();
        replace(&target, &bytes, None).unwrap();
        assert_eq!(fs::read(target).unwrap(), b"new");
        assert_eq!(fs::read(dir.path().join("app.old")).unwrap(), b"old");
    }

    #[test]
    #[ignore = "requires GitHub network access"]
    fn check_public_release_without_installation() {
        let r: Release = serde_json::from_slice(&fetch(API, 2 * 1024 * 1024).unwrap()).unwrap();
        let v = r.version().unwrap();
        println!("Public release v{v}");
        let name = package(Format::Zip, &v);
        let sums = r.download("SHA256SUMS.txt", 128 * 1024).unwrap();
        verify(&sums, &name, &r.download(&name, MAX).unwrap()).unwrap();
    }
}
