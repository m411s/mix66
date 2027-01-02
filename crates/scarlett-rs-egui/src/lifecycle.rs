//! Supervise GUI sessions without restarting probes, invalid CLI calls or intentional exits.
use std::{
    env,
    process::{Command, ExitStatus},
    time::{Duration, Instant},
};

const CHILD: &str = "SCARLETT_EGUI_CHILD";
const LIMIT: usize = 3;

fn retry(status: ExitStatus) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if matches!(status.signal(), Some(1 | 2 | 15)) {
            return false;
        }
    }
    !status.success()
}

fn delay(attempt: usize, elapsed: Duration) -> Option<(usize, Duration)> {
    let n = if elapsed >= Duration::from_secs(120) {
        0
    } else {
        attempt
    };
    (n < LIMIT).then(|| (n + 1, Duration::from_secs(2 << n)))
}

pub fn supervise() {
    if env::var_os(CHILD).is_some() {
        eprintln!("egui: starting UI (pid {})", std::process::id());
        return;
    }
    let mut attempt = 0;
    loop {
        let start = Instant::now();
        let status = env::current_exe()
            .and_then(|exe| {
                Command::new(exe)
                    .args(env::args_os().skip(1))
                    .env(CHILD, "1")
                    .status()
            })
            .unwrap_or_else(|error| {
                eprintln!("egui: cannot start UI: {error}");
                std::process::exit(1)
            });
        eprintln!(
            "egui: UI ended after {} s ({status})",
            start.elapsed().as_secs()
        );
        if !retry(status) {
            std::process::exit(status.code().unwrap_or(0));
        }
        let Some((next, wait)) = delay(attempt, start.elapsed()) else {
            eprintln!("egui: crash restart limit reached");
            std::process::exit(1);
        };
        attempt = next;
        eprintln!(
            "egui: restarting in {} s (attempt {attempt}/{LIMIT})",
            wait.as_secs()
        );
        std::thread::sleep(wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restarts_are_bounded_and_reset_after_a_stable_session() {
        for (n, seconds) in [2, 4, 8].into_iter().enumerate() {
            assert_eq!(
                delay(n, Duration::ZERO),
                Some((n + 1, Duration::from_secs(seconds)))
            );
        }
        assert_eq!(delay(3, Duration::ZERO), None);
        assert_eq!(delay(3, Duration::from_secs(120)), delay(0, Duration::ZERO));
    }
    #[cfg(unix)]
    #[test]
    fn clean_exit_and_session_shutdown_do_not_restart() {
        use std::os::unix::process::ExitStatusExt;
        for code in [0, 1, 2, 15] {
            assert!(!retry(ExitStatus::from_raw(code)));
        }
        for code in [9, 11, 1 << 8, 101 << 8] {
            assert!(retry(ExitStatus::from_raw(code)));
        }
    }
}
