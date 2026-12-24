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
    /// The names after `prefix` of everything stored under it.
    pub fn keys(prefix: &str) -> Vec<String> {
        let Some(s) = local() else {
            return Vec::new();
        };
        (0..s.length().unwrap_or(0))
            .filter_map(|i| s.key(i).ok()?)
            .filter_map(|k| k.strip_prefix(prefix).map(str::to_string))
            .collect()
    }
    pub fn remove(key: &str) {
        if let Some(s) = local() {
            let _ = s.remove_item(key);
        }
    }
    pub fn set(key: &str, value: &str) {
        if let Some(s) = local() {
            if s.set_item(key, value).is_err() {
                bevy::log::warn!("Could not save: the browser's storage is full or blocked");
            }
        }
    }
}

/// Touch input in the browser, read straight from the page's pointer events
/// (the engine reports web touches at 0, 0). Each event is (kind, finger,
/// x, y) in CSS pixels: kind 0 down, 1 move, 2 up or cancelled.
#[cfg(target_arch = "wasm32")]
pub mod web_touch {
    use std::cell::RefCell;
    use wasm_bindgen::{JsCast, closure::Closure};
    thread_local! {
        static EVENTS: RefCell<Vec<(u8, u64, f32, f32)>> = const { RefCell::new(Vec::new()) };
        static INSTALLED: RefCell<bool> = const { RefCell::new(false) };
    }
    /// Starts listening on the game's canvas (once).
    pub fn install() {
        if INSTALLED.with(|i| i.replace(true)) {
            return;
        }
        let Some(canvas) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("fiveplay"))
        else {
            INSTALLED.with(|i| *i.borrow_mut() = false);
            return;
        };
        for (name, kind) in [
            ("pointerdown", 0u8),
            ("pointermove", 1),
            ("pointerup", 2),
            ("pointercancel", 2),
        ] {
            let listener = Closure::<dyn FnMut(web_sys::PointerEvent)>::new(
                move |e: web_sys::PointerEvent| {
                    if e.pointer_type() != "touch" {
                        return;
                    }
                    let event = (
                        kind,
                        e.pointer_id() as u64,
                        e.client_x() as f32,
                        e.client_y() as f32,
                    );
                    EVENTS.with(|q| q.borrow_mut().push(event));
                },
            );
            // Capture phase: before the engine's own handlers see it.
            let _ = canvas.add_event_listener_with_callback_and_bool(
                name,
                listener.as_ref().unchecked_ref(),
                true,
            );
            // Lives as long as the page.
            listener.forget();
        }
    }
    /// The events since the last call.
    pub fn drain() -> Vec<(u8, u64, f32, f32)> {
        EVENTS.with(|q| std::mem::take(&mut *q.borrow_mut()))
    }
}
