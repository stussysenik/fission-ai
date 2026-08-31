//! Shader source — embedded at compile time via `include_str!`.

/// The core WGSL shader: instanced quad pipeline with SDF dispatch.
pub const CORE_SHADER: &str = include_str!("../shaders/core.wgsl");
