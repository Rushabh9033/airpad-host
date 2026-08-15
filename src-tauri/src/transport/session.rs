// One TCP session. Reads length-prefixed frames, decodes them, and
// feeds them into CursorEngine.
//
// 2-finger pan -> SCROLL substitution happens here: when the active
// finger set has size >= 2, every MOVE event on any finger emits a
// SCROLL (delta from that finger's last position) instead of feeding
// the cursor engine a TOUCH_MOVE.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use futures::StreamExt;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::sync::Mutex;
use tokio_util::codec::{Decoder, Framed, LengthDelimitedCodec};

use crate::input::CursorEngine;
use crate::protocol::codec::MAX_FRAME;
use crate::protocol::messages::{self, Decoded, ScrollEvent};

pub type SharedEngine = Arc<Mutex<CursorEngine>>;

pub async fn run_session<S>(stream: S, engine: SharedEngine)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    {
        let mut eng = engine.lock().await;
        eng.reset_for_new_session();
    }
    let mut framed: Framed<S, LengthDelimitedCodec> = LengthDelimitedCodec::builder()
        .max_frame_length(MAX_FRAME)
        .little_endian()
        .length_field_length(4)
        .length_adjustment(0)
        .new_codec()
        .framed(stream);

    let mut active: HashSet<u16> = HashSet::new();
    let mut last_pos: HashMap<u16, (f32, f32)> = HashMap::new();

    while let Some(frame) = framed.next().await {
        let bytes = match frame {
            Ok(b) => b,
            Err(e) => {
                tracing::warn!("frame read error: {}", e);
                break;
            }
        };
        if bytes.is_empty() {
            continue;
        }
        tracing::info!(
            "rx frame type=0x{:02x} len={} head={:02x?}",
            bytes[0],
            bytes.len(),
            &bytes[..bytes.len().min(16)]
        );
        // Use the typed-touch decoder so DOWN/MOVE are distinguished.
        let msg = if bytes[0] == messages::MSG_TOUCH_DOWN || bytes[0] == messages::MSG_TOUCH_MOVE {
            match messages::decode_touch_typed(bytes[0], &bytes[1..]) {
                Ok(m) => m,
                Err(e) => {
                    tracing::warn!("decode error: {}", e);
                    continue;
                }
            }
        } else {
            match messages::decode(&bytes) {
                Ok(m) => m,
                Err(e) => {
                    tracing::warn!("decode error: {}", e);
                    continue;
                }
            }
        };

        let msg = match msg {
            Decoded::TouchDown(p) => {
                active.insert(p.finger_id);
                last_pos.insert(p.finger_id, (p.x, p.y));
                if active.len() >= 2 {
                    // Don't move cursor while in 2-finger mode.
                    continue;
                }
                Decoded::TouchDown(p)
            }
            Decoded::TouchMove(p) if active.len() >= 2 => {
                let prev = last_pos.insert(p.finger_id, (p.x, p.y));
                if let Some((px, py)) = prev {
                    Decoded::Scroll(ScrollEvent {
                        dx: p.x - px,
                        dy: p.y - py,
                    })
                } else {
                    continue;
                }
            }
            Decoded::TouchMove(p) => {
                last_pos.insert(p.finger_id, (p.x, p.y));
                Decoded::TouchMove(p)
            }
            Decoded::TouchUp(id) => {
                active.remove(&id);
                last_pos.remove(&id);
                Decoded::TouchUp(id)
            }
            other => other,
        };

        let mut eng = engine.lock().await;
        eng.handle(msg).await;
    }

    tracing::info!("session ended");
}

pub async fn run_tcp_session(stream: TcpStream, engine: SharedEngine) {
    // Disable Nagle so small frames go out immediately.
    if let Err(e) = stream.set_nodelay(true) {
        tracing::warn!("set_nodelay failed: {}", e);
    }
    run_session(stream, engine).await
}
