import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";

export type Status = {
  status: "disconnected" | "connected";
  client_name: string | null;
  client_screen_w: number | null;
  client_screen_h: number | null;
  since: number | null;
};

export function StatusPage() {
  const [snap, setSnap] = useState<Status | null>(null);

  useEffect(() => {
    invoke<Status>("get_status").then(setSnap).catch(() => undefined);
    const un = listen<Status>("status", (e) => setSnap(e.payload));
    return () => {
      un.then((f) => f()).catch(() => undefined);
    };
  }, []);

  if (!snap) return <p className="muted">Loading...</p>;

  const connected = snap.status === "connected";
  return (
    <div className="status">
      <div className={`pill ${connected ? "ok" : "off"}`}>
        {connected ? "Connected" : "Disconnected"}
      </div>
      {connected && snap.client_name && (
        <div className="client">
          <div className="row">
            <span className="label">Device</span>
            <span className="value">{snap.client_name}</span>
          </div>
          {snap.client_screen_w && snap.client_screen_h && (
            <div className="row">
              <span className="label">Phone screen</span>
              <span className="value mono">
                {snap.client_screen_w} x {snap.client_screen_h}
              </span>
            </div>
          )}
          {snap.since != null && (
            <div className="row">
              <span className="label">Uptime</span>
              <span className="value mono">{snap.since}s</span>
            </div>
          )}
        </div>
      )}
      {!connected && (
        <p className="hint">
          Waiting for a phone to connect. Open the airpad app and scan the QR
          code from the Pair tab.
        </p>
      )}
    </div>
  );
}
