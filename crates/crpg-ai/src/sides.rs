//! Who is on which side, and the predicate that says who is hostile (T056a,
//! T183c; ADR-0039 A3.6).
//!
//! Every entry carries a sim [`Side`] and [`Sides::hostile`] is
//! [`Hostility::opposed`] on the two entities' sides. [`Sides::new`] builds a
//! label table: each label is its own private faction and the table is empty,
//! so two entities are hostile exactly when their labels differ.
//! [`Sides::of_encounter`] reads the sides and the active encounter's table
//! from the sim. An unlisted entity is hostile to no one and no one is hostile
//! to it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crpg_core::{EntityId, Ulid};
use crpg_sim::{side_of, Hostility, Side, World};

/// A side in a fight; entities on different sides are hostile (Reading 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SideId(pub u32);

/// Who is on which side, and the predicate that says who is hostile (ADR-0039 A3.6).
///
/// Entries are kept sorted by ascending [`EntityId`] and hold each entity at
/// most once. Every entry carries a sim [`Side`]; [`Sides::hostile`] is
/// [`Hostility::opposed`] on the two entities' sides.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sides {
    entries: Vec<(EntityId, SideId)>,
    keys: Vec<Side>,
    hostility: Hostility,
}

/// Why [`Sides::new`] refused its input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidesError {
    /// The entity is listed more than once.
    Duplicate {
        /// The least entity listed twice.
        entity: EntityId,
    },
}

impl fmt::Display for SidesError {
    /// Renders `Duplicate at sides/{entity:?}`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Duplicate { entity } => write!(f, "Duplicate at sides/{entity:?}"),
        }
    }
}

impl std::error::Error for SidesError {
    /// Nothing is wrapped, so there is no source.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        None
    }
}

/// Sorts by `EntityId` and refuses the least entity listed twice, in sorted
/// order (T056a C-1, T183c C-2).
fn sort_and_check<T>(entries: &mut [(EntityId, T)]) -> Result<(), SidesError> {
    entries.sort_by_key(|(entity, _)| *entity);
    for pair in entries.windows(2) {
        if pair[0].0 == pair[1].0 {
            return Err(SidesError::Duplicate { entity: pair[0].0 });
        }
    }
    Ok(())
}

/// The private side a label table's label stands for: a synthetic faction
/// keyed by the label's numeric id.
fn label_side(label: SideId) -> Side {
    Side::Faction(Ulid::from_u128(u128::from(label.0)))
}

impl Sides {
    /// Unchanged (T056a): sorts by `EntityId`; the first entity listed twice
    /// (in sorted order) is [`SidesError::Duplicate`]. Each label is its own
    /// side and the table is empty, so two entities are hostile exactly when
    /// their labels differ.
    pub fn new(mut entries: Vec<(EntityId, SideId)>) -> Result<Self, SidesError> {
        sort_and_check(&mut entries)?;
        let keys = entries
            .iter()
            .map(|&(_, label)| label_side(label))
            .collect();
        Ok(Self {
            entries,
            keys,
            hostility: Hostility::default(),
        })
    }

    /// Sim sides and a table (ADR-0039 A3.6). Same sort and duplicate rule as
    /// [`Sides::new`]; labels are numbered from `SideId(0)` in ascending
    /// `Side` order.
    pub fn from_sides(
        mut entries: Vec<(EntityId, Side)>,
        hostility: Hostility,
    ) -> Result<Self, SidesError> {
        sort_and_check(&mut entries)?;
        let labels: BTreeMap<Side, SideId> = entries
            .iter()
            .map(|&(_, side)| side)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .enumerate()
            .map(|(index, side)| (side, SideId(index as u32)))
            .collect();
        let keys: Vec<Side> = entries.iter().map(|&(_, side)| side).collect();
        let entries = entries
            .iter()
            .map(|&(entity, side)| (entity, labels[&side]))
            .collect();
        Ok(Self {
            entries,
            keys,
            hostility,
        })
    }

    /// Every combatant of `world` with its [`side_of`], and the active
    /// encounter's table (empty when there is none). Cannot fail.
    pub fn of_encounter(world: &World) -> Self {
        let entries: Vec<(EntityId, Side)> = world
            .combatants()
            .iter()
            .map(|(entity, _)| {
                (
                    entity,
                    side_of(world, entity).expect("a combatant has a side"),
                )
            })
            .collect();
        let hostility = world
            .combat()
            .map(|state| state.definition.hostility.clone())
            .unwrap_or_default();
        Self::from_sides(entries, hostility).expect("combatants list each entity once")
    }

    /// The table [`Sides::hostile`] reads.
    pub fn hostility(&self) -> &Hostility {
        &self.hostility
    }

    /// The entries, ascending `EntityId`.
    pub fn entries(&self) -> &[(EntityId, SideId)] {
        &self.entries
    }

    /// The entity's side, if listed.
    pub fn side(&self, entity: EntityId) -> Option<SideId> {
        self.entries
            .binary_search_by_key(&entity, |(listed, _)| *listed)
            .ok()
            .map(|index| self.entries[index].1)
    }

    /// Both listed and opposed under the table (so never `hostile(e, e)`).
    pub fn hostile(&self, a: EntityId, b: EntityId) -> bool {
        match (self.key(a), self.key(b)) {
            (Some(left), Some(right)) => self.hostility.opposed(left, right),
            _ => false,
        }
    }

    /// The sim side keyed for `entity`, if listed.
    fn key(&self, entity: EntityId) -> Option<Side> {
        self.entries
            .binary_search_by_key(&entity, |(listed, _)| *listed)
            .ok()
            .map(|index| self.keys[index])
    }
}
