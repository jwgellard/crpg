# T180-facts: S1 sim combat split fact pack

## 1. Header

- Base commit: `b8ec8117baa37855b46bf6367625bb5336038c75` (`git rev-parse HEAD`, 2026-12-18).
- Date: 2026-12-18 (UTC).
- `wc -l crates/crpg-sim/src/combat.rs`: **5612**.
- Files `combat.rs` includes, or that include it:
  - `crates/crpg-sim/src/combat.rs` (5612 lines) includes `crates/crpg-sim/tests/support/mod.rs` (1084 lines) via `#[path = "../tests/support/mod.rs"]` at `combat.rs:4838`.
  - `crates/crpg-sim/src/lib.rs` (71 lines) declares `pub mod combat;` at `lib.rs:23` and re-exports it at `lib.rs:38-48`.
- No other `#[path]` or `include!` in the repository pulls `crates/crpg-sim/src/combat.rs` into or out of another file. (`crates/crpg-sim/src/history/tests.rs:13` separately includes the same `tests/support/mod.rs` as `#[path = "../../tests/support/mod.rs"]`; it does not include `combat.rs`.)

## 2. Item map

Every top-level item at file scope in `crates/crpg-sim/src/combat.rs`. Line ranges include the item's leading doc comment/attributes and its closing brace/semicolon. `private` means no `pub`/`pub(crate)` visibility. `n/a` in "private fields" means not a struct (or an enum/trait impl/mod). R5 targets follow `docs/reviews/architecture-2026-12/R5-code-structure.md` §1.3; notes call out where R5 only named a range or where its assignment no longer fits the current code.

