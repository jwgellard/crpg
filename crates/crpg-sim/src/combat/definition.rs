//! Authored and runtime definitions: constants, time policy, formulas, abilities, effects, the combat definition with its wire forms, state and outcome types (S1).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_data::{
    Ability as AuthoredAbility, Creature as AuthoredCreature, Effect as AuthoredEffect,
    Encounter as AuthoredEncounter, OutcomeTable as AuthoredOutcomeTable,
    Placement as AuthoredPlacement, Ruleset as AuthoredRuleset,
};
use crpg_rules::{
    DiceExpr, DiceRoll, Outcome, OutcomeTable, RefreshTrigger, ResourcePoolId, StackingPolicy,
};

use crate::movement::{seg_len, TurnMovement};
use crate::world::World;

/// Maximum participants in one encounter.
pub const MAX_COMBATANTS: usize = 1024;
/// Maximum stat declarations in one encounter ruleset.
pub const MAX_COMBAT_STATS: usize = 1024;
/// Maximum options one [`legal_actions`] query returns, `EndTurn` included.
pub const MAX_LEGAL_ACTIONS: usize = 4096;
/// The named RNG stream used for all combat resolution draws.
pub const COMBAT_ROLL_STREAM: &str = "combat.roll";
/// The tag symbol interned for the resolution roll tag.
pub const COMBAT_ROLL_TAG: &str = "roll";
/// The opaque source kind recorded on rebuilt effect modifiers.
pub(super) const EFFECT_SOURCE_KIND: &str = "effect";
/// The reserved modifier type of bonus-stat roll contributions (T137). An
/// encounter whose abilities carry bonus stats rejects an effect using it.
pub const COMBAT_BONUS_MOD_TYPE: &str = "combat.bonus_stat";
/// The opaque source kind recorded on bonus-stat modifiers.
pub(super) const BONUS_SOURCE_KIND: &str = "bonus_stat";
/// The panic text of a broken data-owned derived-stat precondition (T137 B4).
pub(super) const DERIVED_PRECONDITION: &str =
    "derived int stats are validated by data read-time checks";

/// Encounter time policy (ADR-0029 T1): per encounter, hashed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncounterMode {
    /// One head acts at a time (ADR-0013 Decision 5, ADR-0016).
    #[default]
    TurnBased,
    /// Due standing orders execute inside the tick (ADR-0029 T5–T8).
    RealTime,
}

/// The largest encounter-clock value: `i32::MAX`, the largest
/// [`InitiativeKey`] (ADR-0029 T5). The clock freezes here.
pub const RT_CLOCK_MAX: u64 = 2_147_483_647;

/// The clock of one RT-capable encounter (ADR-0029 T2, T3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncounterClock {
    /// Ticks per round, nonzero, copied from the ruleset's `round_ticks`.
    pub round_ticks: u32,
    /// Encounter ticks elapsed, `0..=RT_CLOCK_MAX`.
    pub elapsed: u64,
}

/// One real-time standing order (ADR-0029 T8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandingOrder {
    /// The ordered ability; one listed ability.
    pub ability: Ulid,
    /// The ordered target combatant.
    pub target: EntityId,
    /// Whether the order survives an execution (the ability's flag).
    pub repeat: bool,
}

fn is_turn_based(mode: &EncounterMode) -> bool {
    *mode == EncounterMode::TurnBased
}

pub(super) fn is_false(value: &bool) -> bool {
    !*value
}

/// One derived `Int` stat formula, symbolic: stat names, never handles (T137).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum IntFormula {
    /// A constant whole number.
    Literal(i32),
    /// The fully modified value of another `Int` stat of the same combatant.
    Stat(String),
    /// Saturating addition.
    Add {
        /// Left operand, evaluated first.
        left: Box<IntFormula>,
        /// Right operand.
        right: Box<IntFormula>,
    },
    /// Saturating subtraction.
    Subtract {
        /// Left operand, evaluated first.
        left: Box<IntFormula>,
        /// Right operand.
        right: Box<IntFormula>,
    },
    /// Saturating multiplication.
    Multiply {
        /// Left operand, evaluated first.
        left: Box<IntFormula>,
        /// Right operand.
        right: Box<IntFormula>,
    },
    /// Flooring division; a zero divisor fails the query.
    Divide {
        /// Left operand, evaluated first.
        left: Box<IntFormula>,
        /// Right operand.
        right: Box<IntFormula>,
    },
    /// The smaller operand.
    Min {
        /// Left operand, evaluated first.
        left: Box<IntFormula>,
        /// Right operand.
        right: Box<IntFormula>,
    },
    /// The larger operand.
    Max {
        /// Left operand, evaluated first.
        left: Box<IntFormula>,
        /// Right operand.
        right: Box<IntFormula>,
    },
}

