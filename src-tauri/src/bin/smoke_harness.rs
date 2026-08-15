// Smoke harness: spins up the TCP server + CursorEngine on localhost,
// then drives a fake phone from the same process. Verifies the wire
// protocol round-trips through the real transport without needing a
// Tauri window.
//
// Run with: cargo run --bin smoke_harness

use std::time::Duration;

use futures::SinkExt;
use tokio::net::TcpStream;
use tokio_util::codec::{Decoder, Framed, LengthDelimitedCodec};

use airpad_host_lib::{
    pairing::PORT,
    protocol::codec::MAX_FRAME,
    protocol::messages,
    transport::TcpServer,
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server = TcpServer::new();
    let engine = server.engine();
    let bind = format!("127.0.0.1:{}", PORT);
    tokio::spawn(async move {
        if let Err(e) = server.run(&bind).await {
            eprintln!("server error: {}", e);
        }
    });

    tokio::time::sleep(Duration::from_millis(200)).await;

    let stream = TcpStream::connect(("127.0.0.1", PORT)).await?;
    stream.set_nodelay(true)?;
    let mut framed: Framed<TcpStream, LengthDelimitedCodec> = LengthDelimitedCodec::builder()
        .max_frame_length(MAX_FRAME)
        .little_endian()
        .length_field_length(4)
        .length_adjustment(0)
        .new_codec()
        .framed(stream);

    // HELLO: type=1, w=1080, h=2400, name_len, name_bytes (utf-16-le code units)
    let mut hello = Vec::new();
    hello.push(messages::MSG_HELLO);
    hello.extend_from_slice(&1080u16.to_le_bytes());
    hello.extend_from_slice(&2400u16.to_le_bytes());
    let name: Vec<u8> = "smoketest"
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect();
    hello.extend_from_slice(&(name.len() as u32).to_le_bytes());
    hello.extend_from_slice(&name);
    framed.send(bytes::Bytes::from(hello)).await?;

    // TOUCH_DOWN at (0.5, 0.5)
    let mut td = Vec::new();
    td.push(messages::MSG_TOUCH_DOWN);
    td.extend_from_slice(&1u16.to_le_bytes());
    td.extend_from_slice(&0.5f32.to_le_bytes());
    td.extend_from_slice(&0.5f32.to_le_bytes());
    td.extend_from_slice(&0.5f32.to_le_bytes());
    td.extend_from_slice(&0u64.to_le_bytes());
    framed.send(bytes::Bytes::from(td)).await?;

    // Hold the "tap" briefly, then release.
    tokio::time::sleep(Duration::from_millis(150)).await;
    let mut tu = Vec::new();
    tu.push(messages::MSG_TOUCH_UP);
    tu.extend_from_slice(&1u16.to_le_bytes());
    framed.send(bytes::Bytes::from(tu)).await?;

    tokio::time::sleep(Duration::from_millis(300)).await;

    let eng = engine.lock().await;
    match eng.client_name() {
        Some(n) => println!("OK: client_name={}", n),
        None => println!("FAIL: no client_name recorded"),
    }
    Ok(())
}