| Item | Kind | Lines | Visibility | Private fields | R5 target | Note |
|---|---|---|---|---|---|---|
| `MAX_COMBATANTS` | pub const | 53-54 | pub | no | definition | R5 group (1-120), not named |
| `MAX_COMBAT_STATS` | pub const | 55-56 | pub | no | definition | R5 group (1-120), not named |
| `MAX_LEGAL_ACTIONS` | pub const | 57-58 | pub | no | definition | R5 group (1-120), not named |
| `COMBAT_ROLL_STREAM` | pub const | 59-60 | pub | no | definition | R5 group (1-120), not named |
| `COMBAT_ROLL_TAG` | pub const | 61-62 | pub | no | definition | R5 group (1-120), not named |
| `EFFECT_SOURCE_KIND` | private const | 63-64 | private | no | definition | R5 group (1-120); private, used in view |
| `COMBAT_BONUS_MOD_TYPE` | pub const | 65-67 | pub | no | definition | R5 group (1-120), not named |
| `BONUS_SOURCE_KIND` | private const | 68-69 | private | no | definition | R5 group (1-120); private, used in view/tests |
| `DERIVED_PRECONDITION` | private const | 70-71 | private | no | definition | R5 group (1-120); private, used in convert/start/entry |
| `EncounterMode` | pub enum | 73-82 | pub | n/a | definition | R5 names EncounterMode |
| `RT_CLOCK_MAX` | pub const | 84-86 | pub | no | definition | R5 group (1-120), not named |
| `EncounterClock` | pub struct | 88-95 | pub | no | definition | R5 names EncounterClock |
| `StandingOrder` | pub struct | 97-106 | pub | no | definition | R5 names StandingOrder |
| `is_turn_based` | private fn | 108-110 | private | n/a | definition | not named; used by CombatState serde (mod.rs) |
| `is_false` | private fn | 112-114 | private | n/a | definition | not named; used by Combatant/AbilityDefinition/Lifecycle serde |
| `IntFormula` | pub enum | 124-171 | pub | n/a | definition | R5 names IntFormula |
| `DerivedStat` | pub struct | 173-181 | pub | no | definition | R5 names DerivedStat |
| `InitiativeRule` | pub struct | 183-191 | pub | no | definition | R5 group (121-365), not named |
| `AttachedEffect` | pub struct | 193-200 | pub | no | definition | R5 group (121-365), not named |
| `Combatant` | pub struct | 202-240 | pub | yes | mod.rs | R5 keeps in mod.rs: private fields (208-239); only type here with private fields |
| `Side` | pub enum | 242-249 | pub | n/a | definition | R5 names Side |
| `impl Combatant` | impl | 251-321 | n/a | n/a | mod.rs | kept with Combatant in mod.rs |
| `side_for` | private fn | 323-325 | private | n/a | definition | R5 names side_of; side_for grouped with it |
| `side_of` | pub fn | 327-336 | pub | n/a | definition | R5 names side_of |
| `opposed` | pub fn | 338-347 | pub | n/a | definition | R5 names opposed |
| `fight_is_live` | pub fn | 349-352 | pub | n/a | definition | R5 names fight_is_live |
| `live_sides` | pub(crate) fn | 354-363 | pub(crate) | n/a | definition | R5 group (121-365), not named; pub(crate) |
| `AbilityDefense` | pub enum | 365-390 | pub | n/a | definition | R5 names AbilityDefinition; defense enum grouped |
| `EffectAim` | pub enum | 392-400 | pub | n/a | definition | R5 group (366-935), not named |
| `EffectTarget` | pub enum | 402-415 | pub | n/a | definition | R5 group (366-935), not named |
| `EffectOp` | pub enum | 417-425 | pub | n/a | definition | R5 group (366-935), not named |
| `EffectModifier` | pub struct | 427-442 | pub | no | definition | R5 group (366-935), not named |
| `EffectDefinition` | pub struct | 444-462 | pub | no | definition | R5 names EffectDefinition and its serde |
| `PoolTemplate` | pub struct | 464-473 | pub | no | definition | R5 group (366-935), not named |
| `AbilityDefinition` | pub struct | 475-521 | pub | no | definition | R5 names AbilityDefinition |
| `CombatDefinition` | pub struct | 523-578 | pub | no | definition | R5 names CombatDefinition and its serde |
| `EngageRule` | pub enum | 589-595 | pub | n/a | definition | R5 names EngageRule |
| `impl EngageRule` | impl | 597-604 | n/a | n/a | definition | R5 group; contains private is_valid |
| `engagement_due` | pub fn | 606-638 | pub | n/a | definition | R5 group (366-935), not named |
| `ability_is_legacy` | private fn | 640-653 | private | n/a | definition | R5 names legacy predicates (641-935) |
| `vectors_are_legacy` | private fn | 655-664 | private | n/a | definition | R5 names legacy predicates (641-935) |
| `definition_is_legacy` | private fn | 666-673 | private | n/a | definition | R5 names legacy predicates (641-935) |
| `policy_to_text` | private fn | 675-681 | private | n/a | definition | R5 group (641-935) |
| `policy_from_text` | private fn | 683-690 | private | n/a | definition | R5 group (641-935) |
| `impl Serialize for EffectDefinition` | impl | 692-714 | n/a | n/a | definition | R5 group (366-935); hand-written serde |
| `EffectDefinitionRepr` | private struct | 716-727 | private | yes | definition | R5 group (366-935); private fields |
| `impl<'de> Deserialize<'de> for EffectDefinition` | impl | 729-749 | n/a | n/a | definition | R5 group (366-935); hand-written serde |
| `impl Serialize for CombatDefinition` | impl | 751-804 | n/a | n/a | definition | R5 group (366-935); hand-written serde |
| `CombatDefinitionRepr` | private struct | 806-838 | private | yes | definition | R5 group (366-935); private fields |
| `impl<'de> Deserialize<'de> for CombatDefinition` | impl | 840-933 | n/a | n/a | definition | R5 group (366-935); hand-written serde |
| `is_suspend` | private fn | 935-937 | private | n/a | definition | not named; used by Lifecycle serde |
| `lifecycle_is_default` | private fn | 939-941 | private | n/a | definition | not named; used by CombatState serde (mod.rs) |
| `EffectsOnExit` | pub enum | 943-955 | pub | n/a | definition | R5 group (977-1380), not named |
| `Lifecycle` | pub struct | 957-973 | pub | no | definition | R5 group (977-1380), not named |
| `CombatState` | pub struct | 975-1000 | pub | no | mod.rs | R5 assigns mod.rs as private-field type; no longer fits: all 8 fields are pub (978-999) |
| `PlacementAndArea` | pub struct | 1002-1009 | pub | no | definition | R5 group (977-1380), not named |
| `EncounterSpec` | pub struct | 1011-1034 | pub | no | mod.rs | R5 assigns mod.rs as private-field type; no longer fits: all 7 fields are pub (1020-1033) |
| `ParticipantResult` | pub struct | 1036-1052 | pub | no | definition | R5 group (977-1380), not named |
| `EncounterSummary` | pub struct | 1054-1065 | pub | no | definition | R5 group (977-1380), not named |
| `CombatAction` | pub enum | 1067-1089 | pub | n/a | definition | R5 names CombatAction |
| `ActionOutcome` | pub struct | 1091-1111 | pub | no | definition | R5 names ActionOutcome |
| `CombatError` | pub enum | 1113-1322 | pub | n/a | error | R5 names CombatError; error child |
| `impl std::fmt::Display for CombatError` | impl | 1324-1378 | n/a | n/a | error | R5 names Display |
| `impl std::error::Error for CombatError` | impl | 1380-1380 | n/a | n/a | error | R5 group |
| `TransitionFacts` | pub(crate) struct | 1382-1402 | pub(crate) | no | rounds | R5 layout not item-named; assigned rounds |
| `TickEvent` | pub(crate) enum | 1404-1414 | pub(crate) | n/a | rounds | R5 layout not item-named; assigned rounds |
| `TickFacts` | pub(crate) struct | 1416-1425 | pub(crate) | no | rounds | R5 layout not item-named; assigned rounds |
| `StartFacts` | pub(crate) struct | 1427-1435 | pub(crate) | no | start | R5 layout not item-named; assigned start |
| `map_outcome` | private fn | 1437-1446 | private | n/a | convert | R5 names wire-to-runtime conversion |
| `convert_refresh` | pub(crate) fn | 1448-1466 | pub(crate) | n/a | convert | R5 names wire-to-runtime conversion |
| `CreatureStats` | pub(crate) struct | 1468-1478 | pub(crate) | no | convert | R5 group (1438-1583), not named |
| `read_creature_stats` | pub(crate) fn | 1480-1546 | pub(crate) | n/a | convert | R5 names read_creature_stats |
| `map_policy` | private fn | 1548-1555 | private | n/a | convert | R5 names map_policy |
| `start_encounter` | pub fn | 1557-1585 | pub | n/a | start | R5 names start_encounter* |
| `start_encounter_in_mode` | pub fn | 1587-1600 | pub | n/a | start | R5 names start_encounter* |
| `start_encounter_tracked` | pub(crate) fn | 1602-1614 | pub(crate) | n/a | start | R5 group (1583-2597) |
| `start_encounter_in_mode_tracked` | pub(crate) fn | 1616-1626 | pub(crate) | n/a | start | R5 group (1583-2597) |
| `start_encounter_with_members` | pub fn | 1628-1649 | pub | n/a | start | R5 group (1583-2597) |
| `start_encounter_with_members_tracked` | pub(crate) fn | 1651-2597 | pub(crate) | n/a | start | R5 cites :1654 to :2597 |
| `Source` | private enum | 2599-2607 | private | n/a | start | R5 2600-3018 groups with join/leave; private start helper |
| `derived_failure` | private fn | 2609-2644 | private | n/a | start | R5 2600-3018 range; used only in start check |
| `MemberSeat` | private struct | 2646-2659 | private | yes | start | R5 2600-3018 range; private start helper |
| `check_entry` | private fn | 2661-2672 | private | n/a | start | R5 2600-3018 range; called only by start |
| `check_ruleset` | private fn | 2674-2701 | private | n/a | start | R5 2600-3018 range; used by start and join (entry) |
| `check_stats_and_tags` | private fn | 2703-2720 | private | n/a | start | R5 2600-3018 range; used by start and join (entry) |
| `enter_combatant` | private fn | 2722-2769 | private | n/a | entry | R5 names enter_combatant (join/leave) |
| `exit_record` | private fn | 2771-2820 | private | n/a | entry | R5 names exit_record (join/leave) |
| `join_encounter` | pub fn | 2822-2967 | pub | n/a | entry | R5 names join_encounter |
| `leave_encounter` | pub fn | 2969-2982 | pub | n/a | entry | R5 names leave_encounter |
| `leave_encounter_tracked` | pub(crate) fn | 2984-3017 | pub(crate) | n/a | entry | R5 2600-3018 join/leave range |
| `ability_entry` | pub(crate) fn | 3018-3027 | pub(crate) | n/a | view | R5 3019-3396 helper range (not item-named) |
| `effect_entry` | private fn | 3029-3035 | private | n/a | view | R5 3019-3396 helper range (not item-named) |
| `pool_balance` | pub(crate) fn | 3037-3047 | pub(crate) | n/a | view | R5 3019-3396 helper range (not item-named) |
| `spend_pool` | pub(crate) fn | 3049-3062 | pub(crate) | n/a | view | R5 3019-3396 helper range (not item-named) |
| `convert_formula` | private fn | 3064-3110 | private | n/a | convert | R5 3019-3396 formula conversion (not item-named) |
| `formula_expr` | private fn | 3112-3152 | private | n/a | convert | R5 3019-3396 formula conversion (not item-named) |
| `int_definitions` | pub(crate) fn | 3154-3190 | pub(crate) | n/a | convert | R5 3019-3396 group (not item-named) |
| `base_block` | private fn | 3192-3215 | private | n/a | convert | R5 3019-3396 group (not item-named) |
| `query_int` | private fn | 3217-3231 | private | n/a | convert | R5 3019-3396 group (not item-named) |
| `rebuild_modifier` | private fn | 3233-3264 | private | n/a | view | R5 3019-3396 group (not item-named) |
| `Folds` | private struct | 3266-3271 | private | yes | view | R5 names modifier folds; private fields |
| `view_modifiers` | private fn | 3273-3310 | private | n/a | view | R5 names view_modifiers |
| `combatant_tags` | private fn | 3312-3336 | private | n/a | view | R5 3019-3396 group (not item-named) |
| `bonus_modifiers` | private fn | 3338-3370 | private | n/a | view | R5 3019-3396 group (not item-named) |
| `ActionPlan` | pub(crate) struct | 3372-3390 | pub(crate) | no | plan | R5 plan.rs; fields pub(crate) |
| `action_plan` | pub(crate) fn | 3392-3590 | pub(crate) | n/a | plan | R5 names action_plan |
| `validate_action` | pub fn | 3592-3619 | pub | n/a | plan | R5 names validate_action |
| `Admission` | pub(crate) enum | 3621-3628 | pub(crate) | n/a | plan | R5 names admit/Admission in plan range |
| `admit` | pub(crate) fn | 3630-3812 | pub(crate) | n/a | plan | R5 names admit |
| `range_stage` | private fn | 3814-3838 | private | n/a | plan | R5 plan range; private helper of admit |
| `LegalActionsError` | pub enum | 3840-3852 | pub | n/a | error | R5 3396-3970 lists legal_actions; error type assigned error |
| `impl std::fmt::Display for LegalActionsError` | impl | 3854-3863 | n/a | n/a | error | R5 3396-3970 range; error child |
| `impl std::error::Error for LegalActionsError` | impl | 3865-3873 | n/a | n/a | error | R5 3396-3970 range; error child |
| `legal_actions` | pub fn | 3875-3948 | pub | n/a | plan | R5 names legal_actions |
| `perform_action` | pub fn | 3950-3972 | pub | n/a | resolve | R5 names perform_action |
| `perform_action_tracked` | pub(crate) fn | 3974-4078 | pub(crate) | n/a | resolve | R5 names perform_action |
| `resolve_use` | pub(crate) fn | 4080-4217 | pub(crate) | n/a | resolve | R5 names resolve_use |
| `damage_for` | private fn | 4219-4238 | private | n/a | resolve | R5 names damage |
| `spend_costs` | private fn | 4240-4263 | private | n/a | resolve | R5 names costs |
| `attach_effect` | private fn | 4265-4298 | private | n/a | resolve | R5 names effects |
| `tb_round_start` | private fn | 4300-4361 | private | n/a | rounds | R5 names round/turn rollover |
| `advance_tracked` | pub(crate) fn | 4363-4478 | pub(crate) | n/a | rounds | R5 names round/turn rollover |
| `set_terminal` | private fn | 4480-4492 | private | n/a | rounds | R5 names round/turn rollover |
| `alive_ids` | private fn | 4494-4504 | private | n/a | rounds | R5 4308-4837 rounds range, not named |
| `request_mode` | pub fn | 4506-4525 | pub | n/a | rounds | R5 names mode switch |
| `deliver_clock_advance` | private fn | 4527-4549 | private | n/a | rounds | R5 4308-4837 rounds range, not named |
| `rt_round_start` | private fn | 4551-4583 | private | n/a | rounds | R5 names round/turn rollover |
| `switch_to_real_time` | private fn | 4585-4604 | private | n/a | rounds | R5 names mode switch |
| `switch_to_turn_based` | private fn | 4606-4626 | private | n/a | rounds | R5 names mode switch |
| `rt_running` | private fn | 4628-4639 | private | n/a | rounds | R5 names rt_running (:4630) |
| `clock_stage` | pub(crate) fn | 4641-4680 | pub(crate) | n/a | rounds | R5 names clock_stage |
| `execution_stage` | pub(crate) fn | 4682-4789 | pub(crate) | n/a | rounds | R5 names execution_stage |
| `end_encounter` | pub fn | 4791-4833 | pub | n/a | rounds | R5 names end_encounter |
| `support` | private mod | 4837-4840 | private | n/a | tests | R5 names #[path] include; path must become ../../tests/support/mod.rs |
| `rt_refresh_tests` | private mod | 4842-5040 | private | n/a | tests | R5 tests.rs (currently four inline test modules) |
| `surface_tests` | private mod | 5042-5204 | private | n/a | tests | R5 tests.rs |
| `draw_tests` | private mod | 5206-5420 | private | n/a | tests | R5 tests.rs |
| `join_leave_facts_tests` | private mod | 5421-5612 | private | n/a | tests | R5 tests.rs |