/// One derived `Int` stat, in authored stat order (T137).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DerivedStat {
    /// The declared stat name.
    pub name: String,
    /// The formula evaluated before the stat's modifiers.
    pub formula: IntFormula,
}

/// Rolled initiative: dice plus stat values plus each participant's key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InitiativeRule {
    /// Parsed initiative dice.
    pub dice: DiceExpr,
    /// Non-health `Int` stat names added to the roll, in authored order.
    pub bonus_stats: Vec<String>,
}

/// One attached lifetime-bearing effect on a combatant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachedEffect {
    /// The effect identity attached.
    pub effect: Ulid,
    /// The round at which the attachment lapses (exclusive bound).
    pub expires_round: u32,
}
/// Which side a combatant or creature record fights on (ADR-0029 Amendment 1 S1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    /// Every combatant of this faction.
    Faction(Ulid),
    /// A combatant with no faction: a side of its own.
    Alone(EntityId),
}
fn side_for(faction: Option<Ulid>, entity: EntityId) -> Side {
    faction.map_or(Side::Alone(entity), Side::Faction)
}

/// The side of a combatant, else of a creature record, else `None` (S-A3).
pub fn side_of(world: &World, entity: EntityId) -> Option<Side> {
    if let Some(combatant) = world.combatants().get(entity) {
        return Some(side_for(combatant.faction, entity));
    }
    world
        .creatures()
        .get(entity)
        .map(|record| side_for(record.faction, entity))
}

/// The engine's hostility threshold (ADR-0039 A3.6): a disposition below it is hostile.
pub const HOSTILE_BELOW: i32 = 0;

/// One encounter's pairwise hostility predicate (ADR-0039 A3.6, F0r).
///
/// Authored faction dispositions, `(from, to) -> disposition`. A faction
/// regards another as hostile when it has no disposition to it or the
/// disposition is below [`HOSTILE_BELOW`]. Two different sides are opposed
/// when either regards the other as hostile; an `Alone` side is opposed to
/// every other side; one side is never opposed to itself. The empty table
/// (the default) opposes every two different sides. Serialized as a list of
/// `{from, to, disposition}` objects, strictly ascending by `(from, to)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hostility {
    dispositions: BTreeMap<(Ulid, Ulid), i32>,
}

impl Hostility {
    /// The table of `(from, to, disposition)` entries; the first entry for a
    /// `(from, to)` pair in iteration order counts, later ones are ignored.
    pub fn new(entries: impl IntoIterator<Item = (Ulid, Ulid, i32)>) -> Self {
        let mut dispositions = BTreeMap::new();
        for (from, to, disposition) in entries {
            dispositions.entry((from, to)).or_insert(disposition);
        }
        Self { dispositions }
    }

    /// Whether the table holds no disposition.
    pub fn is_empty(&self) -> bool {
        self.dispositions.is_empty()
    }

    /// The disposition from `from` to `to`, if any.
    pub fn disposition(&self, from: Ulid, to: Ulid) -> Option<i32> {
        self.dispositions.get(&(from, to)).copied()
    }

    /// `true` when `from` has no disposition to `to` or it is below [`HOSTILE_BELOW`].
    pub fn regards_hostile(&self, from: Ulid, to: Ulid) -> bool {
        match self.disposition(from, to) {
            None => true,
            Some(disposition) => disposition < HOSTILE_BELOW,
        }
    }

    /// `false` for one side; for two factions, either regards the other as
    /// hostile; `true` for every other pair of different sides.
    pub fn opposed(&self, a: Side, b: Side) -> bool {
        a != b
            && match (a, b) {
                (Side::Faction(x), Side::Faction(y)) => {
                    self.regards_hostile(x, y) || self.regards_hostile(y, x)
                }
                _ => true,
            }
    }
}

/// One wire entry of a [`Hostility`].
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DispositionWire {
    from: Ulid,
    to: Ulid,
    disposition: i32,
}

/// The decode refusal of an unordered [`Hostility`] list.
const HOSTILITY_ORDER: &str = "hostility entries must be strictly ascending by (from, to)";

impl Serialize for Hostility {
    /// Writes the entries as a list of `{from, to, disposition}` objects in
    /// map order, ascending by `(from, to)`; the empty table is `[]`.
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.collect_seq(self.dispositions.iter().map(|(&(from, to), &disposition)| {
            DispositionWire {
                from,
                to,
                disposition,
            }
        }))
    }
}

