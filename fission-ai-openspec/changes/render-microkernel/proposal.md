# Proposal: render-microkernel

> **Language: Rust 2021 Edition.** Laws are language-independent.

## Why

The browser-industrial complex (React on V8 on DOM on OS) imposes an
abstraction tax that makes a note-taking app consume 1.5GB of RAM and a
data grid stutter past 5,000 rows. Fission AI's thesis is that this is an
architectural failure, not a hardware limitation — and that the solution is
to strip every middleman away, connecting a typed AST straight to bare metal
via WebGPU and native code emission.

This change builds `valoric-render`: the sovereign runtime microkernel that
proves the thesis. It takes the canonical AST produced by `valoric-core`
(via NDJSON pipe) and renders it at 120 FPS with a sub-10MB binary footprint,
zero DOM, zero WebView, zero JavaScript/Dart runtime. It is the execution
layer that makes Fission AI a replacement for Electron/Flutter/React Native
rather than yet another framework trapped inside them.

The microkernel is the applied CS showcase: it fuses four technical pillars
(systems programming, compiler design, GPU rendering, text layout) into a
single, deterministic, gate-verified artifact. Every architectural decision
in this change was grilled and locked (see `DECISIONS.md`).

## What Changes

### Crate Structure

- **`crates/valoric-render/`** — new crate in the Fission AI workspace.
  Dependencies: `wgpu`, `winit`, `bytemuck`, `fontdue`, `serde`, `serde_json`,
  and `valoric-core` (path dependency for IR/patch types). Optional: `tokio`
  for async pipe feature.

### Core Systems

- **`instance.rs` — the GPU-Rust boundary.** `#[repr(C)] NodeInstance` struct:
  `bounds: [f32; 4]`, `color: [f32; 4]`, `border_radii: [f32; 4]`,
  `clip_rect: [f32; 4]`, `z_index: u32`, `flags: u32`, `primitive_type: u32`.
  Implements `bytemuck::Pod + Zeroable` for zero-copy cast into GPU buffer.
  Total: 64 bytes per node. 100k nodes = 6.4MB instance buffer.

- **`engine.rs` — the render loop.** wgpu surface initialization, instance
  buffer allocation (retained, dirty-tracked), single-pass render pass:
  `draw(0..6, 0..instance_count)`. Camera/transform uniforms updated per frame
  (immediate-mode). Dirty range delta uploads via `queue.write_buffer`.
  Target: 120 FPS (8.3ms frame budget), measured and printed by gate.

- **`shaders/core.wgsl` — the SDF coverage pipeline.** Single instanced quad
  pipeline. Vertex shader expands 6 indices into a quad, passes per-instance
  attributes. Fragment shader dispatches on `primitive_type`:
  `0 = solid quad`, `1 = rounded rect SDF`, `2 = MSDF text`,
  `3 = stroke border SDF`. Per-instance clip rect discard. Anti-aliased
  coverage via `clamp(0.5 - dist, 0.0, 1.0)`.

- **`typography.rs` — the MSDF atlas.** `fontdue`-based multi-channel SDF
  generation. Glyph cache: `HashMap<GlyphKey, AtlasSlot>`. Dynamic atlas
  packing (shelf-packer). Shaping via `rustybuzz` (optional, feature-gated).
  Glyph instances appended to the same `NodeInstance` buffer — text and
  geometry share one draw call.

- **`input.rs` — interactive registry + history journal.** `Vec<NodeId>`
  of interactive nodes (filtered at ingest). Point-in-rect hit testing O(k)
  where k = interactive count (typically <100). `focused_node: Option<NodeId>`
  for keyboard routing. Append-only `HistoryJournal` of `FrameDelta { timestamp_us,
  input_event, patches, inverse_patches }` for infinite time-travel scrubbing.

- **`protocol.rs` — NDJSON ingestion.** Reads newline-delimited JSON from stdin
  or socket. Two message types: `snapshot` (full AST load) and `patch`
  (delta ops). Deserializes into `valoric_core::NodePatch` variants.
  Parsed via `serde_json` (or `simd-json` under feature flag).

- **`main.rs` — the standalone binary.** CLI argument router. Reads NDJSON
  from stdin (default) or file. Initializes `engine::Renderer` + `winit`
  event loop. Prints frame timing diagnostics to stderr.

### The Wire Protocol (NDJSON)

```
{"type": "snapshot", "version": 1, "nodes": [...]}
{"type": "patch", "delta_us": 8333, "ops": [{"op": "bounds", "id": 4, "val": [10, 20, 200, 50]}]}
{"type": "patch", "delta_us": 16666, "ops": [{"op": "color", "id": 4, "val": [1.0, 0.0, 0.0, 1.0]}]}
```

### Performance Gates

- p99 frame time ≤ 8.3ms (120 FPS) with 100k nodes, measured on CI.
- Binary size ≤ 10MB stripped release build (`opt-level = 'z'`, LTO, `panic = "abort"`).
- Instance buffer upload: only dirty ranges via `queue.write_buffer`.
- Single draw call for all geometry: `draw(0..6, 0..N)`.

## Dependencies

- **valoric-core**: IR types (`NodeId`, `NodeKind`, `NodePatch`), canonical
  JSON serialization. Must be present in workspace before task 1.
- **DECISIONS.md**: all 10 architectural branches (layout, rendering, text,
  diff, input, Swift, shader, clipping, bridge protocol) — locked.
- No dependency on Leptos, DOM, browser APIs, or JavaScript.

## Non-goals

- **No DOM/WebView**: zero browser APIs. Pure wgpu surface + winit window.
- **No React/Svelte emission**: that lives in valoric-core. This crate only renders.
- **No Swift/Metal backend**: Swift emission is a valoric-core emit target.
  Metal is a future valoric-render feature (roadmap).
- **No LLM integration**: MCP server lives in valoric-core. This crate only
  consumes the AST it produces.
- **No layout solver**: absolute positioning only. Flex pre-pass is a
  valoric-core transformation step, not a runtime concern.
- **No text shaping in v0**: MSDF glyph rendering yes, but `rustybuzz`
  shaping is feature-gated. v0 renders pre-shaped glyph instances.
- **No multiplayer/collaboration**: single-user local-first only.

## Success criteria

- A student session implements the crate from the spec alone, zero
  clarifying questions, in ≤5 burst days.
- All gates green from a clean clone: `cargo test -p valoric-render`,
  `cargo build --release --bin valoric-render`, frame timing harness.
- 100k instanced nodes render at 120 FPS locked on CI hardware.
- Binary size ≤ 10MB stripped.
- Every malformed NDJSON input produces exactly one typed refusal — never
  a crash, never silent corruption.
- Round-trip property: snapshot → render → patch → render produces
  byte-identical instance buffers for identical inputs.