## 3. The `#[path]` include and `lib.rs`

`crates/crpg-sim/src/lib.rs` lines that declare or re-export `combat` (quoted, line numbers included):

```text
17: // T097: the unit-test fixtures are included with `#[path]`, so the crate
18: // names itself the way an integration test does.
19: #[cfg(test)]
20: extern crate self as crpg_sim;
23: pub mod combat;
38: pub use combat::{
39:     end_encounter, engagement_due, fight_is_live, join_encounter, leave_encounter, legal_actions,
40:     opposed, perform_action, request_mode, side_of, start_encounter, start_encounter_in_mode,
41:     start_encounter_with_members, validate_action, AbilityDefense, AbilityDefinition,
42:     ActionOutcome, AttachedEffect, CombatAction, CombatDefinition, CombatError, CombatState,
43:     Combatant, DerivedStat, EffectAim, EffectDefinition, EffectModifier, EffectOp, EffectTarget,
44:     EffectsOnExit, EncounterClock, EncounterMode, EncounterSpec, EncounterSummary, EngageRule,
45:     InitiativeRule, IntFormula, LegalActionsError, Lifecycle, ParticipantResult, PlacementAndArea,
46:     PoolTemplate, Side, StandingOrder, COMBAT_BONUS_MOD_TYPE, COMBAT_ROLL_STREAM, COMBAT_ROLL_TAG,
47:     MAX_COMBATANTS, MAX_COMBAT_STATS, MAX_LEGAL_ACTIONS, RT_CLOCK_MAX,
48: };
```

`combat.rs` `#[path]` include:

```text
4837: #[cfg(test)]
4838: #[path = "../tests/support/mod.rs"]
4839: #[allow(dead_code, clippy::duplicate_mod)]
4840: mod support;
```

No other `#[path = ...]` pulls a file into or out of `crates/crpg-sim/src/combat.rs`. R5 §1.3 says the path at `:4838` and the comment at `lib.rs:17` change to `../../tests/support/mod.rs` (i.e. `combat/tests.rs` -> `crates/crpg-sim/tests/support/mod.rs`).