impl<'de> Deserialize<'de> for Hostility {
    /// Reads the list `Serialize` writes and refuses, never normalizes, a
    /// duplicate, reversed or unsorted one.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = Vec::<DispositionWire>::deserialize(deserializer)?;
        if !wire
            .windows(2)
            .all(|pair| (pair[0].from, pair[0].to) < (pair[1].from, pair[1].to))
        {
            return Err(serde::de::Error::custom(HOSTILITY_ORDER));
        }
        Ok(Self {
            dispositions: wire
                .into_iter()
                .map(|entry| ((entry.from, entry.to), entry.disposition))
                .collect(),
        })
    }
}

/// Whether two sides are opposed under the active encounter's table; with no
/// encounter, whether they differ (ADR-0039 A3.6).
fn sides_opposed(world: &World, a: Side, b: Side) -> bool {
    match world.combat() {
        Some(state) => state.definition.hostility.opposed(a, b),
        None => a != b,
    }
}

/// Two different entities, both with a side, whose sides are opposed under the
/// encounter's predicate (S-A3, ADR-0039 A3.6).
pub fn opposed(world: &World, a: EntityId, b: EntityId) -> bool {
    if a == b {
        return false;
    }
    match (side_of(world, a), side_of(world, b)) {
        (Some(side_a), Some(side_b)) => sides_opposed(world, side_a, side_b),
        _ => false,
    }
}

/// An encounter exists and two of its living combatants stand on opposed sides
/// (S-A4, ADR-0039 A3.6).
pub fn fight_is_live(world: &World) -> bool {
    world.combat().is_some() && opposition_stands(world)
}

/// Whether two living combatants stand on opposed sides under the
/// encounter's predicate (S-A4, ADR-0039 A3.6). With an empty table this is
/// "two or more living sides".
pub(crate) fn opposition_stands(world: &World) -> bool {
    let sides: Vec<Side> = world
        .combatants()
        .iter()
        .filter(|(_, state)| !state.dead)
        .map(|(id, state)| side_for(state.faction, id))
        .collect::<BTreeSet<Side>>()
        .into_iter()
        .collect();
    sides.iter().enumerate().any(|(index, a)| {
        sides[index + 1..]
            .iter()
            .any(|b| sides_opposed(world, *a, *b))
    })
}

/// How an ability selects its defense value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type", content = "value")]
pub enum AbilityDefense {
    /// Uses the actor's checked attribute value.
    ActorAttribute,
    /// Uses the target's named non-health stat value.
    TargetStat {
        /// Declared non-health stat name read from the target.
        stat: String,
    },
    /// Uses a constant defence value; the target's DC modifiers apply.
    Constant(i32),
    /// Uses the actor's named `Int` stat; the actor's DC modifiers apply.
    ActorStat {
        /// Non-health `Int` stat name read from the actor.
        stat: String,
    },
    /// Uses the target's opposing roll total.
    Opposed {
        /// Parsed opposing dice.
        dice: DiceExpr,
        /// Non-health `Int` stat names added to the opposing roll.
        bonus_stats: Vec<String>,
    },
}

/// Who an effect's modifiers apply to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type", content = "value")]
pub enum EffectAim {
    /// Modifiers apply to the actor that received the effect.
    Slf,
    /// Modifiers apply to the effect target.
    Target,
}

/// Which numeric fold an effect modifier contributes to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type", content = "value")]
pub enum EffectTarget {
    /// Contributes to the Roll fold.
    Roll,
    /// Contributes to the Dc fold.
    Dc,
    /// Contributes to the named `Int` stat of the holder.
    Stat {
        /// Non-health `Int` stat name.
        stat: String,
    },
}

/// How an effect modifier combines with its base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type", content = "value")]
pub enum EffectOp {
    /// Adds its value to the running total.
    Add,
    /// Replaces the running total with its value.
    Set,
}

/// One modifier entry inside a persisted effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectModifier {
    /// Stable modifier identity doubling as kernel ordering tiebreak input.
    pub id: Ulid,
    /// Which numeric fold this modifier contributes to.
    pub target: EffectTarget,
    /// How this modifier combines with its base.
    pub op: EffectOp,
    /// Signed contribution value.
    pub value: i32,
    /// Ordering priority; higher runs later.
    pub priority: i16,
    /// Optional name used by per-name stacking policies.
    pub name: Option<String>,
}

/// One persisted effect: lifetime-bearing modifiers with one shared policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectDefinition {
    /// Stable effect identity.
    pub effect: Ulid,
    /// Who the modifiers apply to.
    pub aim: EffectAim,
    /// Shared modifier-type name governing all modifiers in this effect.
    pub mod_type: String,
    /// Stacking policy applied to every modifier in this effect.
    pub policy: StackingPolicy,
    /// Modifiers in authored order; every entry shares `mod_type`.
    pub modifiers: Vec<EffectModifier>,
    /// Lifetime in rounds, always at least one.
    pub duration_rounds: u32,
    /// Tag names held by the holder while attached, authored order; empty
    /// means none.
    pub grants: Vec<String>,
}

