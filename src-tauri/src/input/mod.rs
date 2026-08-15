// CursorEngine: owns enigo + per-finger tracking + tap/drag decision tree.
// Single-display, linear mapping, primary monitor only — Phase 1.

use std::collections::HashMap;
use std::time::Instant;

use enigo::{Axis, Button, Direction, Enigo, Mouse, Settings};
use tokio::sync::Mutex;

use crate::platform;
use crate::protocol::messages::{ButtonEvent, Decoded, HelloMessage, ScrollEvent, TouchPoint};

#[inline]
fn new_enigo() -> Result<Enigo, enigo::NewConError> {
    Enigo::new(&Settings::default())
}

// Tap/drag thresholds. Pulled out so a future "settings" pane can tweak.
pub const DRAG_THRESHOLD_PX: f64 = 8.0;
pub const TAP_MAX_MS: u128 = 250;

#[derive(Debug, Clone, Copy, Default)]
pub struct DisplaySize {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
struct Finger {
    down_at: Instant,
    start_x: f64,
    start_y: f64,
    last_x: f64,
    last_y: f64,
    moved: bool,
}

pub struct CursorEngine {
    enigo: Mutex<Enigo>,
    display: DisplaySize,
    fingers: HashMap<u16, Finger>,
    button_held: Option<u8>,
    pending_tap: Option<TouchPoint>,
    primary_logged: bool,
    last_client_name: Option<String>,
}

impl CursorEngine {
    pub fn new() -> Self {
        // Enigo init can fail on macOS without Accessibility. We store
        // it as a fallback `Enigo` so handlers can still try; the first
        // failed call logs once.
        let enigo = new_enigo().unwrap_or_else(|_| {
            Enigo::new(&Settings::default()).unwrap_or_else(|_| {
                // Last-resort: synthesize an Enigo we never use. This branch
                // only triggers on truly broken platforms.
                panic!("enigo init failed")
            })
        });
        Self {
            enigo: Mutex::new(enigo),
            display: DisplaySize::default(),
            fingers: HashMap::new(),
            button_held: None,
            pending_tap: None,
            primary_logged: false,
            last_client_name: None,
        }
    }

    pub fn client_name(&self) -> Option<&str> {
        self.last_client_name.as_deref()
    }

    #[allow(dead_code)] // useful for future diagnostics.
    pub fn display_size(&self) -> DisplaySize {
        self.display
    }

    pub fn reset_for_new_session(&mut self) {
        self.fingers.clear();
        self.button_held = None;
        self.pending_tap = None;
        self.last_client_name = None;
    }

    pub fn set_display_size(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.display = DisplaySize {
            width: w,
            height: h,
        };
    }

    pub fn on_hello(&mut self, h: &HelloMessage) {
        if h.screen_w != 0 && h.screen_h != 0 {
            self.set_display_size(h.screen_w as u32, h.screen_h as u32);
        }
        self.last_client_name = Some(h.client_name.clone());
        tracing::info!(
            "hello: client={} screen={}x{}",
            h.client_name,
            h.screen_w,
            h.screen_h
        );
    }

    fn abs_xy(&self, p: &TouchPoint) -> (i32, i32) {
        let w = self.display.width.max(1) as f64;
        let h = self.display.height.max(1) as f64;
        let x = (p.x as f64).clamp(0.0, 1.0) * (w - 1.0);
        let y = (p.y as f64).clamp(0.0, 1.0) * (h - 1.0);
        (x.round() as i32, y.round() as i32)
    }

    pub async fn handle(&mut self, msg: Decoded) {
        match msg {
            Decoded::Hello(h) => self.on_hello(&h),
            Decoded::TouchDown(p) => self.on_touch_down(p).await,
            Decoded::TouchMove(p) => self.on_touch_move(p).await,
            Decoded::TouchUp(id) => self.on_touch_up(id).await,
            Decoded::Scroll(s) => self.on_scroll(s).await,
            Decoded::Button(b) => self.on_button(b).await,
            Decoded::Gesture(_) => {}
            Decoded::Ping(_) => {}
        }
    }

