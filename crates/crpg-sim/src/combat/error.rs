//! The two error enums of the module, with their `Display` and `Error` impls (S1).

use crpg_core::{EntityId, Ulid};

use super::definition::EncounterMode;

/// Every combat failure, with pinned multifault precedence.
///
/// Action-time variants check in declaration order. `Display` is
/// `<Code> at <location>` with a stable location per variant; new variants
/// hide fields, matching the existing style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CombatError {
    /// No encounter is active in the world.
    NoEncounter,
    /// An encounter is already active in the world.
    EncounterActive,
    /// The entity is live but not a combatant.
    NotParticipant {
        /// The live non-combatant entity.
        entity: EntityId,
    },
    /// The actor id addresses no live combatant.
    AbsentActor {
        /// The absent actor.
        actor: EntityId,
    },
    /// The target id addresses no live combatant.
    AbsentTarget {
        /// The absent target.
        target: EntityId,
    },
    /// The actor combatant is dead.
    DeadActor {
        /// The dead actor.
        actor: EntityId,
    },
    /// The target combatant is dead.
    DeadTarget {
        /// The dead target.
        target: EntityId,
    },
    /// The actor does not hold the active turn.
    OutOfTurn {
        /// The acting entity.
        actor: EntityId,
        /// The entity holding the turn, if any.
        active: Option<EntityId>,
    },
    /// The ability is not one listed ability (or the spec map lacks one
    /// listed ability at adapter time).
    UnknownAbility {
        /// The unknown ability identity.
        ability: Ulid,
    },
    /// The ability disallows self-targeting and target equals actor.
    SelfTarget,
    /// One pool cannot afford its ability cost.
    InsufficientAction {
        /// The pool that cannot afford its cost.
        pool: Ulid,
        /// The pool's cost.
        cost: u32,
        /// The pool's current balance.
        current: u32,
    },
    /// A participant's placement is absent from the spec.
    MissingPlacement {
        /// The unresolvable placement identity.
        placement: Ulid,
    },
    /// Participants span more than one area.
    MixedArea {
        /// The first participant's area.
        area_a: Ulid,
        /// The disagreeing participant's area.
        area_b: Ulid,
    },
    /// A placement's prefab is not a supplied creature.
    MissingCreature {
        /// The unresolvable prefab identity.
        prefab: Ulid,
    },
    /// A creature lacks a ruleset stat (or an ability names an
    /// undeclared attribute, or a defense names an undeclared stat).
    MissingStat {
        /// The absent stat name.
        stat: String,
    },
    /// A combat stat value is fractional, or the health value is not
    /// positive.
    InvalidStatValue {
        /// The offending stat name.
        stat: String,
    },
    /// An ability cost is empty or exceeds its pool maximum.
    InvalidCost {
        /// The offending cost.
        cost: u32,
        /// The pool maximum.
        max: u32,
    },
    /// An ability dice notation fails to parse.
    InvalidDice,
    /// An outcome table is missing or fails rules construction.
    InvalidOutcomeTable,
    /// A checked conversion overflowed (defensive; whole fixed values
    /// always fit, per the data contract).
    ValueOverflow,
    /// Participants exceed [`MAX_COMBATANTS`].
    TooManyParticipants,
    /// Ruleset stats exceed [`MAX_COMBAT_STATS`].
    TooManyStats,
    /// An ability names a pool outside its ruleset templates.
    MissingPool {
        /// The undeclared pool identity.
        pool: Ulid,
    },
    /// An ability effect resolves outside the supplied effect map.
    MissingEffect {
        /// The unresolvable effect identity.
        effect: Ulid,
    },
    /// An effect carries an empty mod-type, no modifiers, a nonpositive
    /// duration, or an operation its policy rejects.
    InvalidEffect {
        /// The offending effect identity.
        effect: Ulid,
    },
    /// One modifier identity appears in more than one effect entry.
    DuplicateModifier {
        /// The duplicated modifier identity.
        id: Ulid,
    },
    /// A natural selector names no drawn die.
    InvalidNaturalDie {
        /// The offending selector index.
        index: u32,
    },
    /// One modifier type names two different policies across effects.
    PolicyConflict {
        /// The conflicting modifier-type name.
        mod_type: String,
    },
    /// The encounter's participants resolve to an area other than the bound
    /// world's (T027a, ADR-0020).
    AreaMismatch {
        /// The bound world's area.
        expected: Ulid,
        /// The participants' resolved area.
        found: Ulid,
    },
    /// RT was requested for an encounter whose ruleset declares no
    /// `round_ticks` (ADR-0029 T2).
    ModeUnsupported,
    /// The action does not exist in the encounter's current mode:
    /// `EndTurn` in RT, `Stop` in TB (ADR-0029 T8).
    WrongMode {
        /// The encounter's current mode.
        mode: EncounterMode,
    },
    /// The union of one participant's tags and every granted tag exceeds
    /// the kernel tag bound.
    TooManyTags,
    /// A derived stat the action reads fails to evaluate (a zero divisor).
    StatEvaluation {
        /// The queried stat whose evaluation failed.
        stat: String,
    },
    /// A placement already has a record or a combatant (T139).
    PlacementInUse {
        /// The placement.
        placement: Ulid,
    },
    /// A record's ruleset, attribute names or pools disagree with the
    /// encounter definition (T139).
    RulesetMismatch {
        /// The entity.
        entity: EntityId,
    },
    /// Every authored participant is dead and no member enters (T139 D3).
    NoEntrants,
    /// The entity is live but holds no record (T139).
    NotCreature {
        /// The entity.
        entity: EntityId,
    },
    /// The entity already holds a combatant, or is listed twice (T139).
    AlreadyParticipant {
        /// The entity.
        entity: EntityId,
    },
    /// A join targets a terminal encounter (T139 D8).
    EncounterTerminal,
    /// A placement's position lies outside the coordinate limit (T036).
    InvalidPosition {
        /// The placement whose position is out of bounds.
        placement: Ulid,
    },
    /// A creature's movement speed is unresolvable or outside
    /// `1..=MAX_SPEED_PER_TICK_RAW` (T036).
    InvalidSpeed {
        /// The placement whose creature has the bad speed.
        placement: Ulid,
    },
    /// A creature's turn-based step length is unresolvable or not positive
    /// (T036).
    InvalidStep {
        /// The placement whose creature has the bad step.
        placement: Ulid,
    },
    /// The target is beyond the ability's range, or either side has no mover (ADR-0036 X2).
    OutOfRange,
    /// An encounter's engagement rule carries a non-positive distance (T157c S-C1).
    InvalidEngage,
}