/// One persisted pool template owned by the definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoolTemplate {
    /// Shared template identity for per-combatant runtime pools.
    pub id: Ulid,
    /// Maximum balance; combatants initialize current to this value.
    pub max: u32,
    /// Authored refresh trigger.
    pub refresh: RefreshTrigger,
}

/// One persisted per-ability definition addressed by identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityDefinition {
    /// Stable ability identity.
    pub ability: Ulid,
    /// Parsed dice expression.
    pub dice: DiceExpr,
    /// Ability-checked attribute name.
    pub attribute: String,
    /// How the defense value is selected.
    pub defense: AbilityDefense,
    /// Built outcome table.
    pub outcome_table: OutcomeTable,
    /// Flat damage per outcome in authored order.
    pub damage: Vec<(Outcome, u32)>,
    /// Per-pool costs in template order with the primary pool first.
    pub costs: Vec<(ResourcePoolId, u32)>,
    /// Whether an accepted use ends the actor's turn.
    pub ends_turn: bool,
    /// Optional effect applied on success.
    pub effect: Option<Ulid>,
    /// Optional zero-based raw-die index for natural-face rules.
    pub natural_die: Option<u32>,
    /// Whether the ability requires a target.
    pub requires_target: bool,
    /// Whether the ability allows self-targeting.
    pub allow_self_target: bool,
    /// RT recovery ticks after a use; `None` means `round_ticks`. Always
    /// `None` in a TB-only encounter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery_ticks: Option<u32>,
    /// Whether an RT order for this ability repeats. Always `false` in a
    /// TB-only encounter.
    #[serde(default, skip_serializing_if = "is_false")]
    pub repeats_in_real_time: bool,
    /// Non-health `Int` stat names added to this ability's roll. Skipped
    /// when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bonus_stats: Vec<String>,
    /// Damage dice per outcome, added to the outcome's flat `damage`.
    /// Skipped when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub damage_dice: Vec<(Outcome, DiceExpr)>,
    /// Largest measured distance to the target, raw; `None` is unlimited (ADR-0036 X1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<Fx16_16>,
}

/// The immutable, symbolically-serialized combat definition.
///
/// Every field is a symbolic string, ULID, integer, or rules value with its
/// own string-form serialization — never an interned handle — so saves
/// survive differently ordered interners (E014). Legacy single-ability/pool
/// fields are always persisted from the first-listed entry for hash
/// compatibility; the new vectors persist together only for non-legacy
/// shapes and drive execution when present.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombatDefinition {
    /// Encounter identity this definition was built from.
    pub encounter: Ulid,
    /// Ruleset identity governing the encounter.
    pub ruleset: Ulid,
    /// The encounter ability (the first-listed ability, legacy copy).
    pub ability: Ulid,
    /// Parsed dice expression of the encounter ability (legacy copy).
    pub dice: DiceExpr,
    /// Ability-checked attribute name (legacy copy).
    pub attribute: String,
    /// Name of the health stat.
    pub health_stat: String,
    /// Non-health, non-derived `Int` stat names in authored stat order.
    pub attribute_names: Vec<String>,
    /// Flat damage per outcome in authored order (legacy copy).
    pub damage: Vec<(Outcome, u32)>,
    /// Primary-pool cost of one use (legacy copy).
    pub cost: u32,
    /// Whether the ability requires a target (legacy copy).
    pub requires_target: bool,
    /// Whether the ability allows self-targeting (legacy copy).
    pub allow_self_target: bool,
    /// Built outcome table of the encounter ability (legacy copy).
    pub outcome_table: OutcomeTable,
    /// Shared primary-pool template identity (legacy copy).
    pub pool_id: Ulid,
    /// Primary-pool maximum (legacy copy).
    pub pool_max: u32,
    /// Primary-pool refresh trigger (legacy copy).
    pub pool_refresh: RefreshTrigger,
    /// Per-ability definitions in ascending ability identity order.
    pub abilities: Vec<AbilityDefinition>,
    /// Pool templates in authored template order.
    pub pools: Vec<PoolTemplate>,
    /// Effect definitions in ascending effect identity order.
    pub effects: Vec<EffectDefinition>,
    /// Derived non-health `Int` stats in authored stat order.
    pub derived: Vec<DerivedStat>,
    /// Rolled initiative; `None` means each participant's authored key.
    pub initiative: Option<InitiativeRule>,
    /// The turn-based movement rules (T036c); `None` means nothing moves.
    pub movement: Option<TurnMovement>,
    /// The encounter's resolved engagement rules, authored order (T157c S-C1).
    /// Serialized only when non-empty.
    pub engage: Vec<EngageRule>,
    /// The encounter's hostility predicate (ADR-0039 A3.6). Serialized only
    /// when non-empty.
    pub hostility: Hostility,
}

