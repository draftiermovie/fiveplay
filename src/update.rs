//! Update check and (on Windows) one-click self-update.
//!
//! At start-up a background job asks GitHub for the latest release. If its
//! tag (`V0.7`, `v0.7.1`, ...) is newer than this build, the main menu offers
//! it. On Windows the update button downloads the new version, checks its
//! SHA-256 against the digest GitHub publishes for the file, installs it and
//! restarts the game:
//! - the single-file `FivePlay.exe` is swapped in place (a running exe can
//!   be renamed on Windows: the old one becomes `FivePlay.old.exe` and is
//!   deleted on the next start);
//! - an MSI install (under Program Files, or any folder the game cannot
//!   write to) downloads `FivePlay.msi` and opens it, which upgrades the
//!   install in place.
//!
//! Elsewhere (macOS, Linux) the button opens the release page.
//!
//! Downloads use the `curl` that ships with Windows 10+, macOS and Linux, so
//! the game carries no HTTPS stack of its own. Nothing here blocks a frame:
//! the work runs on its own short-lived thread, not the shared background
//! one, so a slow download never holds up saves, server address lookups or
//! quitting (which waits for pending saves).
//!
//! `FIVEPLAY_NO_UPDATE_CHECK=1` turns the check off. For testing,
//! `FIVEPLAY_UPDATE_URL` points it at another release JSON,
//! `FIVEPLAY_UPDATE_SELF=1` allows self-update off Windows and
//! `FIVEPLAY_UPDATE_AUTO=1` presses the update button as soon as one is found.
use bevy::prelude::*;
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
};

/// This build's version (from Cargo.toml).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST: &str = "https://api.github.com/repos/draftiermovie/fiveplay/releases/latest";
/// Passed to the new instance after a swap so it waits for this one to save
/// and exit before reading the save file.
pub const AFTER_UPDATE: &str = "--after-update";

/// A file attached to a release.
#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub url: String,
    /// Lower-case hex SHA-256, when GitHub publishes one.
    pub sha256: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// The tag as written (`V0.7`).
    pub tag: String,
    /// The release's web page.
    pub page: String,
    pub exe: Option<Asset>,
    pub msi: Option<Asset>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum State {
    #[default]
    Idle,
    Checking,
    UpToDate,
    /// A newer release exists.
    Available(Release),
    Downloading(Release),
    /// The new version is in place (or its installer is open): quit so it
    /// can take over.
    Restarting,
    /// The update could not be installed; the page link still works.
    Failed(Release, String),
}

#[derive(Resource, Default)]
pub struct Updater {
    shared: Arc<Mutex<State>>,
    /// Last state the UI was built for.
    shown: State,
    started: bool,
}
impl Updater {
    pub fn state(&self) -> State {
        self.shared.lock().map(|s| s.clone()).unwrap_or_default()
    }
    /// The menu's update button text, if there is something to offer.
    pub fn button(&self) -> Option<String> {
        Some(match self.state() {
            State::Available(r) if can_self_update() => {
                format!("UPDATE TO {}", r.tag.to_uppercase())
            }
            State::Available(r) => format!("GET {}  /  NEW VERSION", r.tag.to_uppercase()),
            State::Downloading(r) => format!("DOWNLOADING {}...", r.tag.to_uppercase()),
            State::Restarting => "RESTARTING...".into(),
            State::Failed(..) => "OPEN THE DOWNLOAD PAGE".into(),
            _ => return None,
        })
    }
    /// One line under the button.
    pub fn status(&self) -> String {
        match self.state() {
            State::Failed(_, why) => format!("UPDATE FAILED: {}", why.to_uppercase()),
            State::Downloading(_) => "DOWNLOADING AND CHECKING THE NEW VERSION".into(),
            _ => String::new(),
        }
    }
    /// The update button was pressed.
    pub fn activate(&mut self) {
        match self.state() {
            State::Available(release) if can_self_update() => {
                self.set(State::Downloading(release.clone()));
                let shared = self.shared.clone();
                spawn(move || {
                    let next = match install(&release) {
                        Ok(()) => State::Restarting,
                        Err(why) => {
                            warn!("Update failed: {why}");
                            State::Failed(release, why)
                        }
                    };
                    if let Ok(mut s) = shared.lock() {
                        *s = next;
                    }
                });
            }
            State::Available(release) | State::Failed(release, _) => open_page(&release.page),
            _ => {}
        }
    }
    fn set(&self, state: State) {
        if let Ok(mut s) = self.shared.lock() {
            *s = state;
        }
    }
}

