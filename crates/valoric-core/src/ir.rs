//! The typed Intermediate Representation — the single source of truth.
//!
//! Faithful subset of the full valoric kernel IR, containing only the
//! types that valoric-render needs: nodes, values, identities.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Identity newtypes. Branded types prevent mixing NodeId and CellId.
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NodeId(pub String);

impl std::fmt::Display for NodeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::fmt::Debug for NodeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "NodeId({})", self.0)
    }
}

// ---------------------------------------------------------------------------
// Closed enums. No variant is widened without a decision.
// ---------------------------------------------------------------------------

/// The kinds of nodes the renderer understands. Extending this set requires
/// updating the shader's `primitive_type` dispatch — the compiler will fail
/// to compile if a variant is unhandled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeKind {
    Quad,
    RoundedRect,
    Text,
}

impl NodeKind {
    /// The `primitive_type` flag passed to the GPU shader.
    pub fn primitive_type(self) -> u32 {
        match self {
            NodeKind::Quad => 0,
            NodeKind::RoundedRect => 1,
            NodeKind::Text => 2,
        }
    }
}

/// Layout direction for stacks (used by the flex pre-pass, not the renderer).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dir {
    DH,
    DV,
}

// ---------------------------------------------------------------------------
// Values
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Val {
    VInt(i64),
    VStr(String),
    VBool(bool),
}
