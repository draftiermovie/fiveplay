//! Self-update for servers that run a released build.
//!
//! The Docker image starts the server through `server/run.sh`, which
//! downloads the newest release's server binary for this machine
//! (`fiveplay-server-x86_64` or `fiveplay-server-aarch64`), checks it against
//! the SHA-256 GitHub publishes, runs it and tells it which release it is
//! (`FIVEPLAY_RELEASE`). This module then asks GitHub every few minutes
//! whether a newer release exists; when one does, the server finishes once
//! nobody is playing (or at the end of a match, if people have kept playing
//! for half an hour since), and Docker's restart policy starts it again
//! through `run.sh`, which fetches the new release. A server started any
//! other way (no `FIVEPLAY_RELEASE`) never updates itself.
//!
//! Settings: `FIVEPLAY_AUTO_UPDATE=0` turns it off, `FIVEPLAY_UPDATE_MINUTES`
//! sets how often to ask (default 10) and `FIVEPLAY_UPDATE_REPO` the GitHub
//! repository (default draftiermovie/fiveplay). The check uses the system's
//! curl, like the game's own update check.
use std::{
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub const DEFAULT_REPO: &str = "draftiermovie/fiveplay";
/// How long players can hold back a pending update before it happens at
/// the end of a match.
const PATIENCE: Duration = Duration::from_secs(30 * 60);

/// This machine's release asset.
pub fn asset_name() -> String {
    format!("fiveplay-server-{}", std::env::consts::ARCH)
}

/// The `tag_name` of GitHub's release JSON.
pub fn tag_of(json: &str) -> Option<String> {
    let rest = &json[json.find("\"tag_name\"")? + "\"tag_name\"".len()..];
    let rest = rest.trim_start().strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    Some(rest[..rest.find('"')?].to_string())
}

/// Whether the release JSON lists this machine's server binary.
pub fn has_asset(json: &str) -> bool {
    json.contains(&format!("\"{}\"", asset_name()))
}

/// Watches for a newer release and decides when to make way for it.
pub struct Updater {
    ready: Arc<AtomicBool>,
    since: Option<Instant>,
}
impl Updater {
    /// Starts watching, if this server runs a release and updating is on.
    pub fn start() -> Option<Self> {
        let current = std::env::var("FIVEPLAY_RELEASE").ok()?;
        if current.trim().is_empty()
            || std::env::var("FIVEPLAY_AUTO_UPDATE").is_ok_and(|v| v.trim() == "0")
        {
            return None;
        }
        let minutes: u64 = std::env::var("FIVEPLAY_UPDATE_MINUTES")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(10)
            .max(1);
        let repo = std::env::var("FIVEPLAY_UPDATE_REPO").unwrap_or_else(|_| DEFAULT_REPO.into());
        // FIVEPLAY_UPDATE_API: another GitHub-compatible address (tests).
        let api = std::env::var("FIVEPLAY_UPDATE_API")
            .unwrap_or_else(|_| "https://api.github.com".into());
        let url = format!("{api}/repos/{repo}/releases/latest");
        let ready = Arc::new(AtomicBool::new(false));
        let flag = ready.clone();
        println!("Auto-update on: running release {current}, checking every {minutes} min");
        let started = std::thread::Builder::new()
            .name("fiveplay-update".into())
            .stack_size(128 * 1024)
            .spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_secs(minutes * 60));
                    let Some(json) = fetch(&url) else {
                        continue;
                    };
                    if let Some(tag) = tag_of(&json)
                        && tag != current
                        && has_asset(&json)
                    {
                        println!("Release {tag} is out (running {current}); updating when free");
                        flag.store(true, Ordering::Relaxed);
                        return;
                    }
                }
            });
        if let Err(err) = started {
            eprintln!("Auto-update off: cannot start a thread: {err}");
            return None;
        }
        Some(Self { ready, since: None })
    }
    /// True when the server should stop now so the new release can start:
    /// an update is waiting and nobody is playing, or people have played on
    /// for `PATIENCE` and the match has just ended.
    pub fn time_to_restart(&mut self, humans: usize, between_matches: bool) -> bool {
        if !self.ready.load(Ordering::Relaxed) {
            return false;
        }
        let since = *self.since.get_or_insert_with(Instant::now);
        humans == 0 || (between_matches && since.elapsed() >= PATIENCE)
    }
}

fn fetch(url: &str) -> Option<String> {
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "20",
            "-H",
            "Accept: application/vnd.github+json",
        ])
        .arg(url)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_latest_release_is_read_from_githubs_json() {
        let json = format!(
            r#"{{"url":"x","tag_name" : "V0.13","name":"FivePlay V0.13","assets":[{{"name":"FivePlay.exe"}},{{"name":"{}"}}]}}"#,
            asset_name()
        );
        assert_eq!(tag_of(&json).as_deref(), Some("V0.13"));
        assert!(has_asset(&json));
        assert!(!has_asset(
            r#"{"tag_name":"V0.11","assets":[{"name":"FivePlay.exe"}]}"#
        ));
        assert_eq!(tag_of("{}"), None);
    }
    #[test]
    fn an_update_waits_for_an_empty_server_or_the_end_of_a_long_session() {
        let mut updater = Updater {
            ready: Arc::new(AtomicBool::new(false)),
            since: None,
        };
        assert!(!updater.time_to_restart(0, true), "nothing to update to");
        updater.ready.store(true, Ordering::Relaxed);
        assert!(!updater.time_to_restart(2, true), "people are playing");
        assert!(updater.time_to_restart(0, false), "empty server");
        updater.since = Some(Instant::now() - PATIENCE);
        assert!(!updater.time_to_restart(2, false), "mid-match");
        assert!(
            updater.time_to_restart(2, true),
            "match over after a long wait"
        );
    }
}