/// Self-update is offered on Windows only (a mac app bundle or an AppImage
/// is replaced through its own channel); `FIVEPLAY_UPDATE_SELF=1` forces it
/// for testing.
fn can_self_update() -> bool {
    cfg!(windows) || std::env::var_os("FIVEPLAY_UPDATE_SELF").is_some()
}

/// Numbers of a version or tag: `V0.7` -> [0, 7], `0.6.10` -> [0, 6, 10].
pub fn parse_version(text: &str) -> Vec<u32> {
    text.trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map_while(|part| {
            let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .collect()
}
/// Is `tag` a newer version than `current`? Missing parts count as 0.
pub fn is_newer(tag: &str, current: &str) -> bool {
    let (a, b) = (parse_version(tag), parse_version(current));
    if a.is_empty() {
        return false;
    }
    let n = a.len().max(b.len());
    let pad = |v: &[u32]| {
        (0..n)
            .map(|i| v.get(i).copied().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    pad(&a) > pad(&b)
}

/// Reads GitHub's "latest release" JSON.
pub fn parse_release(json: &str) -> Option<Release> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let tag = value.get("tag_name")?.as_str()?.to_string();
    let page = value.get("html_url")?.as_str()?.to_string();
    let asset = |name: &str| -> Option<Asset> {
        let a = value
            .get("assets")?
            .as_array()?
            .iter()
            .find(|a| a.get("name").and_then(|n| n.as_str()) == Some(name))?;
        Some(Asset {
            url: a.get("browser_download_url")?.as_str()?.to_string(),
            sha256: a
                .get("digest")
                .and_then(|d| d.as_str())
                .and_then(|d| d.strip_prefix("sha256:"))
                .map(str::to_ascii_lowercase),
        })
    };
    Some(Release {
        exe: asset("FivePlay.exe"),
        msi: asset("FivePlay.msi"),
        tag,
        page,
    })
}

/// Runs `job` on its own thread.
fn spawn(job: impl FnOnce() + Send + 'static) {
    let started = std::thread::Builder::new()
        .name("fiveplay-update".into())
        .spawn(job);
    if let Err(err) = started {
        warn!("Update: cannot start a thread: {err}");
    }
}

/// The system's curl, without a console window flashing up on Windows.
fn curl() -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Windows' own copy, not whatever `curl` is first on the PATH.
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let mut command = Command::new(Path::new(&root).join("System32").join("curl.exe"));
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        command
    }
    #[cfg(not(windows))]
    Command::new("curl")
}
/// Fetches `url` (follows redirects, fails on HTTP errors), as text.
pub fn fetch(url: &str) -> Result<String, String> {
    let output = curl()
        .args([
            "-fsSL",
            "--max-time",
            "15",
            "-H",
            "Accept: application/vnd.github+json",
        ])
        .args(["-A", &format!("FivePlay/{VERSION}"), url])
        .output()
        .map_err(|e| format!("cannot run curl: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "could not reach the update server ({})",
            output.status
        ));
    }
    String::from_utf8(output.stdout).map_err(|_| "bad reply".into())
}
/// Downloads `url` into `path`.
fn download(url: &str, path: &Path) -> Result<(), String> {
    let status = curl()
        .args([
            "-fsSL",
            "--max-time",
            "900",
            "-A",
            &format!("FivePlay/{VERSION}"),
            "-o",
        ])
        .arg(path)
        .arg(url)
        .status()
        .map_err(|e| format!("cannot run curl: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        let _ = std::fs::remove_file(path);
        Err("the download failed".into())
    }
}
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
/// Downloads an asset into `path` and checks it against its published
/// SHA-256. A file without a published digest is refused.
fn fetch_verified(asset: &Asset, path: &Path) -> Result<(), String> {
    let expected = asset
        .sha256
        .as_deref()
        .ok_or("the release has no checksum for this file")?;
    download(&asset.url, path)?;
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read the download: {e}"))?;
    if sha256_hex(&bytes) != expected {
        let _ = std::fs::remove_file(path);
        return Err("the download is corrupted (checksum mismatch)".into());
    }
    Ok(())
}

/// The file a swap leaves behind, deleted on the next start.
fn old_path(exe: &Path) -> PathBuf {
    let stem = exe
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("FivePlay");
    exe.with_file_name(format!("{stem}.old.exe"))
}
/// Was this copy installed by the MSI (or can it not replace itself)?
fn installed_by_msi(exe: &Path) -> bool {
    let dir = exe.parent().unwrap_or(Path::new("."));
    let in_program_files = ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"]
        .iter()
        .filter_map(std::env::var_os)
        .any(|pf| {
            dir.to_string_lossy()
                .to_lowercase()
                .starts_with(&pf.to_string_lossy().to_lowercase())
        });
    let probe = dir.join(".fiveplay-write-test");
    let writable = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    in_program_files || !writable
}

/// Downloads, verifies and installs `release`, then starts the new version.
fn install(release: &Release) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("cannot find the game: {e}"))?;
    if installed_by_msi(&exe) {
        let asset = release.msi.as_ref().ok_or("the release has no installer")?;
        let msi = std::env::temp_dir().join(format!("FivePlay-{}.msi", release.tag));
        fetch_verified(asset, &msi)?;
        // The installer upgrades the install in place once the game closes.
        let mut command = Command::new("msiexec");
        command.arg("/i").arg(&msi);
        command
            .spawn()
            .map_err(|e| format!("cannot open the installer: {e}"))?;
        return Ok(());
    }
    let asset = release
        .exe
        .as_ref()
        .ok_or("the release has no FivePlay.exe")?;
    let new = exe.with_extension("new");
    fetch_verified(asset, &new)?;
    swap(&exe, &new)?;
    Command::new(&exe)
        .arg(AFTER_UPDATE)
        .spawn()
        .map_err(|e| format!("updated, but cannot restart: {e}"))?;
    Ok(())
}
/// Moves the running `exe` aside and puts `new` in its place.
fn swap(exe: &Path, new: &Path) -> Result<(), String> {
    let old = old_path(exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| format!("cannot replace the game: {e}"))?;
    if let Err(e) = std::fs::rename(new, exe) {
        // Put the original back so the game still starts.
        let _ = std::fs::rename(&old, exe);
        return Err(format!("cannot replace the game: {e}"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(exe, std::fs::Permissions::from_mode(0o755));
    }
    Ok(())
}

/// Opens the release page in the default browser.
pub fn open_page(url: &str) {
    if !url.starts_with("https://") {
        return;
    }
    // The browser version opens a new tab.
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(window) = web_sys::window() {
            let _ = window.open_with_url_and_target(url, "_blank");
        }
        return;
    }
    #[allow(unreachable_code)]
    let result = if cfg!(windows) {
        Command::new("explorer").arg(url).spawn()
    } else if cfg!(target_os = "macos") {
        Command::new("open").arg(url).spawn()
    } else {
        Command::new("xdg-open").arg(url).spawn()
    };
    if let Err(err) = result {
        warn!("Cannot open {url}: {err}");
    }
}

/// Start-up housekeeping, before anything reads the save: wait for the
/// previous instance after a swap, and delete the file it left behind.
pub fn on_start() {
    if std::env::args().any(|a| a == AFTER_UPDATE) {
        std::thread::sleep(std::time::Duration::from_millis(1500));
    }
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old_path(&exe));
    }
}