/// One resolved engagement rule (T157c S-C1). Serialized as
/// `{"type": "proximity", "value": {"distance": <raw>}}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum EngageRule {
    /// Two living opposed combatants with movers within `distance`.
    Proximity {
        /// Horizontal raw metres, positive.
        distance: Fx16_16,
    },
}

impl EngageRule {
    /// Whether the rule's distance is a positive raw value.
    pub(super) fn is_valid(&self) -> bool {
        match self {
            Self::Proximity { distance } => distance.to_raw() > 0,
        }
    }
}

/// The engagement test the host runs after each tick (T157c S-C2).
///
/// `true` exactly when the encounter is real-time with no pending mode
/// request, the fight is live and some rule of the definition holds. Read-only.
pub fn engagement_due(world: &World) -> bool {
    let Some(state) = world.combat() else {
        return false;
    };
    if state.mode != EncounterMode::RealTime
        || state.pending_mode.is_some()
        || !fight_is_live(world)
    {
        return false;
    }
    state.definition.engage.iter().any(|rule| match rule {
        EngageRule::Proximity { distance } => {
            let Ok(limit) = u64::try_from(distance.to_raw()) else {
                return false;
            };
            let living: Vec<(EntityId, [Fx16_16; 3])> = world
                .combatants()
                .iter()
                .filter(|(_, combatant)| !combatant.dead)
                .filter_map(|(id, _)| world.movers().get(id).map(|mover| (id, mover.position())))
                .collect();
            living.iter().enumerate().any(|(index, (a, at_a))| {
                living[index + 1..]
                    .iter()
                    .any(|(b, at_b)| opposed(world, *a, *b) && seg_len(*at_a, *at_b) <= limit)
            })
        }
    })
}

/// Reports whether one ability entry carries only legacy-compatible behavior.
pub(super) fn ability_is_legacy(entry: &AbilityDefinition, primary: Ulid) -> bool {
    matches!(entry.defense, AbilityDefense::ActorAttribute)
        && entry.ends_turn
        && entry.effect.is_none()
        && entry.natural_die.is_none()
        && entry.costs.len() == 1
        && entry.costs[0].0 .0 == primary
        && entry.recovery_ticks.is_none()
        && !entry.repeats_in_real_time
        && entry.bonus_stats.is_empty()
        && entry.damage_dice.is_empty()
        && entry.range.is_none()
}

/// Reports whether the new vectors describe a legacy-equivalent shape.
fn vectors_are_legacy(definition: &CombatDefinition) -> bool {
    if definition.abilities.len() != 1
        || definition.pools.len() != 1
        || !definition.effects.is_empty()
    {
        return false;
    }
    ability_is_legacy(&definition.abilities[0], definition.pools[0].id)
}

/// `vectors_are_legacy` plus the definition-level fields (T137, T036c).
pub(super) fn definition_is_legacy(definition: &CombatDefinition) -> bool {
    vectors_are_legacy(definition)
        && definition.derived.is_empty()
        && definition.initiative.is_none()
        && definition.movement.is_none()
        && definition.engage.is_empty()
        && definition.hostility.is_empty()
}

fn policy_to_text(policy: StackingPolicy) -> &'static str {
    match policy {
        StackingPolicy::StackAll => "stack_all",
        StackingPolicy::HighestBonusWorstPenalty => "highest_bonus_worst_penalty",
        StackingPolicy::HighestPriorityPerName => "highest_priority_per_name",
    }
}

fn policy_from_text(text: &str) -> Option<StackingPolicy> {
    match text {
        "stack_all" => Some(StackingPolicy::StackAll),
        "highest_bonus_worst_penalty" => Some(StackingPolicy::HighestBonusWorstPenalty),
        "highest_priority_per_name" => Some(StackingPolicy::HighestPriorityPerName),
        _ => None,
    }
}

