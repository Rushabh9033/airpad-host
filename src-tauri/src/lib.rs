// Tauri entry point. Builds the app, exposes commands to the webview,
// and spawns the TCP server on a dedicated background tokio runtime.

mod input;
pub mod pairing;
mod platform;
pub mod protocol;
mod state;
pub mod transport;

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Mutex;
use tracing_subscriber::EnvFilter;

use crate::input::CursorEngine;
use crate::pairing::{build_payload, first_local_ipv4, generate_token, qr_svg, PORT};
use crate::state::{AppState, PairingInfo, StatusSnapshot};
use crate::transport::TcpServer;

pub struct AppCtx {
    pub state: Arc<AppState>,
}

#[derive(Serialize)]
struct CmdError {
    message: String,
}

impl<E: std::fmt::Display> From<E> for CmdError {
    fn from(e: E) -> Self {
        Self {
            message: e.to_string(),
        }
    }
}

#[tauri::command]
async fn get_pairing_info(state: State<'_, Arc<AppState>>) -> Result<PairingInfo, CmdError> {
    Ok(state.pairing.read().await.clone())
}

#[tauri::command]
async fn get_status(state: State<'_, Arc<AppState>>) -> Result<StatusSnapshot, CmdError> {
    Ok(state.snapshot().await)
}

#[cfg(target_os = "macos")]
#[tauri::command]
async fn open_accessibility_settings() -> Result<(), CmdError> {
    let _ = std::process::Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
        .status();
    Ok(())
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
async fn open_accessibility_settings() -> Result<(), CmdError> {
    Ok(())
}

fn build_pairing() -> PairingInfo {
    let ip = first_local_ipv4();
    let token = generate_token();
    let payload = match &ip {
        Some(i) => build_payload(i, PORT, &token),
        None => format!("airpad://unknown:{}/{}", PORT, token),
    };
    let qr_svg = qr_svg(&payload).unwrap_or_else(|e| {
        tracing::warn!("qr render failed: {}", e);
        String::new()
    });
    PairingInfo {
        ip,
        port: PORT,
        token,
        payload,
        qr_svg,
    }
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let pairing = build_pairing();
    let state = Arc::new(AppState::new(pairing));
    let server = TcpServer::new();
    let engine: Arc<Mutex<CursorEngine>> = server.engine();
    let bind = format!("0.0.0.0:{}", PORT);
    let state_for_tcp = state.clone();

    // TCP server thread. Hooks into AppState when a HELLO arrives.
    std::thread::Builder::new()
        .name("airpad-tcp".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tcp runtime");
            rt.block_on(async move {
                if let Err(e) = server.run(&bind).await {
                    tracing::error!("tcp server exited: {}", e);
                }
            });
        })
        .expect("spawn tcp thread");

    // Status broadcaster thread.
    let state_bcast = state.clone();
    let engine_bcast = engine.clone();
    std::thread::Builder::new()
        .name("airpad-status".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("status runtime");
            rt.block_on(async move {
                let mut last_status = None;
                let mut last_name: Option<String> = None;
                loop {
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                    let status = *state_bcast.status_rx.borrow();
                    let name = {
                        let eng = engine_bcast.lock().await;
                        eng.client_name().map(|s| s.to_string())
                    };
                    if status != last_status.unwrap_or(status) {
                        last_status = Some(status);
                        // status changes are pushed via setup() emitter;
                        // we just keep the loop alive.
                    }
                    if name != last_name {
                        if let Some(n) = name.clone() {
                            state_bcast.set_connected(n, 0, 0).await;
                        } else if last_name.is_some() {
                            state_bcast.set_disconnected().await;
                        }
                        last_name = name;
                    }
                }
            });
        })
        .expect("spawn status thread");

    tauri::Builder::default()
        .manage(state.clone())
        .manage(AppCtx {
            state: state.clone(),
        })
        .invoke_handler(tauri::generate_handler![
            get_pairing_info,
            get_status,
            open_accessibility_settings
        ])
        .setup(move |app| {
            let app_handle: AppHandle = app.handle().clone();
            let state_clone = state_for_tcp.clone();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("emit runtime");
                rt.block_on(async move {
                    let mut rx = state_clone.status_rx.clone();
                    while rx.changed().await.is_ok() {
                        let snap = state_clone.snapshot().await;
                        let _ = app_handle.emit("status", &snap);
                    }
                });
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run tauri application");
}
