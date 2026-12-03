//! Crash log: if the game panics, the error, where it happened and a
//! backtrace go to `crash.log` next to the save file (the Windows build has
//! no console, so this is the only trace). On the next start the log is
//! renamed to `crash-last.log` and the main menu says where it is, so a
//! player can send it in.
use std::{io::Write, path::PathBuf};

fn log_path() -> PathBuf {
    crate::save::path().with_file_name("crash.log")
}

/// Installs the hook. Returns the menu message about a crash in the last
/// session, if there was one.
pub fn install() -> Option<String> {
    // The browser shows panics in its console; it has no files.
    if cfg!(target_arch = "wasm32") {
        return None;
    }
    let path = log_path();
    let previous = take_previous(&path);
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = write_log(&path, &report(info));
        default(info);
    }));
    previous
}

/// Moves a crash log left by the last session aside and describes it.
fn take_previous(path: &std::path::Path) -> Option<String> {
    if !path.exists() {
        return None;
    }
    let last = path.with_file_name("crash-last.log");
    let _ = std::fs::remove_file(&last);
    std::fs::rename(path, &last).ok()?;
    Some(format!(
        "THE GAME CRASHED LAST TIME. PLEASE SEND THE LOG: {}",
        last.display()
    ))
}

fn report(info: &std::panic::PanicHookInfo) -> String {
    let message = info
        .payload()
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "(no message)".into());
    let place = info
        .location()
        .map_or("unknown".into(), |l| format!("{}:{}", l.file(), l.line()));
    let thread = std::thread::current()
        .name()
        .unwrap_or("unnamed")
        .to_string();
    let when = crate::platform::unix_nanos() / 1_000_000_000;
    format!(
        "FivePlay {} crashed\nunix time: {when}\nos: {} {}\nthread: {thread}\nat: {place}\nerror: {message}\n\nbacktrace:\n{}\n",
        crate::update::VERSION,
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::backtrace::Backtrace::force_capture()
    )
}

fn write_log(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Several threads can panic at once: keep every report.
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    file.write_all(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_previous_log_is_kept_aside_and_announced_once() {
        let dir = std::env::temp_dir().join(format!("fiveplay-crash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("crash.log");
        assert!(take_previous(&log).is_none());
        write_log(&log, "error: boom\n").unwrap();
        let message = take_previous(&log).unwrap();
        assert!(message.contains("crash-last.log"), "{message}");
        assert!(!log.exists());
        let kept = std::fs::read_to_string(dir.join("crash-last.log")).unwrap();
        assert_eq!(kept, "error: boom\n");
        assert!(take_previous(&log).is_none(), "announced once");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
