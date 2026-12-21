//! In-memory bounded output tail for a future cron runner.
//!
//! This is not a scheduler, a process launcher, a redactor, or an IPC contract.
//! Output may contain secrets; do not log, broadcast, or display it by default.

use myenv_core::cron_repository::MAX_OUTPUT_TAIL_BYTES;
use std::collections::VecDeque;

/// Holds at most the last `MAX_OUTPUT_TAIL_BYTES` raw bytes for one stream.
///
/// Use separate instances for stdout and stderr; this type does not establish an
/// ordering between streams. It deliberately does not implement `Debug`, `Clone`,
/// or serialization, because the buffer can contain credentials.
pub struct CronOutputTail {
    bytes: VecDeque<u8>,
    truncated: bool,
}

impl Default for CronOutputTail {
    fn default() -> Self {
        Self::new()
    }
}

impl CronOutputTail {
    pub fn new() -> Self {
        Self {
            bytes: VecDeque::new(),
            truncated: false,
        }
    }

    /// Appends a chunk, discarding only the oldest bytes when the bound is exceeded.
    /// The caller must continue draining pipes even after truncation.
    pub fn append(&mut self, chunk: &[u8]) {
        if chunk.len() >= MAX_OUTPUT_TAIL_BYTES {
            if !self.bytes.is_empty() || chunk.len() > MAX_OUTPUT_TAIL_BYTES {
                self.truncated = true;
            }
            self.bytes.clear();
            self.bytes.extend(&chunk[chunk.len() - MAX_OUTPUT_TAIL_BYTES..]);
            return;
        }

        let excess = self.bytes.len().saturating_add(chunk.len())
            .saturating_sub(MAX_OUTPUT_TAIL_BYTES);
        if excess > 0 {
            self.truncated = true;
            drop(self.bytes.drain(..excess));
        }
        self.bytes.extend(chunk);
    }

    /// Reports discarded raw input; UTF-8 conversion may also trim leading bytes.
    pub fn was_truncated(&self) -> bool {
        self.truncated
    }

    /// Produces a UTF-8-lossy tail capped in bytes for `FinishRunInput.output_tail`.
    /// It does not redact secrets. Decoding may itself discard leading bytes when
    /// replacement characters expand invalid UTF-8 past the persistence limit.
    pub fn to_persistable_string(&self) -> String {
        let bytes: Vec<u8> = self.bytes.iter().copied().collect();
        let output = String::from_utf8_lossy(&bytes).into_owned();
        let mut start = output.len().saturating_sub(MAX_OUTPUT_TAIL_BYTES);
        while !output.is_char_boundary(start) {
            start += 1;
        }
        output[start..].to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_last_bytes_and_tracks_truncation() {
        let mut tail = CronOutputTail::new();
        tail.append(&vec![b'a'; MAX_OUTPUT_TAIL_BYTES - 2]);
        tail.append(b"bc");
        assert!(!tail.was_truncated());
        tail.append(b"def");
        assert!(tail.was_truncated());
        let output = tail.to_persistable_string();
        assert_eq!(output.len(), MAX_OUTPUT_TAIL_BYTES);
        assert!(output.ends_with("bcdef"));
    }

    #[test]
    fn large_chunks_are_bounded_and_utf8_safe() {
        let mut tail = CronOutputTail::new();
        let mut chunk = vec![0xff; MAX_OUTPUT_TAIL_BYTES + 1];
        chunk.extend_from_slice("akhir".as_bytes());
        tail.append(&chunk);
        let output = tail.to_persistable_string();
        assert!(tail.was_truncated());
        assert!(output.len() <= MAX_OUTPUT_TAIL_BYTES);
        assert!(output.ends_with("akhir"));
    }

    #[test]
    fn decodes_multibyte_character_split_across_chunks() {
        let mut tail = CronOutputTail::new();
        tail.append(&[0xe2]);
        tail.append(&[0x82, 0xac]);
        assert_eq!(tail.to_persistable_string(), "€");
        assert!(!tail.was_truncated());
    }
}
