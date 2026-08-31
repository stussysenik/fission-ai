//! The patch protocol — mutations that flow from compiler to renderer.
//!
//! Two message types: `Snapshot` (full AST load) and `Patch` (delta).
//! Serialized as newline-delimited JSON (NDJSON) over a pipe or socket.

use serde::{Deserialize, Serialize};

use crate::types::NodeInstance;

/// A complete scene load. Replaces the entire node buffer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub version: u64,
    pub nodes: Vec<NodeInstance>,
}

/// A delta update. Only changed nodes are transmitted.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Patch {
    /// Microseconds since stream start.
    pub delta_us: u64,
    pub ops: Vec<PatchOp>,
}

/// A single mutation operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum PatchOp {
    /// Update a node's bounding box [x, y, w, h].
    Bounds { id: usize, val: [f32; 4] },
    /// Update a node's color [r, g, b, a].
    Color { id: usize, val: [f32; 4] },
    /// Update visibility.
    Visibility { id: usize, visible: bool },
}

/// The top-level wire message.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WireMessage {
    Snapshot(Snapshot),
    Patch(Patch),
}

/// A typed rejection with path and message — never a crash, never silent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Refusal {
    pub path: String,
    pub message: String,
}

impl Refusal {
    pub fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}