In-crate users of `crate::combat::...` paths (they must keep resolving through `combat/mod.rs` re-exports):
- `crates/crpg-sim/src/creature.rs:18-20`: `convert_refresh`, `read_creature_stats`, `CombatError`, `CreatureStats`, `MAX_COMBAT_STATS`.
- `crates/crpg-sim/src/history.rs:47-52`: `join_encounter`, `leave_encounter_tracked`, `perform_action_tracked`, `start_encounter_in_mode_tracked`, `start_encounter_with_members_tracked`, `ActionOutcome`, `CombatAction`, `CombatError`, `EncounterMode`, `EncounterSpec`, `EncounterSummary`, `TickEvent`, `TransitionFacts`; plus `crate::combat::end_encounter` (`:1085`) and `crate::combat::request_mode` (`:1107`).
- `crates/crpg-sim/src/history/tests.rs:22,33,165,193,223`: `CombatAction`, `EncounterSpec`, `ActionOutcome`, `EncounterSummary`, `start_encounter_tracked`, `perform_action_tracked`, `end_encounter`.
- `crates/crpg-sim/src/movement.rs:36-38`: `pool_balance`, `spend_pool`, `validate_action`, `CombatAction`, `CombatError`, `EncounterMode`; `crate::combat::TickFacts` (`:981`).
- `crates/crpg-sim/src/preview/mod.rs:23-26`: `ability_entry`, `action_plan`, `admit`, `AbilityDefense`, `AbilityDefinition`, `ActionPlan`, `Admission`, `CombatAction`, `CombatError`.
- `crates/crpg-sim/src/tick.rs:12,80,95`: `TickFacts`, `clock_stage`, `execution_stage`.
- `crates/crpg-sim/src/world.rs:36-40`: `int_definitions`, `AbilityDefense`, `CombatState`, `Combatant`, `EffectTarget`, `EncounterMode`, `TransitionFacts`, `COMBAT_BONUS_MOD_TYPE`, `COMBAT_ROLL_TAG`, `RT_CLOCK_MAX`; plus `crate::combat::EffectOp` (`:570`), `live_sides` (`:1120`, `:1146`), `advance_tracked` (`:1143`).

## 4. Inline tests

There is no single `mod tests` in `combat.rs`. The test section is lines 4837-5612 (**776 lines inclusive**; R5 §1.1 says 775) and consists of one `#[path]` support module plus four `#[cfg(test)]` inline modules. Total `#[test]` count: **13**.

- `mod support` (`combat.rs:4837-4840`): attributes `#[cfg(test)]` (`4837`), `#[path = "../tests/support/mod.rs"]` (`4838`), `#[allow(dead_code, clippy::duplicate_mod)]` (`4839`). Includes `crates/crpg-sim/tests/support/mod.rs` (1084 lines), which uses public `crpg_sim` API only (`use crpg_sim::{start_encounter, EncounterSpec, PlacementAndArea, World};` at `tests/support/mod.rs:16-17`) and has no tests of its own; its submodules `rt`, `surface`, `draws`, `creature` are inline in that file (`:351`, `:616`, `:798`, `:924`).
- `mod rt_refresh_tests` (`4842-5040`), **3 tests**:
  - `use` block `4846-4849`: `use std::num::NonZeroU32;` / `use super::support::rt::capable;` / `use super::*;` (function-local imports at `4905`, `4985`).
  - Tests: `clock_bound_is_the_largest_initiative_key` (`4895-4900`), `round_and_turn_start_pools_refresh_exactly_once` (`4903-4981`), `on_tick_deliveries_are_counted_exactly` (`4983-5039`).
  - Helpers: `refill_one` (`4851-4856`), `make_partial` (`4858-4868`), `zero_all` (`4870-4885`), `balances` (`4887-4893`).
  - Private items touched: `Combatant.action_pool` (`4863`, `4874`, `4876`, `4891`, `5005`), `Combatant.extra_pools` (`4864`, `4878`, `4891`, `5006`). (`request_mode`, `perform_action`, `RT_CLOCK_MAX`, `EncounterMode`, `CombatAction` are public.)
- `mod surface_tests` (`5042-5204`), **3 tests**:
  - `use` block `5046-5047`: `use super::support::Fixture;` / `use super::*;`.
  - Tests: `ability_is_legacy_follows_its_table` (`5060-5099`), `definition_is_legacy_follows_its_table` (`5101-5152`), `synthetic_bonus_ids_skip_the_ids_a_view_uses` (`5175-5203`).
  - Helpers: `legacy` (`5050-5053`), `dice` (`5055-5057`), `view_of` (`5154-5173`).
  - Private items touched: `ability_is_legacy` (`5065`, `5096`), `definition_is_legacy` (`5104`, `5150`), `bonus_modifiers` (`5180`, `5193`), `BONUS_SOURCE_KIND` (`5195`).
- `mod draw_tests` (`5206-5420`), **4 tests**:
  - `use` block `5211-5217`: `use super::support::draws::{defend_opposed, grant, set_tags};` / `use super::support::surface::{act, always_success, attach_to_ability, edit_ability, effect_doc, modifier, start};` / `use super::support::Fixture;` / `use super::*;` / `use serde_json::json;`.
  - Tests: `the_bonus_lists_concatenate_in_one_view_when_self_targeted` (`5240-5271`), `the_tag_projection_follows_the_attachments` (`5273-5324`), `plan_carries_the_tag_projection_for_actor_and_target` (`5326-5392`), `opposing_synthetic_bonus_ids_skip_the_target_views_ids` (`5394-5419`).
  - Helpers: `plan_of` (`5219-5230`), `ids_and_values` (`5232-5238`).
  - Private items touched: `combatant_tags` (`5305`). `ActionPlan`, `action_plan`, `ability_entry`, `admit`, `Admission` are `pub(crate)`, not private; `attached()`/`tags()` are public methods.
- `mod join_leave_facts_tests` (`5421-5612`), **3 tests**:
  - `use` block `5427-5433`: `use crpg_core::{EntityId, Ulid};` / `use crpg_data::LateJoinWire;` / `use super::support::creature::{add_outsider, set_hooks};` / `use super::support::rt::{capable, capable_trio};` / `use super::support::Fixture;` / `use super::*;`.
  - Tests: `e7_pending_flush_reports_the_joiner_as_head` (`5458-5497`), `e14_leave_reports_what_it_settled` (`5499-5569`), `e14_rt_and_boundary_leaves` (`5571-5612`).
  - Helpers: `bound` (`5435-5437`), `begin` (`5439-5443`), `ids` (`5445-5447`), `end` (`5449-5454`).
  - Private items touched: none. It uses `pub(crate)` `perform_action_tracked` (`5450`), `leave_encounter_tracked` (`5512` and later), `TransitionFacts`, and public APIs (`join_encounter`, `start_encounter_with_members`, `request_mode`, `world.despawn_tracked`).
- Note on `use super::*`: in all four modules it currently imports the `combat` module's items (including private ones). If they become submodules of `combat/tests.rs`, `super::*` inside them resolves to `tests`, not `combat` (`4849`, `5047`, `5216`, `5433`); `combat/tests.rs` needs `use super::*;` or the submodules need `use super::super::*;`.

## 5. Cross-item privacy

All file:line references below are `crates/crpg-sim/src/combat.rs`. "Defined in (target)" uses the item-map target. Cross-target private items are those whose definition and use sit in different R5 target children (including `mod.rs`).

