// Mirror of the Flutter phone client's protocol.
// Source of truth: airpad/lib/core/protocol/messages.dart
//
// Wire: 4-byte LE length prefix (not parsed here) + 1-byte type + payload.
// All multi-byte fields are little-endian.

use thiserror::Error;

pub const MSG_HELLO: u8 = 0x1;
pub const MSG_PING: u8 = 0x2;
pub const MSG_TOUCH_DOWN: u8 = 0x3;
pub const MSG_TOUCH_MOVE: u8 = 0x4;
pub const MSG_TOUCH_UP: u8 = 0x5;
pub const MSG_SCROLL: u8 = 0x6;
pub const MSG_BUTTON: u8 = 0x7;
pub const MSG_GESTURE: u8 = 0x8;

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)] // pressure/t_us reserved for Phase 2 (hover, latency).
pub struct TouchPoint {
    pub finger_id: u16,
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
    pub t_us: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct ScrollEvent {
    pub dx: f32,
    pub dy: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct ButtonEvent {
    pub button: u8, // 0=left, 1=right
    pub state: u8,  // 0=up, 1=down
}

#[derive(Debug, Clone)]
pub struct HelloMessage {
    pub client_name: String,
    pub screen_w: u16,
    pub screen_h: u16,
}

#[derive(Debug, Error)]
pub enum DecodeError {
    #[error("frame too short: {got} bytes, expected {expected}")]
    Short { got: usize, expected: usize },
    #[error("unknown message type: 0x{0:02x}")]
    UnknownType(u8),
    #[error("invalid utf16 client name")]
    BadName,
}

/// Decode a single framed payload (length prefix already stripped).
/// First byte is the message type id.
pub fn decode(buf: &[u8]) -> Result<Decoded, DecodeError> {
    if buf.is_empty() {
        return Err(DecodeError::Short {
            got: 0,
            expected: 1,
        });
    }
    let t = buf[0];
    let body = &buf[1..];
    match t {
        MSG_HELLO => decode_hello(body),
        MSG_PING => decode_ping(body),
        MSG_TOUCH_DOWN | MSG_TOUCH_MOVE => decode_touch(body),
        MSG_TOUCH_UP => decode_touch_up(body),
        MSG_SCROLL => decode_scroll(body),
        MSG_BUTTON => decode_button(body),
        MSG_GESTURE => decode_gesture(body),
        _ => Err(DecodeError::UnknownType(t)),
    }
}

#[derive(Debug, Clone)]
pub enum Decoded {
    Hello(HelloMessage),
    #[allow(dead_code)] // received but unused in Phase 1.
    Ping(u64),
    TouchDown(TouchPoint),
    TouchMove(TouchPoint),
    TouchUp(u16),
    Scroll(ScrollEvent),
    Button(ButtonEvent),
    #[allow(dead_code)] // tap gesture is advisory; we synthesize clicks ourselves.
    Gesture(u16),
}

// helpers ---------------------------------------------------------------

fn need(buf: &[u8], n: usize) -> Result<(), DecodeError> {
    if buf.len() < n {
        Err(DecodeError::Short {
            got: buf.len(),
            expected: n,
        })
    } else {
        Ok(())
    }
}

fn read_u16(buf: &[u8]) -> u16 {
    u16::from_le_bytes([buf[0], buf[1]])
}

fn read_u32(buf: &[u8]) -> u32 {
    u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]])
}

fn read_u64(buf: &[u8]) -> u64 {
    u64::from_le_bytes([
        buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7],
    ])
}

fn read_f32(buf: &[u8]) -> f32 {
    f32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]])
}

fn decode_hello(body: &[u8]) -> Result<Decoded, DecodeError> {
    // body: u16 screen_w, u16 screen_h, u32 name_len, name_bytes
    // The Flutter side writes `clientName.codeUnits` (UTF-16 code units)
    // one u16 at a time, low byte first. We mirror that by reading pairs
    // of bytes into u16 code units, then converting to String.
    need(body, 2 + 2 + 4)?;
    let screen_w = read_u16(&body[0..2]);
    let screen_h = read_u16(&body[2..4]);
    let name_len_units = read_u32(&body[4..8]) as usize;
    need(body, 8 + name_len_units)?;
    let name_bytes = &body[8..8 + name_len_units];
    if name_len_units % 2 != 0 {
        return Err(DecodeError::BadName);
    }
    let mut units = Vec::with_capacity(name_len_units / 2);
    for i in (0..name_len_units).step_by(2) {
        units.push(u16::from_le_bytes([name_bytes[i], name_bytes[i + 1]]));
    }
    let client_name = String::from_utf16(&units).map_err(|_| DecodeError::BadName)?;
    Ok(Decoded::Hello(HelloMessage {
        client_name,
        screen_w,
        screen_h,
    }))
}

