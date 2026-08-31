//! Protocol: NDJSON ingestion from stdin, socket, or file.

use valoric_core::patch::{Refusal, WireMessage};

/// Read newline-delimited JSON messages from any buffered reader.
///
/// Each line is a complete `WireMessage` (either `Snapshot` or `Patch`).
/// Malformed lines produce `Refusal` values, never panics.
pub struct MessageReader<R: std::io::BufRead> {
    reader: R,
    line_buf: String,
    line_num: usize,
}

impl<R: std::io::BufRead> MessageReader<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            line_buf: String::with_capacity(4096),
            line_num: 0,
        }
    }

    /// Read the next message. Returns `None` at EOF.
    pub fn next(&mut self) -> Option<Result<WireMessage, Refusal>> {
        self.line_buf.clear();
        match self.reader.read_line(&mut self.line_buf) {
            Ok(0) => None,
            Ok(_) => {
                self.line_num += 1;
                let trimmed = self.line_buf.trim();
                if trimmed.is_empty() {
                    return Some(Err(Refusal::new(
                        format!("line {}", self.line_num),
                        "empty line",
                    )));
                }
                Some(
                    serde_json::from_str::<WireMessage>(trimmed).map_err(|e| {
                        Refusal::new(
                            format!("line {}", self.line_num),
                            format!("invalid JSON: {e}"),
                        )
                    }),
                )
            }
            Err(e) => Some(Err(Refusal::new(
                format!("line {}", self.line_num),
                format!("read error: {e}"),
            ))),
        }
    }

    pub fn line_number(&self) -> usize {
        self.line_num
    }
}

/// Convenience: read all messages from a string (for tests).
pub fn parse_messages(input: &str) -> Vec<Result<WireMessage, Refusal>> {
    let cursor = std::io::Cursor::new(input);
    let reader = std::io::BufReader::new(cursor);
    let mut msg_reader = MessageReader::new(reader);
    std::iter::from_fn(|| msg_reader.next()).collect()
}

/// Convenience: parse a single snapshot from JSON.
pub fn parse_snapshot(json: &str) -> Result<Vec<valoric_core::types::NodeInstance>, Refusal> {
    serde_json::from_str::<Vec<valoric_core::types::NodeInstance>>(json)
        .map_err(|e| Refusal::new("snapshot", format!("deserialization failed: {e}")))
}
