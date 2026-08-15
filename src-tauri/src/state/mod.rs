// AppState: shared between Tauri commands and the TCP server task.
// Holds connection status + the most recent client hello metadata.

use std::sync::Arc;
use std::time::Instant;

use serde::Serialize;
use tokio::sync::{watch, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionStatus {
    Disconnected,
    Connected,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusSnapshot {
    pub status: ConnectionStatus,
    pub client_name: Option<String>,
    pub client_screen_w: Option<u32>,
    pub client_screen_h: Option<u32>,
    pub since: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PairingInfo {
    pub ip: Option<String>,
    pub port: u16,
    pub token: String,
    pub payload: String,
    pub qr_svg: String,
}

pub struct AppState {
    pub status_tx: watch::Sender<ConnectionStatus>,
    pub status_rx: watch::Receiver<ConnectionStatus>,
    pub pairing: Arc<RwLock<PairingInfo>>,
    pub client: Arc<RwLock<ClientInfo>>,
}

#[derive(Debug, Clone, Default)]
pub struct ClientInfo {
    pub name: Option<String>,
    pub screen_w: Option<u32>,
    pub screen_h: Option<u32>,
    pub connected_at: Option<Instant>,
}

impl AppState {
    pub fn new(pairing: PairingInfo) -> Self {
        let (status_tx, status_rx) = watch::channel(ConnectionStatus::Disconnected);
        Self {
            status_tx,
            status_rx,
            pairing: Arc::new(RwLock::new(pairing)),
            client: Arc::new(RwLock::new(ClientInfo::default())),
        }
    }

    pub async fn set_connected(&self, name: String, w: u32, h: u32) {
        let mut c = self.client.write().await;
        c.name = Some(name);
        c.screen_w = Some(w);
        c.screen_h = Some(h);
        c.connected_at = Some(Instant::now());
        drop(c);
        let _ = self.status_tx.send(ConnectionStatus::Connected);
    }

    pub async fn set_disconnected(&self) {
        let mut c = self.client.write().await;
        *c = ClientInfo::default();
        drop(c);
        let _ = self.status_tx.send(ConnectionStatus::Disconnected);
    }

    pub async fn snapshot(&self) -> StatusSnapshot {
        let c = self.client.read().await;
        let status = *self.status_rx.borrow();
        let since = c.connected_at.map(|i| i.elapsed().as_secs());
        StatusSnapshot {
            status,
            client_name: c.name.clone(),
            client_screen_w: c.screen_w,
            client_screen_h: c.screen_h,
            since,
        }
    }
}
