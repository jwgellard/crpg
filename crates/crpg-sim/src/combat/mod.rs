//! Authoritative headless combat (T016b, ADR-0013; generalized T017d, ADR-0016).
//!
//! The data-to-runtime adapter ([`start_encounter`]) instantiates validated
//! authored encounters into world-owned state, and the combat controller
//! ([`perform_action`]) applies one authoritative action at a time through
//! the rules kernel. All behavior-affecting encounter state lives in
//! [`World`](crate::World) — combatants, encounter state, and the issuing
//! interner — and hashes in full; nothing authoritative sits in caller
//! closures or un-hashed side structures.
//!
//! The controller owns round structure while [`Timeline`](crate::Timeline)
//! stays a container and [`end_turn`](crate::end_turn) stays pop-only:
//! ties break on ascending [`EntityId`](crpg_core::EntityId), an accepted
//! attack pops the actor and advances to the next head unless its definition
//! keeps the turn, the round rolls over when the timeline empties with two
//! or more living sides (T157a), and the encounter goes terminal (`active` of
//! `None`) otherwise. Rejected actions leave the entire world unchanged,
//! including resources, RNG streams, the event queue, and the event sequence.
//!
//! Names, thresholds, dice expressions, damage values, and outcome mappings
//! are authored data consumed read-only here. Production code in this module
//! holds no ruleset identifier, attribute name, die count, threshold, or
//! damage value; abilities are addressed by identity and pools by template.
//!
//! The code lives in child files (S1): see the file map in `docs/architecture/crpg-sim.md`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crpg_core::{DeterministicRng, EntityId, Fx16_16, GenerationalArena, Interners, Tick, Ulid};
use crpg_data::{
    Ability as AuthoredAbility, Creature as AuthoredCreature, CreaturePersistenceWire,
    Effect as AuthoredEffect, EffectsOnExitWire, Encounter as AuthoredEncounter, ExprWire,
    LateJoinWire, OutcomeTable as AuthoredOutcomeTable, Placement as AuthoredPlacement,
    RefreshWire as AuthoredRefresh, Ruleset as AuthoredRuleset, StatKindWire, StatValueWire,
};
use crpg_rules::{
    resolve, Against, DiceExpr, DiceRoll, Expr, ModOp, ModTypeId, Modifier, ModifierPipeline,
    ModifierTarget, NaturalEffect, NaturalRule, Outcome, OutcomeBand, OutcomeTable, OutcomeTableId,
    QueryContext, RefreshEvent, RefreshTrigger, ResolutionContext, ResolutionRequest, ResourcePool,
    ResourcePoolId, RestId as RulesRestId, RollRequest, RollSpec, RollTag, SourceRef,
    StackingPolicy, StatBlock, StatDefinition, StatKind, StatValue, TagSet, MAX_TAGS,
};

use crate::creature::{CreatureState, Entrant, SuspendedEffect};
use crate::event::SimEvent;
use crate::movement::{
    build_mover, seg_len, stop, within_range, write_mirror, Measure, MovementFact, TurnMovement,
};
use crate::tick::end_turn;
use crate::timeline::InitiativeKey;
use crate::world::{EntityMeta, World};

mod convert;
mod definition;
mod entry;
mod error;
mod plan;
mod resolve;
mod rounds;
mod start;
#[cfg(test)]
mod tests;
mod view;

pub(crate) use self::convert::*;
pub use self::definition::*;
pub use self::entry::*;
pub use self::error::*;
pub use self::plan::*;
pub use self::resolve::*;
pub use self::rounds::*;
pub use self::start::*;
pub(crate) use self::view::*;

/// One combatant's authoritative mutable state, keyed by entity in a
/// [`ComponentStore`](crate::ComponentStore). Insertion order is authored
/// participant order, skipped participants omitted, then members, giving the
/// deterministic placement-to-entity mapping.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Combatant {
    placement: Ulid,
    initiative: i32,
    attributes: Vec<(String, i32)>,
    health: u32,
    max_health: u32,
    dead: bool,
    action_pool: ResourcePool,
    /// Non-primary pool balances in template order; skipped when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    extra_pools: Vec<ResourcePool>,
    /// Attached effects in ascending effect identity order; skipped when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    attached: Vec<AttachedEffect>,
    /// The RT standing order; always `None` in TB (ADR-0029 T8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    order: Option<StandingOrder>,
    /// Creature tags, ascending and distinct, carried by every combatant
    /// (T139 D5); grants are never among them. Skipped when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tags: Vec<String>,
    /// Base non-derived `Fixed` stats in authored order (T139 D6); skipped
    /// when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    fixed: Vec<(String, Fx16_16)>,
    /// Whether this combatant entered from a record (T139 D2); skipped when
    /// false.
    #[serde(default, skip_serializing_if = "is_false")]
    entered: bool,
    /// The creature's faction, copied from its document or record; skipped
    /// when absent (T157a S-A1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    faction: Option<Ulid>,
}
impl Combatant {
    /// The placed-creature identity this combatant was instantiated from.
    pub fn placement(&self) -> Ulid {
        self.placement
    }

    /// The initiative key: authored, or rolled at start (T137).
    pub fn initiative(&self) -> i32 {
        self.initiative
    }

    /// Non-health stat values in authored stat order.
    pub fn attributes(&self) -> &[(String, i32)] {
        &self.attributes
    }

    /// Current health, floored at zero by saturating damage.
    pub fn health(&self) -> u32 {
        self.health
    }

    /// Health maximum at entry; never exceeded after.
    pub fn max_health(&self) -> u32 {
        self.max_health
    }

    /// Whether this combatant died (health reached zero).
    pub fn dead(&self) -> bool {
        self.dead
    }

    /// The single action pool, refreshed once per logical turn start.
    pub fn action_pool(&self) -> &ResourcePool {
        &self.action_pool
    }

    /// Non-primary pool balances in template order.
    pub fn extra_pools(&self) -> &[ResourcePool] {
        &self.extra_pools
    }

    /// Attached effects in ascending effect identity order.
    pub fn attached(&self) -> &[AttachedEffect] {
        &self.attached
    }

    /// The RT standing order, if any.
    pub fn order(&self) -> Option<StandingOrder> {
        self.order
    }

    /// Creature tags, ascending and distinct.
    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    /// Base `Fixed` stats in authored stat order.
    pub fn fixed(&self) -> &[(String, Fx16_16)] {
        &self.fixed
    }

    /// Whether this combatant entered from a record.
    pub fn entered(&self) -> bool {
        self.entered
    }

    /// The creature's faction, if any.
    pub fn faction(&self) -> Option<Ulid> {
        self.faction
    }
}
/// The numeric folds a view carries besides `Stat` modifiers (T137 B8).
#[derive(Debug, Clone, Copy)]
struct Folds {
    roll: bool,
    dc: bool,
}
