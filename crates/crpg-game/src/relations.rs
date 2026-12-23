//! Faction relations and the hostility predicate (T193c, Reading 12).

use std::collections::BTreeMap;

use crpg_core::Ulid;
use crpg_data::{Document, LoadedCampaign};
use crpg_sim::Side;

/// The engine's hostility threshold (ADR-0039 A3.6).
pub const HOSTILE_BELOW: i32 = 0;

/// The faction disposition table and its side predicate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relations {
    dispositions: BTreeMap<(Ulid, Ulid), i32>,
}

impl Relations {
    /// Collects every faction relation in document key order, authored
    /// order; the first relation from A to B wins (P-6).
    pub(crate) fn from_loaded(loaded: &LoadedCampaign) -> Self {
        let mut dispositions = BTreeMap::new();
        for document in loaded.documents.values() {
            if let Document::Faction(faction) = document {
                for relation in &faction.relations {
                    dispositions
                        .entry((faction.id, relation.faction))
                        .or_insert(relation.disposition);
                }
            }
        }
        Self { dispositions }
    }

    /// The first disposition from `from` to `to`, if any.
    pub fn disposition(&self, from: Ulid, to: Ulid) -> Option<i32> {
        self.dispositions.get(&(from, to)).copied()
    }

    /// `true` when `from` has no relation to `to` or its disposition is below
    /// [`HOSTILE_BELOW`].
    pub fn regards_hostile(&self, from: Ulid, to: Ulid) -> bool {
        match self.disposition(from, to) {
            None => true,
            Some(disposition) => disposition < HOSTILE_BELOW,
        }
    }

    /// Whether two sides are opposed: false for one side, either regards the
    /// other hostile for two factions, true otherwise.
    pub fn opposed(&self, a: Side, b: Side) -> bool {
        if a == b {
            return false;
        }
        match (a, b) {
            (Side::Faction(x), Side::Faction(y)) => {
                self.regards_hostile(x, y) || self.regards_hostile(y, x)
            }
            _ => true,
        }
    }
}
