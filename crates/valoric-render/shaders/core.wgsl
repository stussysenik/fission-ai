// core.wgsl — Single instanced quad pipeline with SDF coverage dispatch.
//
// Every node is a quad instance. The fragment shader computes pixel coverage
// via a switch on primitive_type, calling the correct SDF function.
//
// primitive_type:
//   0 = solid quad (full coverage)
//   1 = rounded rectangle (SDF with corner radii)
//   2 = MSDF text (atlas sample — stub for v0)
//   3 = stroke border (outer SDF - inner SDF)

// --- Constants ---
const TYPE_SOLID_QUAD: u32 = 0u;
const TYPE_ROUNDED_RECT: u32 = 1u;
const TYPE_MSDF_TEXT: u32 = 2u;
const TYPE_STROKE_BORDER: u32 = 3u;

// --- Camera uniform (set per frame) ---
struct Camera {
    pan: vec2<f32>,
    zoom: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> camera: Camera;

// --- Instance data (set per node) ---
struct NodeInstance {
    bounds: vec4<f32>,       // x, y, w, h
    color: vec4<f32>,       // r, g, b, a
    border_radii: vec4<f32>, // tl, tr, br, bl
    clip_rect: vec4<f32>,   // x, y, w, h
    z_index: u32,
    flags: u32,
    primitive_type: u32,
};

// --- Vertex output / fragment input ---
struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec2<f32>,
    @location(1) local_pos: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) bounds: vec4<f32>,
    @location(4) border_radii: vec4<f32>,
    @location(5) clip_rect: vec4<f32>,
    @location(6) primitive_type: u32,
    @location(7) flags: u32,
};

/// Compute quad vertex position from vertex index (two triangles, 6 verts).
fn quad_vert(idx: u32) -> vec2<f32> {
    // Triangle 1: (0,0), (1,0), (0,1)
    // Triangle 2: (0,1), (1,0), (1,1)
    let x = f32(idx == 1u || idx == 4u || idx == 5u);
    let y = f32(idx >= 2u);
    return vec2<f32>(x, y);
}

// --- SDF: rounded rectangle ---
fn sdf_rounded_box(p: vec2<f32>, half_size: vec2<f32>, radii: vec4<f32>) -> f32 {
    // Select radius based on quadrant
    var rad = select(radii.zw, radii.xy, p.y > 0.0);
    rad = select(rad.yx, rad.xy, p.x > 0.0);
    let q = abs(p) - half_size + rad.x;
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - rad.x;
}

// --- Vertex shader ---
@vertex
fn vs_main(
    @builtin(vertex_index) vert_idx: u32,
    @builtin(instance_index) inst_idx: u32,
    @location(0) bounds: vec4<f32>,
    @location(1) color: vec4<f32>,
    @location(2) border_radii: vec4<f32>,
    @location(3) clip_rect: vec4<f32>,
    @location(4) z_index: u32,
    @location(5) node_flags: u32,
    @location(6) primitive_type: u32,
) -> VertexOutput {
    let vert = quad_vert(vert_idx);
    let half_size = bounds.zw * 0.5;
    let center = bounds.xy + half_size;

    // Local position relative to center (for SDF)
    let local = (vert - 0.5) * bounds.zw;

    // World position (before camera transform)
    let world = bounds.xy + vert * bounds.zw;

    // Apply camera transform
    let screen_pos = (world - camera.pan) * camera.zoom;

    // Convert to clip space (assuming 1080p for simplicity, scaled by surface size)
    // The actual viewport scaling happens via the surface config
    var out: VertexOutput;
    out.clip_pos = vec4<f32>(screen_pos.xy, 0.0, 1.0);
    out.world_pos = world;
    out.local_pos = local;
    out.color = color;
    out.bounds = bounds;
    out.border_radii = border_radii;
    out.clip_rect = clip_rect;
    out.primitive_type = primitive_type;
    out.flags = node_flags;
    return out;
}

// --- Fragment shader ---
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Skip invisible nodes
    if ((in.flags & 1u) == 0u) {
        discard;
    }

    // Clip rect discard
    if (in.world_pos.x < in.clip_rect.x || in.world_pos.x > in.clip_rect.x + in.clip_rect.z ||
        in.world_pos.y < in.clip_rect.y || in.world_pos.y > in.clip_rect.y + in.clip_rect.w) {
        discard;
    }

    let half_size = in.bounds.zw * 0.5;
    var alpha: f32 = 1.0;

    switch (in.primitive_type) {
        case TYPE_SOLID_QUAD: {
            alpha = 1.0;
        }
        case TYPE_ROUNDED_RECT: {
            let dist = sdf_rounded_box(in.local_pos, half_size, in.border_radii);
            // Convert distance to pixel-space anti-aliasing
            // Approximate: 1 pixel in local space ≈ 1/bounds.w or 1/bounds.h
            let px_scale = min(in.bounds.z, in.bounds.w);
            alpha = clamp(0.5 - dist / px_scale, 0.0, 1.0);
        }
        case TYPE_MSDF_TEXT: {
            // Stub: render as colored quad (MSDF atlas comes in v1)
            alpha = 1.0;
        }
        case TYPE_STROKE_BORDER: {
            let outer = sdf_rounded_box(in.local_pos, half_size, in.border_radii);
            let inner_half = half_size - vec2<f32>(in.border_radii.x);
            let inner = sdf_rounded_box(in.local_pos, inner_half, in.border_radii);
            let px_scale = min(in.bounds.z, in.bounds.w);
            alpha = clamp(0.5 - outer / px_scale, 0.0, 1.0) - clamp(0.5 - inner / px_scale, 0.0, 1.0);
        }
        default: {
            alpha = 0.0;
        }
    }

    return vec4<f32>(in.color.rgb, in.color.a * alpha);
}
