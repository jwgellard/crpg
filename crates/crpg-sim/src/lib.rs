#![forbid(unsafe_code)]
#![warn(missing_docs)]
//! Simulation engine: purpose-built entity/component store, systems,
//! fixed-order tick loop, spatial queries, movement, LOS, and encounter
//! management — the authoritative world the server owns.
//!
//! `crpg-sim` sits above `crpg-core`, `crpg-data` and `crpg-rules` in the
//! dependency graph and is the crate every live-simulation consumer
//! (`crpg-net`, `crpg-script`, `crpg-persist`, the server) reaches. Today it
//! holds the [`World`] skeleton, the fixed-step [`tick`] loop with its first
//! system, the [`end_turn`] advance primitive, and the [`state_hash`]
//! measurement instrument. Further systems, movement and components arrive in
//! later tasks; the module docs say which task owns each missing piece so
//! nothing here reads as finished. The `preview` module holds the exact
//! counting layer of the read-only action preview (T143).

// T097: the unit-test fixtures are included with `#[path]` (`combat/tests.rs`
// and `history/tests.rs` both name `../../tests/support/mod.rs`), so the crate
// names itself the way an integration test does.
#[cfg(test)]
extern crate self as crpg_sim;

pub mod area;
pub mod campaign;
pub mod catalog;
pub mod combat;
pub mod continuation;
pub mod creature;
pub mod event;
pub mod hash;
pub mod history;
pub mod movement;
pub mod operation;
pub mod preview;
pub mod store;
pub mod tick;
pub mod timeline;
pub mod transform;
pub mod world;

pub use area::{transfer_entity, transfer_history_entity, AreaError};
pub use campaign::{
    campaign_hash, Campaign, CampaignApplied, CampaignError, CampaignQuestError, CampaignState,
    StagedState,
};
pub use catalog::{granted_only_abilities, RulesCatalog};
pub use combat::{
    end_encounter, engagement_due, fight_is_live, join_encounter, leave_encounter, legal_actions,
    opposed, perform_action, record_view, request_mode, roll_check, side_of, start_encounter,
    start_encounter_in_mode, start_encounter_with_members, validate_action, AbilityDefense,
    AbilityDefinition, ActionOutcome, AttachedEffect, CheckError, CombatAction, CombatDefinition,
    CombatError, CombatState, Combatant, DerivedStat, EffectAim, EffectDefinition, EffectModifier,
    EffectOp, EffectTarget, EffectsOnExit, EncounterClock, EncounterMode, EncounterSpec,
    EncounterSummary, EngageRule, Hostility, InitiativeRule, IntFormula, LegalActionsError,
    Lifecycle, ParticipantResult, PlacementAndArea, PoolTemplate, RecordCheck, RulesView,
    RulesViewError, Side, StandingOrder, CHECK_ROLL_STREAM, COMBAT_BONUS_MOD_TYPE,
    COMBAT_ROLL_STREAM, COMBAT_ROLL_TAG, HOSTILE_BELOW, MAX_COMBATANTS, MAX_COMBAT_STATS,
    MAX_LEGAL_ACTIONS, RT_CLOCK_MAX,
};
pub use continuation::{ContinuationError, OpenDialogue, QuestProgress, ScriptContinuation};
pub use creature::{register_creature, CreatureSpec, CreatureState, Entrant, SuspendedEffect};
pub use event::SimEvent;
pub use hash::state_hash;
pub use history::{
    history_hash, HistoryEnvelope, HistoryError, HistoryEvent, HistoryWorld, HISTORY_VERSION,
    MAX_HISTORY_BYTES, MAX_HISTORY_EVENTS, MAX_HISTORY_PAGE, MAX_HISTORY_STRING_BYTES,
    MAX_OPERATION_CALL_BYTES,
};
pub use movement::{
    perform_move, point_at, route_cost, route_length, route_measure, seg_len, snap, to_f32,
    validate_move, validate_route, within_range, ActiveRoute, CancelReason, Measure, MoveError,
    MoveOutcome, MoveRoute, MovementFact, Mover, NavRevision, RouteTag, TurnMovement,
    COORD_LIMIT_RAW, MAX_ROUTE_LENGTH_RAW, MAX_ROUTE_POINTS,
};
pub use operation::{
    Applied, HandlerBinding, HandlerRefusal, Operation, OperationContext, OperationHandler,
    OperationRefusal, OperationRegistry, RegistryError, Scope, Store, StoreSet, TargetRule,
    AREA_TRAVEL, COMBAT_END_TURN, COMBAT_RELEASE, COMBAT_STOP, COMBAT_USE_ABILITY,
    MAX_OPERATION_UNITS, REST_TAKE, SERVER_ONLY,
};
pub use preview::{
    preview_action, ActionPreview, OutcomeOdds, PreviewCount, PreviewError, PreviewPart,
    PreviewRules, PreviewScope, MAX_PREVIEW_COST,
};
pub use store::ComponentStore;
pub use tick::{end_turn, tick, tick_with_movement};
pub use timeline::{InitiativeKey, Timeline};
pub use transform::Transform;
pub use world::{EntityMeta, World};
