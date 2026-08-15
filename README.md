# Airpad host (Phase 1)

Tauri 2 desktop app — receives binary touch frames from the [airpad phone
client](https://github.com/Rushabh9033/airpad) over TCP and synthesizes OS
pointer events. **macOS** and **Windows x64** only; Linux is out of scope.

## What it does

- Listens on `0.0.0.0:9876`. One TCP stream per phone session.
- Decodes the same wire protocol the phone emits (`airpad/lib/core/protocol`).
- Drives the OS cursor and synthesizes clicks + scroll via `enigo`
  (Windows: `SendInput`; macOS: `CGEventPost`).
- Webview UI built with Vite + React + TS. Shows QR code for pairing,
  live status, and connected-device info.
- Generates a fresh 6-character pairing token on launch.

## Project layout

```
airpad-host/
  src/                           React + TS webview
    pages/
      Pair.tsx                   QR + IP + token
      Status.tsx                 connected device + status pill
    App.tsx
    main.tsx
    styles/app.css
  src-tauri/
    src/
      main.rs                    binary entry
      lib.rs                     Tauri builder + commands + status thread
      protocol/
        messages.rs              mirror Flutter messages.dart
        codec.rs                 length-prefix helpers
      transport/
        mod.rs                   TcpServer (tokio, 0.0.0.0:9876)
        session.rs               per-connection frame loop
      input/
        mod.rs                   CursorEngine (enigo + tap/drag decision)
      pairing/
        mod.rs                   token, IP discovery, QR (qrcode)
      state/
        mod.rs                   AppState (status watch + client info)
      bin/
        smoke_harness.rs         end-to-end self-test, no GUI required
    tauri.conf.json
    Cargo.toml
    Info.plist                   macOS Info.plist (incl. BT usage string)
    entitlements/macos.plist     sandbox:false, network.server:true
    icons/                       minimal placeholder PNG/ICO
  tools/
    send_test_frame.py           cross-language wire-format smoke client
  package.json
  vite.config.ts
  tsconfig.json
  index.html
```

## Wire protocol

The host mirrors the phone's protocol exactly. See the spec in the phone
repo for the byte layout:

- 4-byte LE length prefix + 1-byte type + payload.
- All multi-byte fields LE.
- Coordinates normalized 0.0..1.0 from the phone surface.

| Type ID | Name        | Payload                                                |
|---------|-------------|--------------------------------------------------------|
| 0x1     | HELLO       | utf16-le client_name, u16 screen_w, u16 screen_h        |
| 0x2     | PING        | u64 timestamp_us                                       |
| 0x3     | TOUCH_DOWN  | u16 finger_id, f32 x, f32 y, f32 pressure, u64 t_us    |
| 0x4     | TOUCH_MOVE  | same as TOUCH_DOWN                                     |
| 0x5     | TOUCH_UP    | u16 finger_id                                          |
| 0x6     | SCROLL      | f32 dx, f32 dy                                         |
| 0x7     | BUTTON      | u8 btn, u8 state                                       |
| 0x8     | GESTURE     | u16 kind                                               |

## How to run (dev)

```bash
cd airpad-host
npm install
cd src-tauri
cargo run --release
```

This launches the GUI window. The Pair tab shows the QR; the Status tab
shows the connection state.

`cargo run` (debug) is also fine; release is faster.

## How to build

```bash
cd airpad-host
npm install
npm run build          # builds the webview
cd src-tauri
cargo build --release  # builds the native binary
# Full installer (per platform):
cargo tauri build      # produces .msi / .nsis on Windows, .dmg on macOS
```

## macOS Accessibility — REQUIRED

`enigo` on macOS uses `CGEventPost`. Without **Accessibility** permission
granted to the app, cursor moves and clicks silently no-op. The app will
*look* broken even though it's connected.

On first launch, if the host cannot move the cursor, the Pair tab on
macOS will surface a button that opens
`System Settings → Privacy & Security → Accessibility`. Add `airpad-host`
to the list and toggle it on.

Windows does not need any equivalent permission — `SendInput` works
without elevation.

## Smoke test (no phone needed)

A tiny Python client ships at `tools/send_test_frame.py`:

```bash
# In one terminal — start the host's TCP server (no GUI required).
cd airpad-host/src-tauri
cargo run --release --bin smoke_harness

# In another terminal — send a fake HELLO + TOUCH_DOWN + TOUCH_MOVE + TOUCH_UP.
python tools/send_test_frame.py --host 127.0.0.1 --port 9876
```

You should see `OK: client_name=smoketest` in the first terminal.

A second `cargo run --release --bin smoke_harness` will reject
additional connections — the host enforces single-active-session.

## Smoke test with a real phone

1. Run the host (`cargo run --release`).
2. Make sure the phone is on the same Wi-Fi network.
3. Open the airpad app on the phone, enter the IP shown in the host's
   Pair tab and port 9876, tap Connect.
4. Tap and drag on the phone surface — the host cursor should move with
   ~12 ms feel; two-finger pan scrolls.

## Configuration

None. Pairing token and bind address are hard-coded to Phase 1 defaults
(`0.0.0.0:9876`). Override via env:

- `RUST_LOG=info` (default) or `debug` for verbose tracing.

## Out of scope (Phase 1)

- Linux support.
- BLE transport.
- Three-finger gestures, acceleration curve.
- Right-click via two-finger hold (we synthesize right-click from
  explicit `BUTTON(1)` frames only).
- Code signing / notarization / auto-update.
- Multi-display support (primary only).

## Known caveats

- macOS: if Accessibility is not granted, the app is silent. The Pair
  tab will show a CTA button to open System Settings.
- Windows: SmartScreen warns on first launch of an unsigned binary.
  Click "More info" → "Run anyway".
- The first phone to connect wins; later connections are rejected until
  the first disconnects.
