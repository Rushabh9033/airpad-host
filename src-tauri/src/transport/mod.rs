// TcpServer: tokio listener on 0.0.0.0:9876. Only one active session at
// a time; additional connections are closed immediately.

use std::sync::Arc;

use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tracing::info;

pub mod session;
pub use session::{run_tcp_session, SharedEngine};

use crate::input::CursorEngine;

pub struct TcpServer {
    engine: SharedEngine,
    busy: Arc<Mutex<bool>>,
}

impl TcpServer {
    pub fn new() -> Self {
        let engine = Arc::new(Mutex::new(CursorEngine::new()));
        Self {
            engine,
            busy: Arc::new(Mutex::new(false)),
        }
    }

    pub fn engine(&self) -> SharedEngine {
        self.engine.clone()
    }

    pub async fn run(self, bind: &str) -> std::io::Result<()> {
        let listener = TcpListener::bind(bind).await?;
        info!("airpad-host listening on {}", bind);
        loop {
            let (stream, addr) = match listener.accept().await {
                Ok(v) => v,
                Err(e) => {
                    tracing::warn!("accept error: {}", e);
                    continue;
                }
            };
            let mut busy = self.busy.lock().await;
            if *busy {
                info!("rejecting {} (already connected)", addr);
                drop(stream);
                continue;
            }
            *busy = true;
            drop(busy);

            let engine = self.engine.clone();
            let busy = self.busy.clone();
            tokio::spawn(async move {
                info!("connection from {}", addr);
                run_tcp_session(stream, engine).await;
                info!("disconnected: {}", addr);
                *busy.lock().await = false;
            });
        }
    }
}