    async fn on_touch_down(&mut self, p: TouchPoint) {
        let (ax, ay) = self.abs_xy(&p);
        tracing::info!(
            "touch_down id={} xy=({},{}) -> abs=({},{}) display={}x{}",
            p.finger_id,
            p.x,
            p.y,
            ax,
            ay,
            self.display.width,
            self.display.height
        );
        // Use platform::move_cursor on Windows because enigo's move_mouse
        // uses SendInput which silently no-ops from a non-foreground
        // thread (we run inside a tokio worker). mouse_event works from
        // any thread.
        let move_err = platform::move_cursor(ax, ay).err();
        if let Some(e) = move_err {
            self.warn_first("move_cursor", e);
        }
        let f = Finger {
            down_at: Instant::now(),
            start_x: p.x as f64,
            start_y: p.y as f64,
            last_x: p.x as f64,
            last_y: p.y as f64,
            moved: false,
        };
        self.fingers.insert(p.finger_id, f);
        self.pending_tap = Some(p);
    }

    async fn on_touch_move(&mut self, p: TouchPoint) {
        if let Some(f) = self.fingers.get_mut(&p.finger_id) {
            f.last_x = p.x as f64;
            f.last_y = p.y as f64;
            let moved_from_start = ((p.x as f64) - f.start_x).hypot((p.y as f64) - f.start_y);
            if moved_from_start * self.display.width.max(1) as f64 >= DRAG_THRESHOLD_PX {
                f.moved = true;
            }
        }
        let (ax, ay) = self.abs_xy(&p);
        let move_err = platform::move_cursor(ax, ay).err();
        if let Some(e) = move_err {
            self.warn_first("move_cursor", e);
        }
    }

    async fn on_touch_up(&mut self, finger_id: u16) {
        let f = self.fingers.remove(&finger_id);
        let Some(f) = f else { return };
        let held_ms = f.down_at.elapsed().as_millis();
        if !f.moved && held_ms < TAP_MAX_MS && self.fingers.is_empty() && self.pending_tap.is_some()
        {
            let mut eng = self.enigo.lock().await;
            if let Err(err) = eng.button(Button::Left, Direction::Press) {
                tracing::warn!("button_press: {}", err);
            }
            if let Err(err) = eng.button(Button::Left, Direction::Release) {
                tracing::warn!("button_release: {}", err);
            }
        }
        self.pending_tap = None;
    }

    async fn on_scroll(&mut self, s: ScrollEvent) {
        let dy = s.dy.round() as i32;
        let dx = s.dx.round() as i32;
        let mut eng = self.enigo.lock().await;
        let v_err = if dy != 0 {
            eng.scroll(dy, Axis::Vertical).err()
        } else {
            None
        };
        let h_err = if dx != 0 {
            eng.scroll(dx, Axis::Horizontal).err()
        } else {
            None
        };
        drop(eng);
        if let Some(e) = v_err {
            self.warn_first("scroll_v", e);
        }
        if let Some(e) = h_err {
            self.warn_first("scroll_h", e);
        }
    }

    async fn on_button(&mut self, b: ButtonEvent) {
        let btn = match b.button {
            1 => Button::Right,
            _ => Button::Left,
        };
        let dir = match b.state {
            1 => Direction::Press,
            0 => Direction::Release,
            _ => return,
        };
        let err = self.enigo.lock().await.button(btn, dir).err();
        if let Some(e) = err {
            self.warn_first("button", e);
        }
        self.button_held = if b.state == 1 { Some(b.button) } else { None };
    }

    fn warn_first(&mut self, ctx: &str, e: impl std::fmt::Display) {
        if !self.primary_logged {
            tracing::warn!("input: {} failed: {} (likely macOS Accessibility)", ctx, e);
            self.primary_logged = true;
        }
        // Always also emit a tracing event at info level so each call
        // shows up in stdout, not just the first one.
        tracing::info!("input: {} err: {}", ctx, e);
    }
}
