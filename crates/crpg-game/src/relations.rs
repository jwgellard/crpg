//! Faction relations and the hostility predicate (T193c, Reading 12).

use crpg_core::Ulid;
use crpg_data::{Document, LoadedCampaign};
use crpg_sim::{Hostility, Side};

/// The engine's hostility threshold (ADR-0039 A3.6).
pub use crpg_sim::HOSTILE_BELOW;

/// The faction disposition table and its side predicate: the sim's
/// [`Hostility`], so the rule has one implementation (ADR-0039 A3.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relations {
    hostility: Hostility,
}

impl Relations {
    /// Collects every faction relation in document key order, authored
    /// order; the first relation from A to B wins (P-6).
    pub(crate) fn from_loaded(loaded: &LoadedCampaign) -> Self {
        let mut entries = Vec::new();
        for document in loaded.documents.values() {
            if let Document::Faction(faction) = document {
                for relation in &faction.relations {
                    entries.push((faction.id, relation.faction, relation.disposition));
                }
            }
        }
        Self {
            hostility: Hostility::new(entries),
        }
    }

    /// The first disposition from `from` to `to`, if any.
    pub fn disposition(&self, from: Ulid, to: Ulid) -> Option<i32> {
        self.hostility.disposition(from, to)
    }

    /// `true` when `from` has no relation to `to` or its disposition is below
    /// [`HOSTILE_BELOW`].
    pub fn regards_hostile(&self, from: Ulid, to: Ulid) -> bool {
        self.hostility.regards_hostile(from, to)
    }

    /// Whether two sides are opposed: false for one side, either regards the
    /// other hostile for two factions, true otherwise.
    pub fn opposed(&self, a: Side, b: Side) -> bool {
        self.hostility.opposed(a, b)
    }

    /// The table an encounter spec carries.
    pub fn hostility(&self) -> &Hostility {
        &self.hostility
    }
}
