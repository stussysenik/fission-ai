# Tasks: render-microkernel

> **Language: Rust 2021 Edition.** Laws are language-independent.

MATLAB law: one step → compile → run its test → inspect → next. Never commit
or stage. Requires `valoric-core` present in workspace.
If the spec is ambiguous, write the question to
`openspec/changes/render-microkernel/NOTES.md` and stop that task — never improvise.

## Phase 1: Skeleton & GPU Context (Day 1)

- [ ] 1. Initialize `crates/valoric-render/` in the workspace. `Cargo.toml`
      with dependencies: `wgpu = "0.20"`, `winit = "0.29"`, `bytemuck = "1.16"`,
      `fontdue = "0.9"`, `serde`, `serde_json`, `valoric-core = { path = "../valoric-core" }`.
      Features: `async-pipe` (tokio). Produce `cargo build -p valoric-render`
      succeeds with empty `lib.rs`.

- [ ] 2. `src/instance.rs` — define `#[repr(C)] NodeInstance`:
      `bounds: [f32; 4]`, `color: [f32; 4]`, `border_radii: [f32; 4]`,
      `clip_rect: [f32; 4]`, `z_index: u32`, `flags: u32`, `primitive_type: u32`.
      Derive `Pod + Zeroable + Copy + Debug`. Test: `assert_eq!(size_of::<NodeInstance>(), 64)`.
      Test: `bytemuck::cast_slice(&[NodeInstance::default()])` produces 64 bytes.

- [ ] 3. `src/engine.rs` — initialize wgpu surface + device + queue.
      Create instance buffer (`wgpu::BufferUsage::VERTEX | COPY_DST`),
      capacity for 256k instances. Stub `render_pass` that issues
      `draw(0..6, 0..instance_count)`. Test: headless `create_engine()`
      initializes without panic (use `wgpu::Backends::PRIMARY` + `noop` adapter
      or `TEST` env to skip surface).

## Phase 2: Shader & Render Pipeline (Day 1–2)

- [ ] 4. `shaders/core.wgsl` — vertex shader: expand 6 indices into quad,
      pass instance attributes, compute local_pos and world_pos.
      Fragment shader: `switch (primitive_type)` dispatch with stub
      functions for each type. Test: `wgpu::Device::create_shader_module`
      compiles without error (valid WGSL).

- [ ] 5. `shaders/core.wgsl` — implement `sdf_rounded_box` function:
      ```wgsl
      fn sdf_rounded_box(p: vec2<f32>, b: vec2<f32>, r: vec4<f32>) -> f32 { ... }
      ```
      Fragment coverage: `clamp(0.5 - dist, 0.0, 1.0)`. Test: unit-test
      the WGSL via `naga` validation (or render-to-texture + pixel readback).

- [ ] 6. `shaders/core.wgsl` — implement MSDF text coverage:
      `median(r,g,b)`, atlas texture sample, `px_dist` derivation,
      `clamp(px_dist + 0.5, 0.0, 1.0)`. Test: render glyph quad,
      verify output alpha matches expected coverage.

## Phase 3: Protocol & Ingestion (Day 2)

- [ ] 7. `src/protocol.rs` — define `WireMessage` enum:
      `Snapshot { version: u64, nodes: Vec<NodeInstance> }` and
      `Patch { delta_us: u64, ops: Vec<PatchOp> }`.
      Deserialize from `&str` via `serde_json`. Test: parse valid snapshot,
      parse valid patch, reject malformed JSON with typed refusal (not panic).

- [ ] 8. `src/protocol.rs` — implement `read_messages<R: BufRead>(reader: R)`
      iterator yielding `Result<WireMessage, Refusal>` over newline-delimited
      JSON. Test: feed 3 NDJSON lines, receive 3 messages. Test: feed
      truncated JSON line, receive `Refusal` with path-qualified message.