| Item | Defined in (target) | Used in (target:line) |
|---|---|---|
| `EFFECT_SOURCE_KIND` (private const) | definition:64 | view:3254 |
| `BONUS_SOURCE_KIND` (private const) | definition:69 | view:3357; tests:5195 |
| `DERIVED_PRECONDITION` (private const) | definition:71 | convert:3078, 3081; start:1826, 2413, 2628; entry:2905 |
| `is_turn_based` (private fn) | definition:108 | mod.rs:985 |
| `is_false` (private fn) | definition:112 | mod.rs:234; definition:508, 964, 971 |
| `ability_is_legacy` (private fn) | definition:641 | definition:663; tests:5065, 5096 |
| `definition_is_legacy` (private fn) | definition:667 | definition:760; tests:5104, 5150 |
| `lifecycle_is_default` (private fn) | definition:939 | mod.rs:994 |
| `EngageRule::is_valid` (private method) | definition:599 | definition:849; start:2398 |
| `map_outcome` (private fn) | convert:1438 | start:1907, 1918, 1982, 2150, 2230 |
| `map_policy` (private fn) | convert:1549 | start:2040, 2088, 2212 |
| `check_ruleset` (private fn) | start:2676 | start:2375, 2670; entry:2873 |
| `check_stats_and_tags` (private fn) | start:2705 | start:2384, 2671; entry:2889 |
| `enter_combatant` (private fn) | entry:2725 | start:2488, 2554; entry:2938 |
| `exit_record` (private fn) | entry:2774 | entry:3013; rounds:4827 |
| `effect_entry` (private fn) | view:3030 | entry:2747; view:3289, 3328; resolve:4274 |
| `convert_formula` (private fn) | convert:3069 | convert:3072, 3073; start:1712 |
| `base_block` (private fn) | convert:3194 | start:1831, 2421, 2451, 2632; entry:2909; plan:3441, 3447 |
| `query_int` (private fn) | convert:3219 | start:1844, 2435, 2465, 2642; entry:2918; plan:3513, 3522, 3538, 3559, 3565 |
| `view_modifiers` (private fn) | view:3276 | plan:3464, 3475 |
| `combatant_tags` (private fn) | view:3314 | plan:3454, 3458; tests:5305 |
| `bonus_modifiers` (private fn) | view:3341 | plan:3569, 3573, 3576; tests:5180, 5193 |
| `set_terminal` (private fn) | rounds:4485 | resolve:4057; rounds:4437, 4473 |
| `Folds` (private struct) | view:3268 | plan:3460, 3481 |
| `Folds.roll` (private field) | view:3269 | view:3294; plan:3461, 3482 |
| `Folds.dc` (private field) | view:3270 | view:3295; plan:3462, 3483 |
| `Combatant.placement` (private field) | mod.rs:208 | mod.rs:254; start:2520; entry:2809, 2879 |
| `Combatant.initiative` (private field) | mod.rs:209 | mod.rs:259; start:2521; entry:2755; rounds:4329, 4394 |
| `Combatant.attributes` (private field) | mod.rs:210 | mod.rs:264; start:2522; entry:2811; plan:3444, 3450 |
| `Combatant.health` (private field) | mod.rs:211 | mod.rs:269; start:2523; entry:2813; plan:3443, 3449; resolve:4178, 4179 |
| `Combatant.max_health` (private field) | mod.rs:212 | mod.rs:274; start:2524; entry:2814 |
| `Combatant.dead` (private field) | mod.rs:213 | mod.rs:279; definition:359, 628; start:2525; entry:2759, 3006; plan:3658, 3686, 3726, 3729; resolve:3999, 4043, 4180; rounds:4315, 4328, 4393, 4499, 4716, 4754, 4768 |
| `Combatant.action_pool` (private field) | mod.rs:214 | mod.rs:284; start:2526, 2572; entry:2760, 2806; view:3039, 3040, 3053, 3054; resolve:4251, 4252; rounds:4316, 4345, 4453, 4539, 4568; tests:4863, 4874, 4876, 4891, 5005 |
| `Combatant.extra_pools` (private field) | mod.rs:217 | mod.rs:289; start:2527, 2573; entry:2761, 2805, 2807; view:3043, 3057; resolve:4255; rounds:4317, 4346, 4454, 4539, 4569; tests:4864, 4878, 4891, 5006 |
| `Combatant.attached` (private field) | mod.rs:220 | mod.rs:294; start:2528; entry:2762, 2791; view:3285, 3324; resolve:4286, 4292, 4296; rounds:4323, 4575 |
| `Combatant.order` (private field) | mod.rs:223 | mod.rs:299; start:2529; entry:2763; resolve:3992, 4026; rounds:4616, 4719, 4737, 4763, 4780 |
| `Combatant.tags` (private field) | mod.rs:227 | mod.rs:304; start:2530; entry:2764, 2802; view:3321 |
| `Combatant.fixed` (private field) | mod.rs:231 | mod.rs:309; start:2531; entry:2765, 2812 |
| `Combatant.entered` (private field) | mod.rs:235 | mod.rs:314; start:2532; entry:2766, 2781 |
| `Combatant.faction` (private field) | mod.rs:239 | mod.rs:319; definition:330, 360; start:2533; entry:2767, 2818 |

`Combatant` is the only type with private fields (`208-239`); keeping the struct in `combat/mod.rs` keeps all of its private fields visible to child modules without any visibility change (child modules are descendants of `combat`). `EffectDefinitionRepr` (`716-727`), `CombatDefinitionRepr` (`806-838`), `MemberSeat` (`2646-2659`), and `Source` (`2599-2607`) do not cross children in the item map; `Folds` (`3266-3271`) crosses `view`/`plan` and would need `pub(super)` on the struct and its two fields or must stay in `mod.rs`. Private fns/consts crossing children need `pub(super)` (or relocation to `mod.rs`); `is_turn_based` (`108`), `is_false` (`112`), and `lifecycle_is_default` (`939`) are additionally referenced by name in `#[serde(skip_serializing_if = "...")]` attributes at `985`, `234`, and `994`.

## 6. Outside references

Tests in `crates/crpg-sim/tests/` that name `src/combat.rs` or the file's tests:

```text
crates/crpg-sim/tests/combat.rs:1521: #[test]
crates/crpg-sim/tests/combat.rs:1522: fn production_holds_no_ruleset_knowledge() {
crates/crpg-sim/tests/combat.rs:1544:         "src/combat.rs",
crates/crpg-sim/tests/combat.rs:1547:         "src/world.rs",
crates/crpg-sim/tests/combat.rs:1548:         "src/event.rs",
crates/crpg-sim/tests/combat.rs:1549:         "src/lib.rs",
crates/crpg-sim/tests/combat.rs:1550:         let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
crates/crpg-sim/tests/combat.rs:1551:         let text = std::fs::read_to_string(&path).expect("production source reads");
crates/crpg-sim/tests/combat_multi.rs:1246: fn production_path_stays_generic() {
crates/crpg-sim/tests/combat_multi.rs:1261:     for file in ["src/combat.rs", "src/world.rs", "src/lib.rs"] {
crates/crpg-sim/tests/combat_multi.rs:1263:         let text = std::fs::read_to_string(&path).expect("production source reads");
crates/crpg-sim/tests/surface_draws.rs:188:         // crate-private plan test in `combat.rs`.
crates/crpg-sim/tests/surface_persistence.rs:150: /// `src/combat.rs`.)
crates/crpg-sim/tests/surface_tags.rs:6: //! grants) is pinned by the crate-private test in `combat.rs`.
```