impl std::fmt::Display for CombatError {
    /// Renders `<Code> at <location>` with a stable location per variant.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoEncounter => write!(f, "NoEncounter at combat"),
            Self::EncounterActive => write!(f, "EncounterActive at combat"),
            Self::NotParticipant { entity } => {
                write!(f, "NotParticipant at combatants/{entity:?}")
            }
            Self::AbsentActor { actor } => write!(f, "AbsentActor at combatants/{actor:?}"),
            Self::AbsentTarget { target } => {
                write!(f, "AbsentTarget at combatants/{target:?}")
            }
            Self::DeadActor { actor } => write!(f, "DeadActor at combatants/{actor:?}"),
            Self::DeadTarget { target } => write!(f, "DeadTarget at combatants/{target:?}"),
            Self::OutOfTurn { .. } => write!(f, "OutOfTurn at combat/active"),
            Self::UnknownAbility { .. } => write!(f, "UnknownAbility at combat/ability"),
            Self::SelfTarget => write!(f, "SelfTarget at combat/target"),
            Self::InsufficientAction { .. } => write!(f, "InsufficientAction at combat/pool"),
            Self::MissingPlacement { .. } => write!(f, "MissingPlacement at spec/placements"),
            Self::MixedArea { .. } => write!(f, "MixedArea at spec/areas"),
            Self::MissingCreature { .. } => write!(f, "MissingCreature at spec/creatures"),
            Self::MissingStat { .. } => write!(f, "MissingStat at spec/stats"),
            Self::InvalidStatValue { .. } => write!(f, "InvalidStatValue at spec/stats"),
            Self::InvalidCost { .. } => write!(f, "InvalidCost at spec/cost"),
            Self::InvalidDice => write!(f, "InvalidDice at spec/dice"),
            Self::InvalidOutcomeTable => write!(f, "InvalidOutcomeTable at spec/outcome-table"),
            Self::ValueOverflow => write!(f, "ValueOverflow at spec/conversion"),
            Self::TooManyParticipants => write!(f, "TooManyParticipants at spec/participants"),
            Self::TooManyStats => write!(f, "TooManyStats at spec/stats"),
            Self::MissingPool { .. } => write!(f, "MissingPool at spec/pools"),
            Self::MissingEffect { .. } => write!(f, "MissingEffect at spec/effects"),
            Self::InvalidEffect { .. } => write!(f, "InvalidEffect at spec/effects"),
            Self::DuplicateModifier { .. } => write!(f, "DuplicateModifier at spec/effects"),
            Self::InvalidNaturalDie { .. } => write!(f, "InvalidNaturalDie at spec/ability"),
            Self::PolicyConflict { .. } => write!(f, "PolicyConflict at spec/effects"),
            Self::AreaMismatch { .. } => write!(f, "AreaMismatch at spec/areas"),
            Self::ModeUnsupported => write!(f, "ModeUnsupported at combat/mode"),
            Self::WrongMode { .. } => write!(f, "WrongMode at combat/mode"),
            Self::TooManyTags => write!(f, "TooManyTags at spec/tags"),
            Self::StatEvaluation { .. } => write!(f, "StatEvaluation at combat/stats"),
            Self::PlacementInUse { .. } => write!(f, "PlacementInUse at creatures/placement"),
            Self::RulesetMismatch { .. } => write!(f, "RulesetMismatch at creatures/ruleset"),
            Self::NoEntrants => write!(f, "NoEntrants at spec/participants"),
            Self::NotCreature { .. } => write!(f, "NotCreature at creatures"),
            Self::AlreadyParticipant { .. } => write!(f, "AlreadyParticipant at combatants"),
            Self::EncounterTerminal => write!(f, "EncounterTerminal at combat/active"),
            Self::InvalidPosition { .. } => write!(f, "InvalidPosition at spec/placements"),
            Self::InvalidSpeed { .. } => write!(f, "InvalidSpeed at spec/movement"),
            Self::InvalidStep { .. } => write!(f, "InvalidStep at spec/movement"),
            Self::OutOfRange => write!(f, "OutOfRange at combat/target"),
            Self::InvalidEngage => write!(f, "InvalidEngage at combat/engage"),
        }
    }
}

impl std::error::Error for CombatError {}
/// Why a [`legal_actions`] query produced no option list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LegalActionsError {
    /// The actor cannot act at all: the `EndTurn { actor }` validation error
    /// (`Stop { actor }` in a real-time encounter).
    Actor(CombatError),
    /// The options would exceed [`MAX_LEGAL_ACTIONS`]; no partial list is
    /// returned.
    TooManyOptions {
        /// The exceeded output bound.
        limit: usize,
    },
}

impl std::fmt::Display for LegalActionsError {
    /// Renders the wrapped combat error unchanged, or `TooManyOptions at
    /// combat/options`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Actor(error) => std::fmt::Display::fmt(error, f),
            Self::TooManyOptions { .. } => write!(f, "TooManyOptions at combat/options"),
        }
    }
}

impl std::error::Error for LegalActionsError {
    /// Exposes the wrapped combat error for `Actor`; nothing otherwise.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Actor(error) => Some(error),
            Self::TooManyOptions { .. } => None,
        }
    }
}