impl Serialize for EffectDefinition {
    /// Serializes the `{effect, aim, mod_type, policy, modifiers,
    /// duration_rounds[, grants]}` wire object with the policy as stable
    /// text; `grants` is written only when nonempty.
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let len = 6 + usize::from(!self.grants.is_empty());
        let mut shape = serializer.serialize_struct("EffectDefinition", len)?;
        shape.serialize_field("effect", &self.effect)?;
        shape.serialize_field("aim", &self.aim)?;
        shape.serialize_field("mod_type", &self.mod_type)?;
        shape.serialize_field("policy", policy_to_text(self.policy))?;
        shape.serialize_field("modifiers", &self.modifiers)?;
        shape.serialize_field("duration_rounds", &self.duration_rounds)?;
        if !self.grants.is_empty() {
            shape.serialize_field("grants", &self.grants)?;
        }
        shape.end()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EffectDefinitionRepr {
    effect: Ulid,
    aim: EffectAim,
    mod_type: String,
    policy: String,
    modifiers: Vec<EffectModifier>,
    duration_rounds: u32,
    #[serde(default)]
    grants: Vec<String>,
}

impl<'de> Deserialize<'de> for EffectDefinition {
    /// Decodes through the stable policy text, rejecting unknown policies.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let repr = EffectDefinitionRepr::deserialize(deserializer)?;
        let policy = policy_from_text(repr.policy.as_str()).ok_or_else(|| {
            serde::de::Error::custom("effect definition carries an unknown policy")
        })?;
        Ok(Self {
            effect: repr.effect,
            aim: repr.aim,
            mod_type: repr.mod_type,
            policy,
            modifiers: repr.modifiers,
            duration_rounds: repr.duration_rounds,
            grants: repr.grants,
        })
    }
}

impl Serialize for CombatDefinition {
    /// Serializes legacy fields always, in legacy order, with the new
    /// vectors appended together only for non-legacy shapes. Legacy-equivalent
    /// worlds therefore keep their exact T016-era bytes.
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let legacy = definition_is_legacy(self);
        let len = if legacy {
            15
        } else {
            18 + usize::from(!self.derived.is_empty())
                + usize::from(self.initiative.is_some())
                + usize::from(self.movement.is_some())
                + usize::from(!self.engage.is_empty())
                + usize::from(!self.hostility.is_empty())
        };
        let mut shape = serializer.serialize_struct("CombatDefinition", len)?;
        shape.serialize_field("encounter", &self.encounter)?;
        shape.serialize_field("ruleset", &self.ruleset)?;
        shape.serialize_field("ability", &self.ability)?;
        shape.serialize_field("dice", &self.dice)?;
        shape.serialize_field("attribute", &self.attribute)?;
        shape.serialize_field("health_stat", &self.health_stat)?;
        shape.serialize_field("attribute_names", &self.attribute_names)?;
        shape.serialize_field("damage", &self.damage)?;
        shape.serialize_field("cost", &self.cost)?;
        shape.serialize_field("requires_target", &self.requires_target)?;
        shape.serialize_field("allow_self_target", &self.allow_self_target)?;
        shape.serialize_field("outcome_table", &self.outcome_table)?;
        shape.serialize_field("pool_id", &self.pool_id)?;
        shape.serialize_field("pool_max", &self.pool_max)?;
        shape.serialize_field("pool_refresh", &self.pool_refresh)?;
        if !legacy {
            shape.serialize_field("abilities", &self.abilities)?;
            shape.serialize_field("pools", &self.pools)?;
            shape.serialize_field("effects", &self.effects)?;
            if !self.derived.is_empty() {
                shape.serialize_field("derived", &self.derived)?;
            }
            if let Some(initiative) = &self.initiative {
                shape.serialize_field("initiative", initiative)?;
            }
            if let Some(movement) = &self.movement {
                shape.serialize_field("movement", movement)?;
            }
            if !self.engage.is_empty() {
                shape.serialize_field("engage", &self.engage)?;
            }
            if !self.hostility.is_empty() {
                shape.serialize_field("hostility", &self.hostility)?;
            }
        }
        shape.end()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CombatDefinitionRepr {
    encounter: Ulid,
    ruleset: Ulid,
    ability: Ulid,
    dice: DiceExpr,
    attribute: String,
    health_stat: String,
    attribute_names: Vec<String>,
    damage: Vec<(Outcome, u32)>,
    cost: u32,
    requires_target: bool,
    allow_self_target: bool,
    outcome_table: OutcomeTable,
    pool_id: Ulid,
    pool_max: u32,
    pool_refresh: RefreshTrigger,
    #[serde(default)]
    abilities: Option<Vec<AbilityDefinition>>,
    #[serde(default)]
    pools: Option<Vec<PoolTemplate>>,
    #[serde(default)]
    effects: Option<Vec<EffectDefinition>>,
    #[serde(default)]
    derived: Vec<DerivedStat>,
    #[serde(default)]
    initiative: Option<InitiativeRule>,
    #[serde(default)]
    movement: Option<TurnMovement>,
    #[serde(default)]
    engage: Vec<EngageRule>,
    #[serde(default)]
    hostility: Hostility,
}

impl<'de> Deserialize<'de> for CombatDefinition {
    /// Decodes legacy saves by rebuilding the single-entry vectors from the
    /// legacy copies; vector-carrying saves keep their vectors for the
    /// world-level coherence check to validate.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let repr = CombatDefinitionRepr::deserialize(deserializer)?;
        if !repr.engage.iter().all(EngageRule::is_valid) {
            return Err(serde::de::Error::custom(
                "engage proximity distance must be positive",
            ));
        }
        let legacy_present =
            repr.abilities.is_none() && repr.pools.is_none() && repr.effects.is_none();
        if legacy_present {
            let primary = ResourcePoolId(repr.pool_id);
            let rebuilt = AbilityDefinition {
                ability: repr.ability,
                dice: repr.dice.clone(),
                attribute: repr.attribute.clone(),
                defense: AbilityDefense::ActorAttribute,
                outcome_table: repr.outcome_table.clone(),
                damage: repr.damage.clone(),
                costs: vec![(primary, repr.cost)],
                ends_turn: true,
                effect: None,
                natural_die: None,
                requires_target: repr.requires_target,
                allow_self_target: repr.allow_self_target,
                recovery_ticks: None,
                repeats_in_real_time: false,
                bonus_stats: Vec::new(),
                damage_dice: Vec::new(),
                range: None,
            };
            let pools = vec![PoolTemplate {
                id: repr.pool_id,
                max: repr.pool_max,
                refresh: repr.pool_refresh,
            }];
            Ok(Self {
                encounter: repr.encounter,
                ruleset: repr.ruleset,
                ability: repr.ability,
                dice: repr.dice,
                attribute: repr.attribute,
                health_stat: repr.health_stat,
                attribute_names: repr.attribute_names,
                damage: repr.damage,
                cost: repr.cost,
                requires_target: repr.requires_target,
                allow_self_target: repr.allow_self_target,
                outcome_table: repr.outcome_table,
                pool_id: repr.pool_id,
                pool_max: repr.pool_max,
                pool_refresh: repr.pool_refresh,
                abilities: vec![rebuilt],
                pools,
                effects: Vec::new(),
                derived: repr.derived,
                initiative: repr.initiative,
                movement: repr.movement,
                engage: repr.engage,
                hostility: repr.hostility,
            })
        } else {
            Ok(Self {
                encounter: repr.encounter,
                ruleset: repr.ruleset,
                ability: repr.ability,
                dice: repr.dice,
                attribute: repr.attribute,
                health_stat: repr.health_stat,
                attribute_names: repr.attribute_names,
                damage: repr.damage,
                cost: repr.cost,
                requires_target: repr.requires_target,
                allow_self_target: repr.allow_self_target,
                outcome_table: repr.outcome_table,
                pool_id: repr.pool_id,
                pool_max: repr.pool_max,
                pool_refresh: repr.pool_refresh,
                abilities: repr.abilities.unwrap_or_default(),
                pools: repr.pools.unwrap_or_default(),
                effects: repr.effects.unwrap_or_default(),
                derived: repr.derived,
                initiative: repr.initiative,
                movement: repr.movement,
                engage: repr.engage,
                hostility: repr.hostility,
            })
        }
    }
}

