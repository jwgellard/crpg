//! The retained journal, its cached byte total, and its `Debug`/`Serialize` impls (S2: moved out of `history.rs`, text unchanged).

use std::fmt;

use serde::{Serialize, Serializer};

use super::envelope_len;
use super::event::HistoryEnvelope;
use super::Journal;

impl Journal {
    /// An empty journal with a zero byte total.
    pub(super) fn new() -> Self {
        Self {
            envelopes: Vec::new(),
            bytes: 0,
        }
    }

    /// A loaded journal carrying the canonical byte total the loader computed.
    pub(super) fn from_loaded(envelopes: Vec<HistoryEnvelope>, bytes: usize) -> Self {
        Self { envelopes, bytes }
    }

    /// The retained envelopes, oldest first.
    pub(super) fn as_slice(&self) -> &[HistoryEnvelope] {
        &self.envelopes
    }

    /// The number of retained envelopes.
    pub(super) fn len(&self) -> usize {
        self.envelopes.len()
    }

    /// The cached canonical byte total.
    pub(super) fn bytes(&self) -> usize {
        self.bytes
    }

    /// Appends `envelopes`, adopting `total` as the new FULL byte total.
    ///
    /// `total` is the post-append total, not a delta: the caller has already
    /// added the new envelopes' canonical lengths to [`bytes`](Self::bytes).
    pub(super) fn append(&mut self, envelopes: Vec<HistoryEnvelope>, total: usize) {
        debug_assert!(
            total >= self.bytes,
            "a full byte total only grows on append"
        );
        self.envelopes.extend(envelopes);
        self.bytes = total;
    }

    /// Drops the first `count` envelopes, subtracting their canonical bytes.
    ///
    /// Emptying the journal resets the total to zero without encoding
    /// anything: every retained envelope is already in the cache.
    pub(super) fn drain_prefix(&mut self, count: usize) {
        debug_assert!(
            count <= self.envelopes.len(),
            "a drained prefix stays inside the journal"
        );
        if count == self.envelopes.len() {
            self.envelopes.clear();
            self.bytes = 0;
            return;
        }
        let mut removed: usize = 0;
        for envelope in &self.envelopes[..count] {
            removed = removed.saturating_add(envelope_len(envelope));
        }
        self.bytes = self.bytes.saturating_sub(removed);
        self.envelopes.drain(..count);
    }
}

impl fmt::Debug for Journal {
    /// Delegates to the envelope sequence, so `Debug` output is unchanged.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.envelopes, f)
    }
}

impl Serialize for Journal {
    /// Writes exactly the retained envelope sequence; the byte cache is not
    /// persisted.
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        self.envelopes.serialize(serializer)
    }
}
