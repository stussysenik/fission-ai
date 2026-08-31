//! Canonical serialization — byte-stable, deterministic JSON.
//!
//! Equal values serialize to equal bytes. This is the contract that makes
//! the wire protocol verifiable across targets.

use serde::{Deserialize, Serialize};

/// A camera/transform uniform. Uploaded once per frame.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Camera {
    /// Pan offset X in pixels.
    pub pan_x: f32,
    /// Pan offset Y in pixels.
    pub pan_y: f32,
    /// Zoom scale factor (1.0 = 100%).
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
        }
    }
}

/// Serialize a snapshot to canonical JSON bytes.
pub fn serialize_snapshot(nodes: &[super::types::NodeInstance]) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(nodes)
}

/// Deserialize canonical JSON bytes to node instances.
pub fn deserialize_snapshot(bytes: &[u8]) -> Result<Vec<super::types::NodeInstance>, serde_json::Error> {
    serde_json::from_slice(bytes)
}

/// Serialize a wire message to a single NDJSON line.
pub fn serialize_message(msg: &super::patch::WireMessage) -> Result<String, serde_json::Error> {
    serde_json::to_string(msg)
}
