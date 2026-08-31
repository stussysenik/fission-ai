//! Shared types between valoric-core and valoric-render.

use serde::{Deserialize, Serialize};

use crate::ir::NodeKind;

/// The GPU-facing instance struct. 64 bytes, `#[repr(C)]`, Pod-compatible.
///
/// This is the single data boundary between CPU and GPU. Every visible node
/// is one instance in a contiguous buffer uploaded to `wgpu::Buffer`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, bytemuck::Pod, bytemuck::Zeroable)]
pub struct NodeInstance {
    /// Bounding box: [x, y, width, height] in screen pixels.
    pub bounds: [f32; 4],
    /// Color: [r, g, b, a] in linear space, 0.0–1.0.
    pub color: [f32; 4],
    /// Corner radii: [tl, tr, br, bl] in pixels. 0.0 = sharp corner.
    pub border_radii: [f32; 4],
    /// Clip rectangle: [x, y, width, height]. Fragments outside are discarded.
    pub clip_rect: [f32; 4],
    /// Z-index for draw order (sorted before upload).
    pub z_index: u32,
    /// Bit flags: bit 0 = visible.
    pub flags: u32,
    /// Shader dispatch type: see `NodeKind::primitive_type`.
    pub primitive_type: u32,
}

impl NodeInstance {
    /// Create a visible quad instance at (x, y) with size (w, h) and color.
    pub fn quad(x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) -> Self {
        Self {
            bounds: [x, y, w, h],
            color,
            border_radii: [0.0; 4],
            clip_rect: [0.0, 0.0, 100000.0, 100000.0],
            z_index: 0,
            flags: 1, // visible
            primitive_type: NodeKind::Quad.primitive_type(),
        }
    }

    /// Create a visible rounded rectangle instance.
    pub fn rounded_rect(x: f32, y: f32, w: f32, h: f32, radii: f32, color: [f32; 4]) -> Self {
        Self {
            bounds: [x, y, w, h],
            color,
            border_radii: [radii; 4],
            clip_rect: [0.0, 0.0, 100000.0, 100000.0],
            z_index: 0,
            flags: 1,
            primitive_type: NodeKind::RoundedRect.primitive_type(),
        }
    }

    pub fn is_visible(&self) -> bool {
        self.flags & 1 != 0
    }
}

impl Default for NodeInstance {
    fn default() -> Self {
        Self {
            bounds: [0.0; 4],
            color: [1.0, 1.0, 1.0, 1.0],
            border_radii: [0.0; 4],
            clip_rect: [0.0; 4],
            z_index: 0,
            flags: 1,
            primitive_type: 0,
        }
    }
}
