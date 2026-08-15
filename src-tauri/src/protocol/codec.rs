// 4-byte little-endian length prefix + payload.
// Used by tokio-util's LengthDelimitedCodec builder — we don't write our
// own framing since tokio-util already does it correctly. This module
// holds any host-side helpers (e.g., framing a reply).

pub const PREFIX_LEN: usize = 4;
pub const MAX_FRAME: usize = 1 << 20; // 1 MiB sanity cap, matches Flutter.

#[allow(dead_code)] // reserved for Phase 2 host->phone frames.
pub fn encode_frame(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(PREFIX_LEN + payload.len());
    let len = payload.len() as u32;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(payload);
    out
}
