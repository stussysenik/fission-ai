//! valoric-render — the Sovereign Microkernel Engine runtime.
//!
//! A sub-10MB, zero-DOM execution engine that turns structured AST into
//! 120 FPS WebGPU graphics. Consumes canonical JSON from valoric-core
//! via NDJSON pipe protocol.

pub mod engine;
pub mod input;
pub mod protocol;
pub mod shader;

pub use engine::{RenderError, Renderer};
pub use input::{FrameDelta, HistoryJournal, InteractiveRegistry};
pub use protocol::{parse_messages, parse_snapshot, MessageReader};