fn is_suspend(value: &EffectsOnExit) -> bool {
    *value == EffectsOnExit::Suspend
}

fn lifecycle_is_default(value: &Lifecycle) -> bool {
    *value == Lifecycle::default()
}

/// What a creature's attached effects become at exit (ruleset
/// `effects_on_exit`, T139 D9).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectsOnExit {
    /// Stored as remaining rounds at leave and at release.
    #[default]
    Suspend,
    /// Dropped at leave and at release.
    Strip,
    /// Dropped at release; stored at leave.
    StripAtRelease,
}

/// The creature-lifecycle rules one encounter runs under, fixed at start
/// (T139 D13). Skipped from `CombatState` when every field is at its default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lifecycle {
    /// Authored participants spawn fresh and are never written back: the
    /// encounter's `respawns`, or a `registered` ruleset (D2).
    #[serde(default, skip_serializing_if = "is_false")]
    pub respawns: bool,
    /// What attached effects become at exit.
    #[serde(default, skip_serializing_if = "is_suspend")]
    pub effects_on_exit: EffectsOnExit,
    /// A TB round-0 joiner whose slot has passed acts right after the
    /// current turn (ruleset `late_join: after_active`, D7).
    #[serde(default, skip_serializing_if = "is_false")]
    pub join_after_active: bool,
}

