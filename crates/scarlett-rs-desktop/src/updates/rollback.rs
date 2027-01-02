//! Linux standalone updates. Never store device settings in the installation journal.
use super::*;
use std::os::unix::process::CommandExt;
use std::sync::Once;

const TRIAL: &str = "SCARLETT_UPDATE_TRIAL";
const START_LIMIT: Duration = Duration::from_secs(45);

fn side(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}
fn journal(path: &Path) -> PathBuf {
    side(path, ".update")
}
fn lock(path: &Path) -> Result<fs::File> {
    let file = fs::File::open(path.parent().ok_or("Missing parent")?)?;
    for _ in 0..20 {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(fs::TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(10)),
            Err(e) => return Err(e.into()),
        }
    }
    file.try_lock()?;
    Ok(file)
}
fn record(path: &Path, phase: &str) -> Result<()> {
    let mut temp = NamedTempFile::new_in(path.parent().ok_or("Missing parent")?)?;
    temp.write_all(phase.as_bytes())?;
    temp.as_file().sync_all()?;
    temp.persist(journal(path))?;
    Ok(())
}
fn restore(path: &Path) -> Result<()> {
    let old = side(path, ".old");
    if !old.symlink_metadata()?.is_file()
        || format!("{:x}", Sha256::digest(fs::read(&old)?))
            != fs::read_to_string(side(path, ".old.sha256"))?
    {
        return Err("Invalid update backup".into());
    }
    let dir = tempfile::tempdir_in(path.parent().ok_or("Missing parent")?)?;
    let link = dir.path().join("restore");
    fs::hard_link(&old, &link)?;
    fs::rename(link, path)?;
    fs::remove_file(journal(path))?;
    let _ = fs::remove_file(old);
    let _ = fs::remove_file(side(path, ".old.sha256"));
    Ok(())
}
pub(super) fn manual(path: &Path) -> Result<Outcome> {
    let _guard = lock(path)?;
    if journal(path).exists() {
        return Err("Update pending".into());
    }
    record(path, "restoring")?;
    if let Err(err) = restore(path) {
        let _ = fs::remove_file(journal(path));
        return Err(err);
    }
    Ok(Outcome::Restored)
}
// A binary that cannot start at all would never reach the journal reader.
pub(super) fn preflight(file: NamedTempFile, expected: &Version) -> Result<NamedTempFile> {
    use std::process::Stdio;
    let path = file.into_temp_path();
    let mut cmd = Command::new(&path);
    if image_path().is_ok() && !crate::gtk() {
        cmd.arg("--egui");
    }
    let mut child = cmd.arg("--version").stdout(Stdio::piped()).spawn()?;
    let start = Instant::now();
    while child.try_wait()?.is_none() {
        if start.elapsed() > START_LIMIT {
            let _ = child.kill();
            child.wait()?;
            return Err("Version check timed out".into());
        }
        thread::sleep(Duration::from_millis(25));
    }
    let output = child.wait_with_output()?;
    let name = if crate::gtk() {
        "scarlett-rs"
    } else {
        "scarlett-rs-egui"
    };
    if !output.status.success()
        || std::str::from_utf8(&output.stdout)?.trim() != format!("{name} {expected}")
    {
        return Err("Unexpected application version".into());
    }
    Ok(NamedTempFile::from_parts(fs::File::open(&path)?, path))
}
pub(super) fn install_file(path: &Path, staged: NamedTempFile) -> Result<()> {
    let _guard = lock(path)?;
    if journal(path).exists() {
        return Err("Update pending".into());
    }
    let dir = tempfile::tempdir_in(path.parent().ok_or("Missing parent")?)?;
    let old = dir.path().join("previous");
    fs::hard_link(path, &old)?;
    let checksum = format!("{:x}", Sha256::digest(fs::read(&old)?));
    fs::rename(old, side(path, ".old"))?;
    let hash = dir.path().join("digest");
    fs::write(&hash, checksum)?;
    fs::rename(hash, side(path, ".old.sha256"))?;
    record(path, "installing")?;
    if let Err(e) = staged.persist(path) {
        restore(path)?;
        return Err(e.into());
    }
    if let Err(e) = record(path, "pending") {
        restore(path)?;
        return Err(e);
    }
    Ok(())
}
pub(super) fn target() -> Option<PathBuf> {
    image_path().ok().or_else(|| env::current_exe().ok())
}
pub(super) fn available(path: &Path) -> bool {
    side(path, ".old").is_file() && side(path, ".old.sha256").is_file() && !journal(path).exists()
}
fn command(path: &Path) -> Command {
    let mut cmd = Command::new(path);
    if image_path().is_ok() && !crate::gtk() {
        cmd.arg("--egui");
    }
    cmd.args(env::args_os().skip(1)).env_remove(TRIAL);
    cmd
}
// A false result means that this process can continue. After a rollback
// the caller must exec the restored file instead of using the loaded image.
fn supervise(path: &Path, mut cmd: Command, timeout: Duration) -> Result<bool> {
    let marker = journal(path);
    if !marker.exists() {
        return Ok(false);
    }
    let state = fs::read_to_string(&marker)?;
    if state.starts_with("starting:") && env::var(TRIAL).as_deref() == Ok(state.as_str()) {
        return Ok(false);
    }
    let guard = lock(path)?;
    if !marker.exists() {
        return Ok(false);
    }
    if fs::read_to_string(&marker)? == "pending" {
        let token = format!("starting:{}", std::process::id());
        record(path, &token)?;
        if let Ok(mut child) = cmd.env(TRIAL, token).spawn() {
            let start = Instant::now();
            while marker.exists() && child.try_wait()?.is_none() {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    child.wait()?;
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
            if !marker.exists() {
                drop(guard);
                std::process::exit(child.wait()?.code().unwrap_or(1));
            }
        }
    }
    restore(path)?;
    drop(guard);
    Ok(true)
}
pub fn startup() {
    if let Some(path) = target() {
        let e = match supervise(&path, command(&path), START_LIMIT) {
            Ok(false) => return,
            Ok(true) => command(&path).exec().to_string(),
            Err(e) => e.to_string(),
        };
        eprintln!("Update recovery failed: {e}");
        std::process::exit(1);
    }
}
pub fn healthy() {
    static ACK: Once = Once::new();
    ACK.call_once(|| {
        if let (Ok(token), Some(path)) = (env::var(TRIAL), target()) {
            let marker = journal(&path);
            if fs::read_to_string(&marker).ok().as_ref() == Some(&token)
                && let Err(e) = fs::remove_file(marker)
            {
                eprintln!("Cannot confirm startup: {e}");
                std::process::exit(1);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("app");
        fs::write(&p, b"original").unwrap();
        replace(&p, b"updated", None).unwrap();
        (dir, p)
    }
    #[test]
    fn interrupted_install_or_trial_restores_old_file() {
        for phase in ["installing", "starting:99999", "restoring"] {
            let (_dir, p) = fixture();
            record(&p, phase).unwrap();
            assert!(supervise(&p, Command::new("unused"), START_LIMIT).unwrap());
            assert_eq!(fs::read(&p).unwrap(), b"original");
            assert!(!journal(&p).exists());
        }
    }
    #[test]
    fn failed_launch_early_exit_and_hang_restore_backup() {
        let mut sleep = Command::new("sleep");
        sleep.arg("5");
        for cmd in [
            Command::new("/nonexistent/command"),
            Command::new("false"),
            Command::new("true"),
            sleep,
        ] {
            let (_dir, p) = fixture();
            assert!(supervise(&p, cmd, Duration::from_millis(100)).unwrap());
            assert_eq!(fs::read(p).unwrap(), b"original");
        }
    }
    #[test]
    fn manual_restore_requires_confirmed_update_and_valid_backup() {
        let (_dir, p) = fixture();
        assert!(manual(&p).is_err());
        fs::remove_file(journal(&p)).unwrap();
        assert!(available(&p));
        fs::write(side(&p, ".old"), b"bad").unwrap();
        assert!(manual(&p).is_err());
        assert_eq!(fs::read(&p).unwrap(), b"updated");
        fs::write(side(&p, ".old"), b"original").unwrap();
        manual(&p).unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"original");
        assert!(!available(&p));
    }
}
