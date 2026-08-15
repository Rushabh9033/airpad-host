// Pairing: random token, IP discovery, QR payload + PNG rendering.

use get_if_addrs::{get_if_addrs, IfAddr};
use qrcode::render::svg;
use qrcode::QrCode;
use rand::seq::SliceRandom;

pub const PORT: u16 = 9876;

pub fn generate_token() -> String {
    // Alphanumeric, 6 chars. Excludes confusable chars (0/O, 1/I/L).
    const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut rng = rand::thread_rng();
    (0..6)
        .map(|_| *ALPHABET.choose(&mut rng).unwrap() as char)
        .collect()
}

pub fn first_local_ipv4() -> Option<String> {
    let mut addrs: Vec<String> = get_if_addrs()
        .ok()?
        .into_iter()
        .filter_map(|i| match i.addr {
            IfAddr::V4(v4) if !v4.is_loopback() => Some(v4.ip.to_string()),
            _ => None,
        })
        .collect();
    addrs.sort();
    addrs.into_iter().next()
}

pub fn build_payload(ip: &str, port: u16, token: &str) -> String {
    format!("airpad://{}:{}/{}", ip, port, token)
}

pub fn qr_svg(payload: &str) -> Result<String, String> {
    let code = QrCode::new(payload.as_bytes()).map_err(|e| e.to_string())?;
    let svg = code
        .render::<svg::Color<'_>>()
        .min_dimensions(200, 200)
        .build();
    Ok(svg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_is_alphanumeric_six() {
        let t = generate_token();
        assert_eq!(t.len(), 6);
        assert!(t.chars().all(|c| c.is_ascii_alphanumeric()));
    }

    #[test]
    fn payload_format() {
        assert_eq!(
            build_payload("192.168.1.42", 9876, "X7K9P2"),
            "airpad://192.168.1.42:9876/X7K9P2"
        );
    }
}
