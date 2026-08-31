# Changelog

All notable changes to the Fission AI Sovereign Microkernel Engine.

This file is append-only. Newest entries at the top.

---

## [0.1.0] — 2026-08-31

### Initial release

**Architecture (10 branches locked):**
- UI structure AST (not full behavior)
- Absolute positioning as core IR + flex pre-pass
- Hybrid retained/immediate WebGPU rendering
- MSDF atlas for text rendering
- Explicit state mutation + batched dirty tracking
- Interactive registry + focused target routing + history journal
- Native SwiftUI code emission (AOT compiler)
- Single instanced quad with SDF coverage dispatch
- Per-instance clip rects in shader
- Separate crate in workspace, NDJSON pipe protocol

**Crates:**
- `valoric-core` — IR, canonical serialization, scene generators, patch protocol
- `valoric-render` — wgpu render engine, SDF shaders, input/history journal
- `valoric-bench` — CPU-side benchmark suite
- `valoric-gpu-bench` — Real GPU rendering benchmark
- `valoric-web` — WASM bridge for browser deployment

**Performance (measured on real hardware):**
- GPU: 201 FPS at 100K nodes (p50 frame time 4.01ms)
- CPU: 0.04ms preparation time (19,658 FPS equivalent)
- Single draw call for all geometry
- 4.4MB stripped native binary
- 356KB WASM binary
- 68 bytes per node

**Verified:**
- 100K nodes at 120+ FPS ✅
- Sub-10MB binary ✅
- Single draw call ✅
- Zero DOM, zero JS bridge, zero GC ✅
