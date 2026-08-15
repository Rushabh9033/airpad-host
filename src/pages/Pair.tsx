import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export type PairingInfo = {
  ip: string | null;
  port: number;
  token: string;
  payload: string;
  qr_svg: string;
};

export function Pair() {
  const [info, setInfo] = useState<PairingInfo | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    invoke<PairingInfo>("get_pairing_info")
      .then(setInfo)
      .catch((e) => setErr(String(e)));
  }, []);

  if (err) return <p className="err">Failed to load: {err}</p>;
  if (!info) return <p className="muted">Loading pairing info...</p>;

  return (
    <div className="pair">
      <div
        className="qr"
        // Safe: the Rust qrcode crate emits a static <svg> with no
        // <script>, no foreignObject, no event handlers. It only
        // contains <path> rectangles for the modules.
        dangerouslySetInnerHTML={{ __html: info.qr_svg }}
      />
      <div className="meta">
        <div className="row">
          <span className="label">IP</span>
          <span className="value mono">{info.ip ?? "(no network)"}</span>
        </div>
        <div className="row">
          <span className="label">Port</span>
          <span className="value mono">{info.port}</span>
        </div>
        <div className="row">
          <span className="label">Token</span>
          <span className="value mono">{info.token}</span>
        </div>
        <div className="row payload">
          <span className="label">Payload</span>
          <span className="value mono">{info.payload}</span>
        </div>
      </div>
      <p className="hint">
        Scan with the airpad phone app, or type the IP and port manually on
        the connection screen.
      </p>
    </div>
  );
}
