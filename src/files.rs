//! Named text documents kept beside the save (replays and player-made maps):
//! `<save folder>/<kind>/<name>.txt`, or the browser's local storage in the
//! browser version.

#[cfg(not(target_arch = "wasm32"))]
fn folder(kind: &str) -> std::path::PathBuf {
    let save = crate::save::path();
    save.parent()
        .map_or_else(Default::default, |p| p.join(kind))
}
#[cfg(target_arch = "wasm32")]
fn key(kind: &str, name: &str) -> String {
    format!("fiveplay-{kind}/{name}")
}
/// A name that is safe as a file name: capitals, digits, spaces and dashes.
pub fn clean_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || " -".contains(*c))
        .take(24)
        .collect();
    kept.trim().to_ascii_uppercase()
}
/// Every document of a kind, by name.
pub fn list(kind: &str) -> Vec<String> {
    #[cfg(target_arch = "wasm32")]
    let mut names = crate::platform::storage::keys(&key(kind, ""));
    #[cfg(not(target_arch = "wasm32"))]
    let mut names: Vec<String> = std::fs::read_dir(folder(kind))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            (path.extension()? == "txt").then(|| path.file_stem()?.to_str().map(str::to_string))?
        })
        .collect();
    names.retain(|n| clean_name(n) == *n && !n.is_empty());
    names.sort();
    names
}
pub fn read(kind: &str, name: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    return crate::platform::storage::get(&key(kind, name));
    #[cfg(not(target_arch = "wasm32"))]
    std::fs::read_to_string(folder(kind).join(format!("{name}.txt"))).ok()
}
/// Writes a document; `false` if that failed (a full disk or storage).
pub fn write(kind: &str, name: &str, text: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        crate::platform::storage::set(&key(kind, name), text);
        crate::platform::storage::get(&key(kind, name)).is_some_and(|t| t == text)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let dir = folder(kind);
        let file = dir.join(format!("{name}.txt"));
        // Beside it first, so a crash never leaves half a document.
        let half = dir.join(format!("{name}.tmp"));
        std::fs::create_dir_all(&dir)
            .and_then(|_| std::fs::write(&half, text))
            .and_then(|_| std::fs::rename(&half, &file))
            .is_ok()
    }
}
pub fn delete(kind: &str, name: &str) {
    #[cfg(target_arch = "wasm32")]
    crate::platform::storage::remove(&key(kind, name));
    #[cfg(not(target_arch = "wasm32"))]
    let _ = std::fs::remove_file(folder(kind).join(format!("{name}.txt")));
}
/// The first of `<base> 1`, `<base> 2`, ... that is not taken.
pub fn free_name(kind: &str, base: &str) -> String {
    let taken = list(kind);
    (1..)
        .map(|n| format!("{base} {n}"))
        .find(|name| !taken.contains(name))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_cannot_leave_the_folder() {
        assert_eq!(clean_name("../../Etc/passwd"), "ETCPASSWD");
        assert_eq!(clean_name("  my map-2!  "), "MY MAP-2");
        assert_eq!(clean_name("x".repeat(90).as_str()).len(), 24);
    }
}
