# render-pipeline Specification

## Purpose
The render pipeline is the sovereign execution core of Fission AI. It ingests
a canonical AST (via NDJSON pipe) and paints pixels to a WebGPU surface at
120 FPS with a sub-10MB binary footprint. This spec gates the `engine.rs`,
`instance.rs`, `shaders/core.wgsl`, and `typography.rs` modules — everything
between "AST arrived" and "pixels on screen."

## Requirements

### Requirement: Instance buffer is the sole GPU data boundary
The CPU SHALL communicate with the GPU exclusively through a single
`wgpu::Buffer` of `NodeInstance` structs. No per-node vertex buffers, no
texture per node, no dynamic uniform buffers per draw call.

#### Scenario: Single buffer upload
- **WHEN** 100,000 nodes are loaded via a `snapshot` message
- **THEN** exactly one `wgpu::Buffer` of 6,400,000 bytes (100,000 × 64 bytes)
  is allocated and uploaded via `queue.write_buffer`

#### Scenario: Dirty range upload
- **WHEN** a `patch` message updates nodes at indices [42, 43, 44]
- **THEN** only the byte range [2688, 2880) (3 × 64 bytes) is re-uploaded
  via `queue.write_buffer` with `offset: 2688`
- **AND** the remaining 6,399,808 bytes of the buffer are untouched in VRAM

#### Scenario: Buffer is repr(C) cast
- **WHEN** the engine writes node data into a `&mut [NodeInstance]`
- **THEN** `bytemuck::cast_slice` produces a `&[u8]` with no copying, no
  allocation, and no validation failure (Pod bound)

### Requirement: Single draw call renders all geometry
Every frame, exactly one `draw` call SHALL render all visible nodes. No
per-node draw calls, no per-layer draw calls, no pipeline state switches.

#### Scenario: 100k nodes, one draw call
- **WHEN** the frame encoder issues the render pass
- **THEN** exactly one `draw(0..6, 0..100000)` call is issued
- **AND** the vertex shader expands 6 indices into a quad per instance

#### Scenario: Zero nodes, zero draw calls
- **WHEN** the node list is empty
- **THEN** no `draw` call is issued (instance_count = 0)

#### Scenario: Draw call is pipeline-stable
- **WHEN** 1,000 consecutive frames are rendered
- **THEN** the pipeline, bind groups, and vertex buffers bound are identical
  across all frames (only instance buffer contents change)

### Requirement: Fragment shader dispatches coverage by primitive type
The fragment shader SHALL compute pixel coverage via a `switch` on
`primitive_type`, calling the correct SDF/coverage function for each type.

#### Scenario: Solid quad coverage
- **WHEN** `primitive_type == 0`
- **THEN** coverage = 1.0 for all pixels within the quad bounds
- **AND** the output color equals the instance's `color` attribute

#### Scenario: Rounded rect coverage
- **WHEN** `primitive_type == 1`
- **THEN** coverage is computed via `sdf_rounded_box(local_pos, half_size, radii)`
- **AND** anti-aliasing uses `clamp(0.5 - dist, 0.0, 1.0)` with `dist` in pixels
- **AND** pixels outside the rounded corner have coverage = 0.0

#### Scenario: MSDF text coverage
- **WHEN** `primitive_type == 2`
- **THEN** the shader samples the MSDF atlas texture at `in.uv`
- **THEN** coverage = `clamp(px_dist + 0.5, 0.0, 1.0)` where `px_dist`
  is derived from `median(r, g, b)` of the sampled color
- **AND** text remains pixel-perfect at zoom levels from 0.5× to 64×

#### Scenario: Stroke border coverage
- **WHEN** `primitive_type == 3`
- **THEN** coverage = `clamp(0.5 - outer_dist, 0.0, 1.0) - clamp(0.5 - inner_dist, 0.0, 1.0)`
- **AND** the border width equals the instance's `border_radii.x` value in pixels

#### Scenario: Clip rect discard
- **WHEN** a fragment's world position is outside the instance's `clip_rect`
- **THEN** the fragment is discarded (no color write, no depth write)

### Requirement: Frame budget is enforced
The renderer SHALL complete each frame within 8.3ms (120 FPS budget).

#### Scenario: 100k nodes within budget
- **WHEN** 100,000 nodes are visible and 1,000 are dirty
- **THEN** the total frame time (event poll → encode → submit → present) is ≤ 8.3ms p99

#### Scenario: Zero dirty nodes minimizes work
- **WHEN** no patches arrived since the previous frame
- **THEN** the frame only updates the camera uniform (if changed) and re-encodes
  the draw call — no instance buffer upload occurs
- **AND** frame time is ≤ 0.5ms (measurement overhead only)

### Requirement: MSDF atlas renders glyphs at arbitrary scale
Text SHALL remain pixel-perfect at any zoom level without re-rasterization.

#### Scenario: Glyph caching
- **WHEN** a glyph with key `(font_id, glyph_id, size)` is rendered
- **THEN** the atlas cache is checked first; if a hit, the cached `AtlasSlot`
  (UV rect) is reused with zero rasterization cost
- **AND** on a miss, the glyph is rasterized to MSDF and inserted into the atlas

#### Scenario: Atlas overflow grows texture
- **WHEN** a new glyph does not fit in the current atlas texture
- **THEN** the atlas texture is grown (doubled in the constrained dimension)
  and the glyph is packed into the new space

#### Scenario: Glyph instance uses atlas UV
- **WHEN** a text node with 50 characters is rendered
- **THEN** 50 `NodeInstance` entries with `primitive_type == 2` are appended
  to the instance buffer, each carrying the correct atlas UV rect
- **AND** all 50 glyphs render in the same single draw call as geometry

### Requirement: Binary footprint is bounded
The release binary SHALL be ≤ 10MB stripped.

#### Scenario: Release build size
- **WHEN** `cargo build --release --bin valoric-render` is run with
  `opt-level = 'z'`, `lto = true`, `panic = "abort"`, `strip = true`
- **THEN** the resulting binary on `target/release/valoric-render` is ≤ 10,485,760 bytes

#### Scenario: No runtime dependencies
- **WHEN** the binary is inspected via `ldd` (Linux) or `otool -L` (macOS)
- **THEN** only system libraries are listed (no Vulkan/Mesa/Metal dylibs
  — these are loaded dynamically by the OS, not linked)