fn decode_ping(body: &[u8]) -> Result<Decoded, DecodeError> {
    need(body, 8)?;
    Ok(Decoded::Ping(read_u64(body)))
}

fn decode_touch(body: &[u8]) -> Result<Decoded, DecodeError> {
    // u16 finger_id, f32 x, f32 y, f32 pressure, u64 t_us
    need(body, 2 + 4 + 4 + 4 + 8)?;
    let finger_id = read_u16(&body[0..2]);
    let x = read_f32(&body[2..6]);
    let y = read_f32(&body[6..10]);
    let pressure = read_f32(&body[10..14]);
    let t_us = read_u64(&body[14..22]);
    let p = TouchPoint {
        finger_id,
        x,
        y,
        pressure,
        t_us,
    };
    // We don't know which variant; caller can disambiguate from frame type.
    // The decoder doesn't see the original type byte, but `decode()` does
    // above. However, the codec dispatches here for both DOWN and MOVE;
    // we use a placeholder. The caller should re-dispatch using the type
    // id. To keep things simple, return TouchMove and let the codec path
    // set the correct variant.
    Ok(Decoded::TouchMove(p))
}

pub fn decode_touch_typed(t: u8, body: &[u8]) -> Result<Decoded, DecodeError> {
    let p = match decode_touch(body)? {
        Decoded::TouchMove(p) => p,
        _ => unreachable!(),
    };
    Ok(match t {
        MSG_TOUCH_DOWN => Decoded::TouchDown(p),
        MSG_TOUCH_MOVE => Decoded::TouchMove(p),
        _ => return Err(DecodeError::UnknownType(t)),
    })
}

fn decode_touch_up(body: &[u8]) -> Result<Decoded, DecodeError> {
    need(body, 2)?;
    Ok(Decoded::TouchUp(read_u16(body)))
}

fn decode_scroll(body: &[u8]) -> Result<Decoded, DecodeError> {
    need(body, 4 + 4)?;
    Ok(Decoded::Scroll(ScrollEvent {
        dx: read_f32(&body[0..4]),
        dy: read_f32(&body[4..8]),
    }))
}

fn decode_button(body: &[u8]) -> Result<Decoded, DecodeError> {
    need(body, 2)?;
    Ok(Decoded::Button(ButtonEvent {
        button: body[0],
        state: body[1],
    }))
}

fn decode_gesture(body: &[u8]) -> Result<Decoded, DecodeError> {
    need(body, 2)?;
    Ok(Decoded::Gesture(read_u16(body)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello_frame() -> Vec<u8> {
        // type=0x1, w=1080, h=2400, name_len=6 (3 UTF-16 code units), name="iOS"
        let mut v = vec![MSG_HELLO];
        v.extend_from_slice(&1080u16.to_le_bytes());
        v.extend_from_slice(&2400u16.to_le_bytes());
        v.extend_from_slice(&6u32.to_le_bytes());
        for c in "iOS".encode_utf16() {
            v.extend_from_slice(&c.to_le_bytes());
        }
        v
    }

    #[test]
    fn decodes_hello() {
        let d = decode(&hello_frame()).unwrap();
        match d {
            Decoded::Hello(h) => {
                assert_eq!(h.client_name, "iOS");
                assert_eq!(h.screen_w, 1080);
                assert_eq!(h.screen_h, 2400);
            }
            _ => panic!("not hello"),
        }
    }

    #[test]
    fn decodes_touch() {
        let mut v = vec![MSG_TOUCH_MOVE];
        v.extend_from_slice(&7u16.to_le_bytes());
        v.extend_from_slice(&0.25f32.to_le_bytes());
        v.extend_from_slice(&0.75f32.to_le_bytes());
        v.extend_from_slice(&0.5f32.to_le_bytes());
        v.extend_from_slice(&12345u64.to_le_bytes());
        let d = decode(&v).unwrap();
        match d {
            Decoded::TouchMove(p) => {
                assert_eq!(p.finger_id, 7);
                assert_eq!(p.x, 0.25);
                assert_eq!(p.y, 0.75);
            }
            _ => panic!("not touch"),
        }
    }
}