- [ ] 9. `src/engine.rs` — wire `apply_snapshot` and `apply_patch` methods.
      Snapshot: replace instance buffer contents, mark all dirty.
      Patch: apply `PatchOp` variants (bounds, color, visibility),
      mark affected indices dirty. Test: snapshot of 100 nodes → buffer
      contains 100 valid instances. Test: patch updates node 42 → only
      instance 42 is dirty.

## Phase 4: Typography (Day 2–3)

- [ ] 10. `src/typography.rs` — `MsdfAtlas` struct: `fontdue::Font`,
       `wgpu::Texture`, `HashMap<GlyphKey, AtlasSlot>`. Method:
       `get_or_rasterize(&mut self, key: GlyphKey) -> AtlasSlot`. On miss:
       generate MSDF via `fontdue`, pack into atlas, grow texture on overflow.
       Test: rasterize glyph 'A' → returns valid `AtlasSlot` with UV rect.
       Test: rasterize same glyph twice → cache hit, no re-rasterization.

- [ ] 11. `src/typography.rs` — `build_text_instances(&self, text: &str,
       font_id: u32, x: f32, y: f32, scale: f32) -> Vec<NodeInstance>`.
       Returns instances with `primitive_type = 2`, correct atlas UVs,
       positioned at `(x, y)` advancing by glyph metrics. Test: "Hello"
       produces 5 instances with monotonically increasing x positions.

## Phase 5: Input & History (Day 3)

- [ ] 12. `src/input.rs` — `InteractiveRegistry` struct: `Vec<NodeId>` of
       interactive nodes. Method: `hit_test(&self, nodes: &[NodeInstance],
       x: f32, y: f32) -> Option<NodeId>`. Test: 10k nodes, 3 interactive,
       click on interactive → returns correct ID. Test: click on passive
       → None.

- [ ] 13. `src/input.rs` — `HistoryJournal` struct: `Vec<FrameDelta>`,
       `cursor: usize`. Method: `append(delta: FrameDelta)`. Method:
       `rewind(steps: usize)` applies `inverse_patches`. Method:
       `forward(steps: usize)` applies `patches`. Test: append 10 deltas,
       rewind 5 → state matches frame 5. Test: forward 5 → state matches
       frame 10 again.

## Phase 6: Binary & Integration (Day 3–4)

- [ ] 14. `src/main.rs` — CLI binary: read NDJSON from stdin (or file arg),
       initialize engine + winit event loop, render frames at 120 FPS.
       Print frame timing to stderr. Test: `cat fixtures/100_nodes.json |
       cargo run --release -p valoric-render` renders without panic,
       prints frame time ≤ 8.3ms.

- [ ] 15. `build.rs` (optional) — pre-bake default system font MSDF atlas at
       compile time, embed as `&'static [u8]`. Test: binary runs without
       shipping font file. Fallback: `fontdue::Font::from_bytes(include_bytes!(...))`.

- [ ] 16. `src/lib.rs` — public API: `pub struct Renderer`, `pub fn new()`,
       `pub fn apply_message(&mut self, msg: WireMessage)`,
       `pub fn render(&mut self) -> Result<(), RenderError>`,
       `pub fn hit_test(&self, x: f32, y: f32) -> Option<NodeId>`.
       Re-export `engine`, `instance`, `protocol`, `typography`, `input`.

## Phase 7: Gates & Verification (Day 4–5)

- [ ] 17. Write `valoric-render/verify.sh` — runs `cargo test -p valoric-render`,
       `cargo build --release --bin valoric-render`, measures binary size
       (must be ≤ 10MB), runs frame timing harness (100k nodes, p99 ≤ 8.3ms).
       Print explicit `NOT PROVEN:` lines for what it cannot claim.

- [ ] 18. Wire `valoric-render/verify.sh` into root `verify.sh`. Run the full
       gate from a clean shell; paste output — including every `NOT PROVEN:` line
       — into `openspec/changes/render-microkernel/NOTES.md`.
