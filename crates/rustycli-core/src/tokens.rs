//! Offline approximate token counting.
use crate::engine::Stream;
/// A replaceable counter for complete text inputs.
pub trait TokenCounter {
    /// Count tokens, exactly or approximately.
    fn count(&self, text: &str) -> usize;
    /// Count a complete rendered line, including the trailing newline.
    fn count_line(&self, text: &str) -> usize {
        self.count(&format!("{text}\n"))
    }
}
/// Estimate one token per four Unicode scalar values, rounded up.
pub struct Estimator;
impl TokenCounter for Estimator {
    fn count(&self, text: &str) -> usize {
        text.chars().count().div_ceil(4)
    }
    fn count_line(&self, text: &str) -> usize {
        text.chars().count() / 4 + 1
    }
}
/// Incremental estimator for raw bytes. Count UTF-8 leading bytes across chunk boundaries.
#[derive(Default)]
pub struct ByteCounter([u64; 2]);
impl ByteCounter {
    /// Observe bytes from the specified stream.
    pub fn add(&mut self, s: Stream, data: &[u8]) {
        self.0[usize::from(s == Stream::Err)] +=
            data.iter().filter(|b| **b & 0xc0 != 0x80).count() as u64;
    }
    /// Return the estimated total for both streams.
    pub fn total(&self) -> u64 {
        self.0.iter().map(|n| n.div_ceil(4)).sum()
    }
}