`crates/crpg-ai/src/route.rs` comment:

```text
crates/crpg-ai/src/route.rs:61: /// Exactly `crates/crpg-sim/src/combat.rs`'s range-stage choice, shared by
```

`tools/lint/*`: a grep for `combat.rs` in `tools/lint/` returns no matches; the determinism and dependency lints do not key on this filename (see section 7). `tools/agents/bakeoff/` and `tools/tests/test_bakeoff.py` name a bakeoff fixture template `src/combat.rs` (`tools/agents/bakeoff/README.md:54-55`, `tools/agents/bakeoff/bakeoff.py:394,454`, `tools/agents/bakeoff/fixtures/review-planted/fixture.json:3,11`, `tools/agents/bakeoff/fixtures/review-t019/fixture.json:3,11`, `tools/tests/test_bakeoff.py:235-236,241,304,337`); those are not the sim source path.

`crates/crpg-sim/AGENTS.md`:

```text
crates/crpg-sim/AGENTS.md:420:   `combat.rs` (`clock_stage`, `execution_stage`) and `tick.rs` merely calls it.
crates/crpg-sim/AGENTS.md:472: As-built (primary part): `combat.rs` reads `pools.first().expect(...)`
crates/crpg-sim/AGENTS.md:475: `support/mod.rs` fixtures use the exact current wire; `tests/combat.rs`
crates/crpg-sim/AGENTS.md:511: As-built: `combat.rs` carries the generalized definition/adapter/controller
crates/crpg-sim/AGENTS.md:520: (`crpg-testkit/tests/support/combat.rs`, `crpg-cli/src/combat_apply.rs`:
crates/crpg-sim/AGENTS.md:648: - Public additions: `TurnMovement { measure, pool, step_cost }` (and `CombatDefinition.movement: Option<TurnMovement>`), `MoveOutcome { actor, cost, from, to }`, `route_cost`, `validate_move`, `perform_move`, `HistoryWorld::perform_move`, `HistoryEvent::Moved { entity, points }`; `HISTORY_VERSION` is now 3. `pool_balance` and `spend_pool` (`combat.rs`) are crate-private.
crates/crpg-sim/AGENTS.md:675: - Public addition (T143c): `preview_action(world, actor, ability, target, &PreviewRules) -> Result<ActionPreview, PreviewError>` in `src/preview/mod.rs`, with `PreviewScope` (`Actionable` is `validate_action`; `Planning` skips only the turn and affordability stages), `PreviewRules { scope, max_cost }` and `PreviewRules::from_wire` (absent or `never` is `None`), `ActionPreview`, `OutcomeOdds`, `PreviewPart`, `PreviewError` and `MAX_PREVIEW_COST`. In `combat.rs`, `admit` and `Admission` are crate-private; `ActionPlan`, `action_plan` and `ability_entry` are `pub(crate)` and nothing else changed.
```

`docs/architecture/crpg-sim.md`:

```text
docs/architecture/crpg-sim.md:416: - **Transitions stop movers (T036b, W3).** The crate-private `stop(world, entity)` clears a route, rewrites the mirror with zero velocity and returns the tag; it is the one way W3 clears routes. It has three call sites, all in `combat.rs`: a turn-based start (on every combatant after publication, so entering participants and members lose their routes; an RT start stops nobody), `join_encounter` into a turn-based encounter (on the joiner; an RT join stops nobody), and `switch_to_turn_based` (on every combatant, dead or alive, before the TB round start, so on the switching tick stage 2 clears the routes and stage 4 moves nobody of the encounter). TB-to-RT, `leave_encounter` and `end_encounter` stop nobody; a non-participant is never stopped.
docs/architecture/crpg-sim.md:434: - **Policy and scope** (T143c). The ruleset owns the policy through `Ruleset.preview`; the sim receives it as `PreviewRules { scope, max_cost }` from `PreviewRules::from_wire` (`None` for absent or `never`) and carries no new hashed state. `PreviewScope::Actionable` runs `validate_action` exactly. `Planning` runs the same admission with two stages skipped: the turn stage, replaced by the terminal gate (fewer than two alive is `OutOfTurn` with no active) in both modes, and affordability. Unknown ability, self-target, the stat evaluation stage and range still run, in their order. The single source is `admit(world, action, Admission)` in `combat.rs`; `validate_action` is `admit(.., Execute)`.
```

ADR-0039 row S1 and other sim-combat path mentions in `docs/adr/`:

