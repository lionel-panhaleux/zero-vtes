//! Base64 + gzip JSON encoding for Unlock-boundary [`TurnSnapshot`]s
//! (`Entry::Checkpoint`).

use std::io::{Read, Write};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use zvtes::snapshot::TurnSnapshot;

pub fn encode(snap: &TurnSnapshot) -> String {
    let json = serde_json::to_vec(snap).expect("TurnSnapshot serializes");
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(&json).expect("gzip write");
    let compressed = gz.finish().expect("gzip finish");
    STANDARD.encode(compressed)
}

pub fn decode(encoded: &str) -> Result<TurnSnapshot, String> {
    let compressed = STANDARD
        .decode(encoded)
        .map_err(|e| format!("checkpoint base64: {e}"))?;
    let mut gz = GzDecoder::new(&compressed[..]);
    let mut json = Vec::new();
    gz.read_to_end(&mut json)
        .map_err(|e| format!("checkpoint gzip: {e}"))?;
    serde_json::from_slice(&json).map_err(|e| format!("checkpoint json: {e}"))
}
