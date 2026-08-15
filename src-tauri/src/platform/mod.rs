// Platform-specific cursor / click primitives. We split this from
// `input/` because enigo's high-level move_mouse on Windows uses
// SendInput, which silently no-ops when called from a non-foreground
// thread (which is our case — cursor synthesis happens inside a
// tokio worker). The Windows mouse_event API works from any thread.
//
// On macOS, enigo's CGEvent-based path also needs the calls to come
// from the main thread; for now we fall back to enigo there until we
// hit the same issue. Phase 2 will revisit.

#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "windows")]
pub use windows::move_cursor;

#[cfg(not(target_os = "windows"))]
pub fn move_cursor(_x: i32, _y: i32) -> Result<(), String> {
    // Fallback for non-Windows: callers go through enigo::move_mouse
    // in input/mod.rs. Not used on Windows.
    Err("move_cursor: not implemented for this OS".into())
}
