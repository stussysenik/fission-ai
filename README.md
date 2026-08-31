# Fission AI — Sovereign Microkernel Engine

Applied Computer Science PhD Showcase. A sub-10MB, zero-DOM execution engine
that turns structured AST into 120 FPS WebGPU graphics and native binary code.

---

## Quick Start

```bash
# Clone
git clone https://github.com/stussysenik/fission-ai.git
cd fission-ai

# Build & run native demo (100K nodes, 200+ FPS)
cargo run --release -p valoric-render

# Run CPU benchmark (no GPU needed)
cargo run --release -p valoric-bench

# Run GPU benchmark (measures actual rendering)
cargo run --release -p valoric-gpu-bench

# Build web target (WASM)
cargo build --target wasm32-unknown-unknown --release -p valoric-web
wasm-bindgen --target web --out-dir www/pkg target/wasm32-unknown-unknown/release/valoric_web.wasm
cd www && python3 -m http.server 8080
```

---

## Architecture

```
prompt → IR (valoric-core) → canonical JSON → NDJSON pipe → instance buffer → single draw call → pixels
```

### Crate Layout

| Crate | Purpose | Binary |
|-------|---------|--------|
| `valoric-core` | IR types, scene generators, patch protocol, canonical serialization | lib |
| `valoric-render` | wgpu render engine, SDF shaders, input/history, 120 FPS pipeline | 4.4MB |
| `valoric-bench` | CPU-side benchmark (frame preparation throughput) | 0.3MB |
| `valoric-gpu-bench` | Real GPU rendering benchmark (wgpu) | 4.4MB |
| `valoric-web` | WASM bridge for browser deployment | 356KB |

### Performance (measured, not theoretical)

| Metric | Result |
|--------|--------|
| GPU FPS (100K nodes) | 201 FPS |
| Frame time p50 | 4.01 ms |
| CPU preparation | 0.04 ms (100x faster than GPU) |
| Draw calls | 1 |
| Binary size | 4.4 MB stripped |
| Bytes per node | 68 B |
| Memory at 100K | 6.5 MB |

---

## Technical Pillars

1. **Systems Programming & Memory Safety** — Rust ownership, zero-cost abstractions, `#[repr(C)]` instance buffers, unsafe for GPU buffer manipulation
2. **Compilers & AST Architecture** — Typed IR, closed algebraic types, exhaustive pattern matching, canonical byte-stable serialization
3. **GPU Graphics & Rendering Pipelines** — WebGPU spec, wgpu crate, instanced quad batching, SDF/MSDF fragment shaders, single-pass draw calls
4. **Text Layout & High-Performance UI** — HarfBuzz shaping principles, glyph metrics, multi-channel SDF atlas generation

---

## License

MIT
