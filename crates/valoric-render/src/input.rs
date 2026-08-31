//! Input handling: interactive registry, hit-testing, time-travel journal.

use valoric_core::types::NodeInstance;

/// A frame in the history journal — enables infinite time-travel.
#[derive(Debug, Clone)]
pub struct FrameDelta {
    /// Microseconds since stream start.
    pub timestamp_us: u64,
    /// The patches applied this frame.
    pub patches: Vec<valoric_core::patch::PatchOp>,
    /// Pre-computed inverse patches for instant undo.
    pub inverse_patches: Vec<valoric_core::patch::PatchOp>,
}

/// Append-only event sourcing journal for deterministic replay.
#[derive(Debug, Default)]
pub struct HistoryJournal {
    timeline: Vec<FrameDelta>,
    cursor: usize,
}

impl HistoryJournal {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append a frame delta to the timeline.
    pub fn append(&mut self, delta: FrameDelta) {
        // Truncate any redo history
        self.timeline.truncate(self.cursor);
        self.timeline.push(delta);
        self.cursor = self.timeline.len();
    }

    /// Step backward, returning the inverse patches to apply.
    pub fn rewind(&mut self, steps: usize) -> Option<&[valoric_core::patch::PatchOp]> {
        if self.cursor > 0 {
            let steps = steps.min(self.cursor);
            self.cursor -= steps;
            self.timeline.get(self.cursor).map(|d| d.inverse_patches.as_slice())
        } else {
            None
        }
    }

    /// Step forward, returning the patches to apply.
    pub fn forward(&mut self, steps: usize) -> Option<&[valoric_core::patch::PatchOp]> {
        let available = self.timeline.len() - self.cursor;
        if available > 0 {
            let steps = steps.min(available);
            let idx = self.cursor;
            self.cursor += steps;
            self.timeline.get(idx).map(|d| d.patches.as_slice())
        } else {
            None
        }
    }

    pub fn len(&self) -> usize {
        self.timeline.len()
    }

    pub fn is_empty(&self) -> bool {
        self.timeline.is_empty()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }
}

/// Tracks which nodes are interactive and routes input events.
#[derive(Debug, Default)]
pub struct InteractiveRegistry {
    /// Indices of nodes that accept clicks/hovers.
    interactive_indices: Vec<usize>,
    /// Currently focused node for keyboard input.
    focused_node: Option<usize>,
}

impl InteractiveRegistry {
    /// Build the registry from a node list. Nodes with `interactive: true`
    /// (flag bit 1) are registered.
    pub fn from_nodes(nodes: &[NodeInstance]) -> Self {
        let interactive_indices: Vec<usize> = nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.flags & 2 != 0) // bit 1 = interactive
            .map(|(i, _)| i)
            .collect();
        Self {
            interactive_indices,
            focused_node: None,
        }
    }

    /// Hit-test a point against registered interactive nodes.
    /// Returns the topmost node index (highest z-index wins on overlap).
    pub fn hit_test(&self, nodes: &[NodeInstance], x: f32, y: f32) -> Option<usize> {
        let mut result: Option<usize> = None;
        let mut best_z: u32 = 0;

        for &idx in &self.interactive_indices {
            if let Some(node) = nodes.get(idx) {
                if !node.is_visible() {
                    continue;
                }
                let [nx, ny, nw, nh] = node.bounds;
                if x >= nx && x <= nx + nw && y >= ny && y <= ny + nh {
                    if result.is_none() || node.z_index >= best_z {
                        result = Some(idx);
                        best_z = node.z_index;
                    }
                }
            }
        }
        result
    }

    pub fn focused_node(&self) -> Option<usize> {
        self.focused_node
    }

    pub fn focus(&mut self, idx: usize) {
        self.focused_node = Some(idx);
    }

    pub fn clear_focus(&mut self) {
        self.focused_node = None;
    }
}