```text
docs/adr/0029-kernel-range-and-time-model.md:34:   (`crpg-sim/src/combat.rs:231`, `:239`) and a defence that is either roll-under
docs/adr/0029-kernel-range-and-time-model.md:36:   attribute is **not** added in the target-stat case (`combat.rs:1851-1900`);
docs/adr/0029-kernel-range-and-time-model.md:38:   (`combat.rs:173-177`, `1464`); combatants carry no tags; initiative is an
docs/adr/0029-kernel-range-and-time-model.md:40:   fewer than two combatants are alive, with no sides (`combat.rs:2029-2036`).
docs/adr/0029-kernel-range-and-time-model.md:50:   (`combat.rs:1409`, `2172`, `2201`, `2247`). `OnTick` and `OnRest` pools
docs/adr/0029-kernel-range-and-time-model.md:554: combatants are alive (`crates/crpg-sim/src/combat.rs:3885-3898`; the same
docs/adr/0029-kernel-range-and-time-model.md:641: - 2026-10-21 (UTC) · opencode/deepseek-v4.1-flash-free + T108-adr-fix · Corrected the two combat.rs citations, moved the hashed-World rule to ADR-0013 Decision 1, and marked the pool setter S-set because a new ResourcePool field reaches World.
docs/adr/0033-godot-bridge.md:35:    `crpg_sim::legal_actions` needs a `&World` (`crates/crpg-sim/src/combat.rs:3177`)
docs/adr/0036-movement-and-navigation.md:39:   invents actions"). `CombatAction` is `Copy` (`combat.rs:911`).
docs/adr/0039-crpg-range-and-scope.md:68:     (`crates/crpg-sim/src/combat.rs:323-325`), but `Faction.relations` is
docs/adr/0039-crpg-range-and-scope.md:81:     "Refresh"; `crates/crpg-sim/src/combat.rs:1456`); there is no rest.
docs/adr/0039-crpg-range-and-scope.md:585: `CombatAction` (`crpg-sim/src/combat.rs:1069`), `IntentBody`
docs/adr/0039-crpg-range-and-scope.md:1189:   (`Side`, `crpg-sim/src/combat.rs:244-249`, unchanged);
docs/adr/0039-crpg-range-and-scope.md:1198: - `crpg-sim`'s `opposed` (`combat.rs:339-347`, today `side_a != side_b`) and
docs/adr/0039-crpg-range-and-scope.md:1248:   the sim refuses at start, `combat.rs:1179`) as positioned errors. These
docs/adr/0039-crpg-range-and-scope.md:1338: - [eff] round-only effects (`combat.rs:360-361`).
docs/adr/0039-crpg-range-and-scope.md:1428: | 6.2 | Percentile chance to hit | 1 | S | G | G | -- | S | G | -- | Fallout (S17). Roll-under skill works; "skill minus target defence" needs a target stat in the roll (ADR-0029 K6; `DefenseWire` adds actor-side stats only, `combat.rs:233-255`) |
docs/adr/0039-crpg-range-and-scope.md:1567: | A.4 | Conditions that read tags | 1A | S | G | G | -- | G | G | -- | ADR-0029 K6 d20 "conditions"; row 6.10. Tags are projected and unread (`crpg-sim.md:254`); no `crpg-data` shape carries a condition (`combat.rs:317-335`), although `crpg-rules` has `ConditionExpr` (R3 C1; F2) |
docs/adr/0039-crpg-range-and-scope.md:1786: | S0b | **Sim content scans walk directories** (R5 F3): the ruleset-content scans in `tests/combat.rs:1544` and `tests/combat_multi.rs:1261` and the T8 guard in `src/history/tests.rs:1046` read directories, not single files, keeping their counts. Tests only | C | `crpg-sim` (tests) | -- (makes S1 safe) | Acceptance |
docs/adr/0039-crpg-range-and-scope.md:1791: | S1 | **Sim combat split** (R5 F2, §1.3): `combat.rs` (5,612 lines) into `combat/` children (`definition`, `error`, `convert`, `start`, `entry`, `view`, `plan`, `resolve`, `rounds`, `tests`); types with private fields stay in `combat/mod.rs`; public paths unchanged through the `lib.rs` re-exports; the `#[path]` include and the `lib.rs:17` comment updated; a file map | C | `crpg-sim` | -- (F0a, F0b and F0c-1 all edit this file) | S0b |
```

Review documents in `docs/reviews/` that name the sim file (R5 text quoted verbatim; the remaining sim-file matches are listed as file:line citations below):

```text
docs/reviews/architecture-2026-12/R5-code-structure.md:37: | F2 | high | `crpg-sim/src/combat.rs` is 5,612 lines with a 946-line function; no F0 row splits it, and F0a, F0b and F0c all edit it |
docs/reviews/architecture-2026-12/R5-code-structure.md:61: | `crpg-sim/src/combat.rs` | 5,612 | 775 (`:4837`) | F2 |
docs/reviews/architecture-2026-12/R5-code-structure.md:203: ### 1.3 `crates/crpg-sim/src/combat.rs` (5,612 lines, 217 KB production)
docs/reviews/architecture-2026-12/R5-code-structure.md:321: private: `combat.rs:4630` `rt_running`. The "due" filter is written twice with
docs/reviews/architecture-2026-12/R5-code-structure.md:323: `u64::try_from(key.0).map_or(true, |k| k <= elapsed)` (`combat.rs:4704`), the
docs/reviews/architecture-2026-12/R5-code-structure.md:422: | `pool_balance` | `crpg-sim/src/combat.rs:3038`, `crpg-ai/src/mvp.rs:320` | AI re-reads sim state through accessors; low |
docs/reviews/architecture-2026-12/R5-code-structure.md:491: - `crpg-sim/tests/combat.rs:1544` and `combat_multi.rs:1261` read
docs/reviews/architecture-2026-12/R5-code-structure.md:492:   `src/combat.rs`, `world.rs`, `event.rs`, `lib.rs` by path and assert no
docs/reviews/architecture-2026-12/R5-code-structure.md:494:   appears. If `combat.rs` becomes `combat/mod.rs` the `read_to_string(...)
docs/reviews/architecture-2026-12/R5-code-structure.md:530:   sections). `crpg-sim/AGENTS.md` mentions `combat.rs` seven times with no map.
docs/reviews/architecture-2026-12/R5-code-structure.md:576: them the first `crpg-sim` F0 task reads 217 KB of `combat.rs` plus 97 KB of
docs/reviews/architecture-2026-12/R5-code-structure.md:586: - Sim F0 tasks: `combat.rs` 54k to 8-12k per module touched; `history.rs`
```

Other `docs/reviews/` and `docs/design/` mentions of the sim file (same grep; file:line):

```text
docs/reviews/architecture-2026-12/00-external-review-evaluation.md:43: `crpg-sim/src/combat.rs:1069` `CombatAction { UseAbility, EndTurn, Stop }`
docs/reviews/architecture-2026-12/00-external-review-evaluation.md:52: `crpg-sim/src/combat.rs` 5,612; ...
docs/reviews/architecture-2026-12/ADR-0039-A-review.md:424: **F-23 (low) AT7 may already pass (A1.1; ADR:1329).** `crpg-sim/src/combat.rs`
docs/reviews/architecture-2026-12/R2-extension-trace.md:88: | Sim action | ... | `crpg-sim/src/combat.rs:1069-1089`, `:1119`, `:3635-3645`, `:3981-3992` |
docs/reviews/architecture-2026-12/R2-extension-trace.md:122,125,138,160,161,162,163,166,196,197,262,267,418,425: sim `combat.rs` line citations (e.g. `combat.rs:4568-4570`, `:1452-1456`, `:2750-2796`, `:193-199`, `:3275-3306`, `:2000-2010`, `:3253`, `:4090-4170`, `:3396-3590`, `:208`, `:3396-3590`; R2:425 `crpg-sim/src/view.rs`, called from `combat.rs`)
docs/reviews/architecture-2026-12/R3-data-family-coverage.md:71,76,78,80,81,93,97,99,100,101,103,104,105,114,194,202,206,216,219,237: sim `combat.rs` line citations (e.g. `combat.rs:1484-1535`, `:323-325`, `:370-420`, `:1916-1920`, `:2248-2281`, `:1490-1535`, `:2572,4316,4545`, `:1452-1459`, `:2280-2290`, `:1930-2175`, `:2043-2209`, `:317-335`, `:1779`, `:1179`, `:360-361`)
docs/reviews/architecture-2026-12/R4-trust-boundaries.md:192: `crpg-sim/src/combat.rs:54`, `:1676`
docs/reviews/architecture-2026-12/R4-trust-boundaries.md:208: (`MAX_COMBATANTS` and the other `MAX_` limits of `combat.rs`)
docs/reviews/audit-2026-10-16/findings.md:13: | 7 | high | crpg-sim · assumptions | doc-mismatch | `crates/crpg-sim/src/combat.rs:2046` | ... |
docs/reviews/audit-2026-10-16/README.md:29: | D1 | crpg-sim | `src/combat.rs:2020-2057` | ... |
docs/reviews/REMEDIATION_PLAN_2026-09-27.md:468: ... one approved test-only alignment in `tests/combat.rs` ...
```

Historical `docs/design/T139/draft-beam.md` (`:18,33,34,35,53,107,350`) and `docs/design/T139/draft-muse.md` (`:10,41,48,60,82,138,147,186,287,288,296,305,311,326,328,340`) cite sim `combat.rs` line numbers; `docs/design/T139/draft-beam.md:53` reads `// crates/crpg-sim/src/combat.rs (or a new creature.rs module)`. The non-sim docs matches (`docs/architecture/crpg-cli.md:350`, `docs/architecture/crpg-data.md:228,435`, `docs/architecture/crpg-testkit.md:121,175`, and `docs/agents/bakeoff-2026-10-16/harness/bake.py:11`, `score.py:72`) name other crates'/fixtures' `combat.rs`, not the sim source.