/// Starts the check once, then rebuilds the menu when the state changes and
/// quits when a new version is taking over.
pub fn update(
    mut updater: ResMut<Updater>,
    options: Res<crate::game::RunOptions>,
    mut state: ResMut<crate::ui::UiState>,
    mut exit: MessageWriter<AppExit>,
) {
    if !updater.started {
        updater.started = true;
        // The browser version is always the latest: the page serves it.
        let off =
            cfg!(target_arch = "wasm32") || std::env::var_os("FIVEPLAY_NO_UPDATE_CHECK").is_some();
        let url = std::env::var("FIVEPLAY_UPDATE_URL").unwrap_or_else(|_| LATEST.into());
        if !off && (!options.smoke_test || std::env::var_os("FIVEPLAY_UPDATE_URL").is_some()) {
            updater.set(State::Checking);
            let shared = updater.shared.clone();
            spawn(move || {
                let next = match fetch(&url).map(|json| parse_release(&json)) {
                    Ok(Some(r)) if is_newer(&r.tag, VERSION) => {
                        info!("Update available: {} (this is {VERSION})", r.tag);
                        State::Available(r)
                    }
                    Ok(Some(r)) => {
                        info!("Up to date: {VERSION} (latest release {})", r.tag);
                        State::UpToDate
                    }
                    Ok(None) => State::Idle,
                    Err(why) => {
                        info!("Update check skipped: {why}");
                        State::Idle
                    }
                };
                if let Ok(mut s) = shared.lock() {
                    *s = next;
                }
            });
        }
    }
    let now = updater.state();
    if matches!(now, State::Available(_)) && std::env::var_os("FIVEPLAY_UPDATE_AUTO").is_some() {
        updater.activate();
    }
    let now = updater.state();
    if now != updater.shown {
        if now == State::Restarting {
            exit.write(AppExit::Success);
        }
        updater.shown = now;
        // Rebuild the menu (button and status line).
        state.0 = crate::game::Screen::Loading;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_compare_by_number() {
        assert_eq!(parse_version("V0.7"), [0, 7]);
        assert_eq!(parse_version("v1.2.3-beta"), [1, 2, 3]);
        assert!(is_newer("V0.7", "0.6.0"));
        assert!(is_newer("v0.6.1", "0.6.0"));
        assert!(is_newer("V0.10", "0.9.5"), "numbers, not text");
        assert!(!is_newer("V0.6", "0.6.0"), "same version");
        assert!(!is_newer("V0.5", "0.6.0"));
        assert!(!is_newer("nightly", "0.6.0"));
    }
    #[test]
    fn release_json_is_read() {
        let json = r#"{
            "tag_name": "V0.7",
            "html_url": "https://github.com/draftiermovie/fiveplay/releases/tag/V0.7",
            "assets": [
                {"name": "FivePlay.msi", "browser_download_url": "https://x/FivePlay.msi",
                 "digest": "sha256:ABCDEF"},
                {"name": "FivePlay.exe", "browser_download_url": "https://x/FivePlay.exe",
                 "digest": "sha256:0123"},
                {"name": "notes.txt", "browser_download_url": "https://x/notes.txt"}
            ]
        }"#;
        let r = parse_release(json).unwrap();
        assert_eq!(r.tag, "V0.7");
        assert_eq!(r.exe.unwrap().sha256.as_deref(), Some("0123"));
        assert_eq!(r.msi.unwrap().sha256.as_deref(), Some("abcdef"));
        assert!(parse_release("{\"message\": \"Not Found\"}").is_none());
        assert!(parse_release("<html>").is_none());
    }
    #[test]
    fn sha256_matches_the_standard() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
    #[test]
    fn swap_replaces_the_file_and_keeps_the_old_one_aside() {
        let dir = std::env::temp_dir().join(format!("fiveplay-swap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("FivePlay.exe");
        let new = dir.join("FivePlay.new");
        std::fs::write(&exe, b"old").unwrap();
        std::fs::write(&new, b"new").unwrap();
        swap(&exe, &new).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert_eq!(std::fs::read(old_path(&exe)).unwrap(), b"old");
        assert!(!new.exists());
        // A failed swap puts the original back.
        assert!(swap(&exe, &dir.join("missing")).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
