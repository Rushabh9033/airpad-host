// Windows mouse_event wrapper.
//
// mouse_event (the older Win32 API) accepts MOUSEEVENTF_MOVE = 0x0001
// and writes dx/dy into the existing cursor position. We use absolute
// mode (MOUSEEVENTF_ABSOLUTE = 0x8000) which expects coordinates in
// the 0..65535 normalized space — independent of monitor resolution.
//
// Unlike SendInput, mouse_event can be called from any thread; the
// cursor updates reliably even when our caller is a tokio worker.

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    mouse_event, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_MOVE,
};

const ABS_MAX: i32 = 0xFFFF;

pub fn move_cursor(x: i32, y: i32) -> Result<(), String> {
    // Map (x, y) in pixel space to 0..65535 normalized.
    // We don't have screen size here; the caller passes pixels already
    // and we use the screen size from GetSystemMetrics at runtime.
    let (sw, sh) = screen_size();
    let nx = if sw > 0 {
        ((x.clamp(0, sw - 1) as i64 * ABS_MAX as i64) / (sw as i64 - 1)) as i32
    } else {
        0
    };
    let ny = if sh > 0 {
        ((y.clamp(0, sh - 1) as i64 * ABS_MAX as i64) / (sh as i64 - 1)) as i32
    } else {
        0
    };
    unsafe {
        mouse_event(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE, nx, ny, 0, 0);
    }
    Ok(())
}

fn screen_size() -> (i32, i32) {
    // GetSystemMetrics(SM_CXSCREEN) and SM_CYSCREEN. Use raw FFI to
    // avoid pulling a heavy crate just for this.
    #[link(name = "user32")]
    extern "system" {
        fn GetSystemMetrics(n: i32) -> i32;
    }
    const SM_CXSCREEN: i32 = 0;
    const SM_CYSCREEN: i32 = 1;
    unsafe {
        (
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
        )
    }
}