## 7. Risks

- **File-path content scans (F3, T175):** `crates/crpg-sim/tests/combat.rs:1544` and `crates/crpg-sim/tests/combat_multi.rs:1261` read `src/combat.rs` by path with `std::fs::read_to_string` (`combat.rs:1550-1551`, `combat_multi.rs:1263`). If `combat.rs` becomes `combat/mod.rs`, those reads fail; if `combat.rs` remains plus children are added, the scans cover only the parent and miss children. ADR-0039 row S0b (`docs/adr/0039-crpg-range-and-scope.md:1786`) is the prerequisite directory-walk task; current tree still has the single-file scans. The other three test mentions (`surface_draws.rs:188`, `surface_persistence.rs:150`, `surface_tags.rs:6`) are comments only.
- **`#[path]` / test-module layout:** `combat.rs:4838` `#[path = "../tests/support/mod.rs"]` is relative to `src/combat.rs`; after moving to `src/combat/tests.rs` the path must be `"../../tests/support/mod.rs"` (R5 §1.3). The four inline test modules (`4842-5612`) each currently use `use super::*` (`4849`, `5047`, `5216`, `5433`) against `combat`; nested inside `combat/tests.rs`, `super` is `tests`. Their module paths change from `combat::<module>::<test>` to `combat::tests::...`; leaf test names are unchanged. `support` also carries `#[allow(dead_code, clippy::duplicate_mod)]` (`4839`), which is needed for the duplicate include of the same support file from `history/tests.rs:13`.
- **Macros / includes:** `combat.rs` defines no `macro_rules!` and contains no `include_str!`/`include_bytes!`/`include!`; only standard macros (`panic!`, `assert!`, `matches!`, `vec!`, etc.) are used. `tests/support/mod.rs` also has no `include!`/`include_str!`/`macro_rules!`.
- **`cfg` attributes:** exactly five `#[cfg(test)]` attributes in `combat.rs`: `4837` (support), `4844` (rt_refresh_tests), `5044` (surface_tests), `5209` (draw_tests), `5425` (join_leave_facts_tests). There are no `cfg(target_os)` or other `cfg(...)` attributes. `#[path]` at `4838` and `#[allow(dead_code, clippy::duplicate_mod)]` at `4839` are the only other non-derive attributes on test modules. `lib.rs:19-20` has `#[cfg(test)] extern crate self as crpg_sim;` and `lib.rs:17-18` is the T097 comment about the `#[path]` fixture include.
- **Doc links that resolve by module path:** unqualified intra-doc links `[...]` appear in module/item docs at these lines (all in `combat.rs`): `3` ([`start_encounter`]), `5` ([`perform_action`]), `7` ([`World`](crate::World)), `11` ([`Timeline`](crate::Timeline)), `12` ([`end_turn`](crate::end_turn)), `13` ([`EntityId`](crpg_core::EntityId)), `57` ([`legal_actions`]), `85` ([`InitiativeKey`]), `203` ([`ComponentStore`](crate::ComponentStore)), `694` (doc code with `[` text), `1036` ([`end_encounter`]), `1040` ([`Died`](crate::SimEvent::Died)), `1216` ([`MAX_COMBATANTS`]), `1218` ([`MAX_COMBAT_STATS`]), `1407` ([`resolve_use`]), `1588` ([`start_encounter`]), `1605` ([`start_encounter`]), `1616` ([`start_encounter_tracked`]), `1628` ([`start_encounter_in_mode`]), `1630` ([`Entrant`]), `1634` ([`start_encounter_in_mode`]), `1651` ([`start_encounter_with_members`]), `2833` ([`Combatant`]), `2972` ([`validate_action`]), `2984` ([`leave_encounter`]), `3595-3596` ([`perform_action`], [`legal_actions`]), `3616` ([`admit`], [`Admission::Execute`]), `3630` ([`validate_action`]), `3840` ([`legal_actions`]), `3846` ([`MAX_LEGAL_ACTIONS`]), `3879` ([`LegalActionsError::Actor`]), `3882` ([`validate_action`]), `3893` ([`MAX_LEGAL_ACTIONS`]), `3956` ([`COMBAT_ROLL_STREAM`], [`COMBAT_ROLL_TAG`]), `3966` ([`tick`](crate::tick)), `3977` ([`perform_action`]), `4084` ([`perform_action_tracked`]), `4306` ([`advance_tracked`]), `4494` ([`EntityId`]), `4528` ([`EntityId`]), `4552` ([`EntityId`]), `4645` ([`RT_CLOCK_MAX`]), `4686` ([`validate_action`], [`resolve_use`]). Moving items to child modules changes resolution scope unless links use `super::`/`crate::` or the named items are re-exported/imported in the child; `#![warn(missing_docs)]` is at `lib.rs:2`.
- **Serde path-name attributes:** `#[serde(..., skip_serializing_if = "...")]` names functions by string path (`is_turn_based` at `985`, `is_false` at `234`, `508`, `964`, `971`, `is_suspend` at `967`, `lifecycle_is_default` at `994`); their resolution follows the owning struct's module scope and visibility, so moving a helper out of `mod.rs`/`definition` needs the cross-child fixes in section 5.
- **Determinism and dependency lints do not key on `combat.rs`:** `tools/lint/determinism.py:67` lists `crpg-sim` in `CRATES`; line `292` scans `base.rglob("*.rs")`, so any new `src/combat/*.rs` is scanned automatically; line `275` selects `no-f64-crates` for crate `crpg-sim` (no filename rules). `tools/lint/deps.py:282-283` checks crate roots `src/lib.rs`, `src/main.rs`, `src/bin/*.rs` for `#![forbid(unsafe_code)]`; `lib.rs:1` carries it, and child files do not need their own attribute. No lint rule or lint test names `combat.rs`.
- **Public/crate path surface:** `lib.rs:38-48` re-exports the public combat names; separate in-crate callers use `crate::combat::...` for public and `pub(crate)` items (see section 3), so `combat/mod.rs` must re-export all moved public and `pub(crate)` items (25 top-level `pub(crate)` items plus 9 `pub(crate)` `ActionPlan` fields = 34 `pub(crate)` occurrences in the file) to keep those paths compiling. R5's "34 `pub(crate)` items stay" matches the current count.
- **Other module-path names:** no local macro definitions; `CombatError`/`LegalActionsError` `Display` text is static strings (`"<Code> at combat/..."`), not `module_path!`/`file!`/`type_name!`; grep finds no `module_path!`, `file!`, or `type_name!` in `combat.rs`. Test names are cited in docs by leaf and path (`R5 §7` notes path changes); no golden hashes `type_name`/`module_path!`/`file!` (R5 §1.2).

## Agent log

- 2026-12-18 (UTC) · opencode-go/deepseek-v4.1-flash + T180-facts · Recorded the current combat.rs item map, lib.rs declarations/re-exports, `#[path]` include, inline test modules and private rev 6 references for the S1 sim combat split contract.
