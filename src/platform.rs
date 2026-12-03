//! The few things that differ between the downloaded game and the browser
//! version (WebAssembly), where there is no system clock call, no files and
//! no process id.

/// Wall-clock time in nanoseconds since 1970 (0 if unknown); for seeds and
/// tokens.
pub fn unix_nanos() -> u128 {
    #[cfg(target_arch = "wasm32")]
    {
        (js_sys::Date::now() * 1e6) as u128
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    }
}

/// This copy of the game's process id (0 in the browser).
pub fn process_id() -> u32 {
    #[cfg(target_arch = "wasm32")]
    {
        0
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::process::id()
    }
}

/// Whether the browser has the mouse locked to the game (`None` outside the
/// browser).
pub fn pointer_locked() -> Option<bool> {
    #[cfg(target_arch = "wasm32")]
    {
        let document = web_sys::window()?.document()?;
        Some(document.pointer_lock_element().is_some())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

/// The browser's local storage, which holds the save in the browser version.
#[cfg(target_arch = "wasm32")]
pub mod storage {
    fn local() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }
    pub fn get(key: &str) -> Option<String> {
        local()?.get_item(key).ok()?
    }
    pub fn set(key: &str, value: &str) {
        if let Some(s) = local() {
            if s.set_item(key, value).is_err() {
                bevy::log::warn!("Could not save: the browser's storage is full or blocked");
            }
        }
    }
}