/// Encounter-level state; `None` when no encounter is active.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatState {
    /// The immutable symbolic combat definition.
    pub definition: CombatDefinition,
    /// Completed rounds; zero until the first rollover.
    pub round: u32,
    /// The entity whose turn it is, or `None` when terminal.
    pub active: Option<EntityId>,
    /// The encounter's time policy; omitted when turn-based (ADR-0029 T1).
    #[serde(default, skip_serializing_if = "is_turn_based")]
    pub mode: EncounterMode,
    /// Round length and clock; `None` means TB-only (ADR-0029 T2, T3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock: Option<EncounterClock>,
    /// The requested mode, applied at the next round boundary (ADR-0029 T9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_mode: Option<EncounterMode>,
    /// The encounter's creature-lifecycle rules (T139); omitted at defaults.
    #[serde(default, skip_serializing_if = "lifecycle_is_default")]
    pub lifecycle: Lifecycle,
    /// TB round-0 joiners that act right after the current turn, in join
    /// order (D7); always empty otherwise. Skipped when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_joins: Vec<EntityId>,
}

/// One authored participant's resolved references for the adapter.
#[derive(Debug)]
pub struct PlacementAndArea<'a> {
    /// The placed-creature document.
    pub placement: &'a AuthoredPlacement,
    /// The area owning the placement.
    pub area: Ulid,
}

/// Resolved references one encounter adapter consumes.
///
/// All maps are caller-assembled from data-validated documents: the adapter
/// re-checks the combat table (positions below) but does not re-run data
/// validation. The caller must supply every ruleset-listed ability and
/// outcome table the encounter transitively needs, plus every referenced
/// effect.
#[derive(Debug)]
pub struct EncounterSpec<'a> {
    /// The authored encounter (participants in authored order).
    pub encounter: &'a AuthoredEncounter,
    /// The encounter's governing ruleset.
    pub ruleset: &'a AuthoredRuleset,
    /// Ability documents by identity.
    pub abilities: &'a BTreeMap<Ulid, &'a AuthoredAbility>,
    /// Outcome-table documents by identity.
    pub outcome_tables: &'a BTreeMap<Ulid, &'a AuthoredOutcomeTable>,
    /// Placement documents with their owning areas, by placement identity.
    pub placements: &'a BTreeMap<Ulid, PlacementAndArea<'a>>,
    /// Creature prefabs by identity.
    pub creatures: &'a BTreeMap<Ulid, &'a AuthoredCreature>,
    /// Effect documents by identity.
    pub effects: &'a BTreeMap<Ulid, &'a AuthoredEffect>,
    /// The encounter's hostility predicate (ADR-0039 A3.6); `None` is the
    /// empty table, every two different sides opposed.
    pub hostility: Option<&'a Hostility>,
}

/// Terminal per-participant result retained by [`end_encounter`] (never
/// persisted).
///
/// Death results survive release through this summary and the queued
/// [`Died`](crate::SimEvent::Died) envelopes: the entities stay live, only
/// their combat scheduling and components are stripped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParticipantResult {
    /// The authored placement this combatant was instantiated from.
    pub placement: Ulid,
    /// The runtime entity (stays live across release).
    pub entity: EntityId,
    /// Health at release (zero for the dead).
    pub health: u32,
    /// Whether this combatant died (`health == 0` agreement holds).
    pub dead: bool,
}

/// The retained outcome of one released encounter (never persisted).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncounterSummary {
    /// Encounter identity the released fight was built from.
    pub encounter: Ulid,
    /// Ruleset identity governing the released fight.
    pub ruleset: Ulid,
    /// Rounds completed at release.
    pub round: u32,
    /// Per-participant results in authored participant order.
    pub results: Vec<ParticipantResult>,
}

/// One player/authoritative action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatAction {
    /// Use one listed ability from `actor` onto `target`.
    UseAbility {
        /// The acting combatant; must hold the active turn.
        actor: EntityId,
        /// The ability to use; must be one listed ability.
        ability: Ulid,
        /// The targeted combatant.
        target: EntityId,
    },
    /// Complete the active turn without spending, drawing, damage, or effect.
    EndTurn {
        /// The acting combatant; must hold the active turn.
        actor: EntityId,
    },
    /// Clear `actor`'s RT standing order (ADR-0029 T8). RT only.
    Stop {
        /// The combatant whose order is cleared.
        actor: EntityId,
    },
}

/// The observed result of one accepted action (never persisted).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionOutcome {
    /// The acting combatant.
    pub actor: EntityId,
    /// The targeted combatant.
    pub target: EntityId,
    /// The ability that was used.
    pub ability: Ulid,
    /// The dice trace drawn on the combat stream.
    pub roll: DiceRoll,
    /// The unsaturated actor-minus-defence difference.
    pub margin: i64,
    /// The table-selected outcome.
    pub outcome: Outcome,
    /// The damage applied: the flat amount plus any damage dice, clamped
    /// into `0..=u32::MAX` (zero on unmapped outcomes).
    pub damage: u32,
    /// Whether this action killed the target.
    pub target_died: bool,
}
