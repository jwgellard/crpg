# crpg-sim — architecture

One loaded area's simulation state: the authoritative world the server owns.

**State:** the skeleton (T007), the loop and the instrument (T008a), and
authoritative headless combat (T016b): `Combatant` / `CombatState` /
`CombatDefinition` world-owned encounter state, the `start_encounter` /
`perform_action` controller over the timeline container, and the `Died`
vocabulary. Systems beyond the timeline step and combat, movement and
further components are planned, each with its owning task named in the
module docs.

Decisions: [ADR-0006](../adr/0006-crpg-core-primitives.md),
[ADR-0007](../adr/0007-reserved-arena-generation.md),
[ADR-0008](../adr/0008-event-ownership.md),
[ADR-0009](../adr/0009-determinism-scope.md),
[ADR-0013](../adr/0013-combat-simulation-state.md),
[ADR-0014](../adr/0014-combat-encounter-release.md),
[ADR-0016](../adr/0016-sim-multi-ability-pools-effects-turns.md) and
[ADR-0017](../adr/0017-opt-in-authoritative-history.md).
Working contract: [`crates/crpg-sim/AGENTS.md`](../../crates/crpg-sim/AGENTS.md).

---

## Position

`crpg-sim` sits above `crpg-core`, `crpg-data` and `crpg-rules`: it may reach
all three, and everything live — `crpg-net`, `crpg-script`, `crpg-persist`,
the server — reaches it. Since T016b it uses all three edges: data for the
authored combat vocabulary it adapts read-only, rules for the resolution
kernel it calls read-only.

Two structural facts follow from the position. First, **the tick order that
will live here is serialise-one-agent-at-a-time territory** (spec §15.2):
changing tick order changes behaviour globally, so T008's loop gets one
author at a time and human review. Second, the crate is the meeting point of
three vocabularies that must not collapse into one: the generic event
substrate (core), the campaign content types (data) and the rules kernel
(rules). ADR-0008's split — mechanism down, vocabulary up — is what keeps
`World` from becoming the crate everything is stuffed into.

## Modules

- **`world` — `World`, `EntityMeta`.** The skeleton: entity arena plus one
  store, timeline, event queue, RNG and tick. Spawn/despawn/query plus the
  T008a advance; `EntityMeta` is a reserved placeholder (braced, for the
  serde reason the module doc states). Deserialization validates the
  no-dangling shape before a `World` is built, extended by the T016e combat
  coherence check (roll tag, definition declarations, health/dead/maximum
  agreement, pool/attribute/placement identity, active-head scheduling);
  despawning the last combatant releases the encounter while retaining
  interners, events, RNG, and tick.
- **`store` — `ComponentStore<T>`.** One dense `IndexMap`-backed store per
  component type. Dumb by design: no liveness checks, insertion-order
  iteration, pair-list serde. The no-dangling invariant is `World`'s job.
- **`timeline` — `Timeline`, `InitiativeKey`.** The container only:
  `BTreeMap<(key, id)>` with replace-on-insert and O(n) removal. Advance
  policy is T008a's (`tick` preserves standing order; `end_turn` pops).
  Loading rejects duplicate entities; `From<Vec<_>>` keeps the last entry.
- **`transform` — `Transform`.** `f32` position and velocity, the only
  floating point in the crate (E006-A). No rotation until movement needs it.
- **`event` — `SimEvent`.** `Spawned` / `Despawned` plus combat's `Died`
  (core-closed `entity`, emitted exactly once on the positive-to-zero
  health transition). Grows as systems arrive, one variant per
  consumer-backed vocabulary decision.
- **`tick` — `tick`, `end_turn`, `run_systems`.** The fixed-step loop and
  both advance primitives. Order is spec §10, handwritten; today one system.
- **`combat` — `Combatant`, `CombatState`, `CombatDefinition`,
  `start_encounter`, `perform_action`, `end_encounter`.** The authoritative encounter
  controller. The data-to-runtime adapter converts validated authored
  records (checked whole-number fixed-to-int stats, parsed dice, built
  outcome tables, cost/pool conversion) all-or-nothing; the controller
  resolves through the rules kernel over the world-owned RNG stream,
  spends costs, applies saturating nonnegative damage, emits `Died` once,
  and advances turns (next head, round rollover, terminal) while the
  timeline stays a container and `end_turn` stays pop-only. `end_encounter`
  releases any active encounter with a retained per-participant summary:
  scheduling and components stripped, entities live, no events emitted.
  Despawn of the active combatant advances or terminates through the same
  shared rule; second encounters reuse content with fresh runtime ids. Stat
  references persist as symbolic strings; the issuing interner is
  world-owned and persists as its ordered string list.
- **`hash` — `state_hash`.** BLAKE3 over canonical JSON, queue bytes
  included, exclusions none (governed list per ADR-0009, starting empty).
  Non-finite floats are rejected up front because JSON would collapse them
  to `null`.
- **`history` — `HistoryWorld`, `HistoryEvent`, `history_hash`.** The opt-in
  authoritative journal (T020, ADR-0017): one privately owned `World` plus
  its bounded single-consumer journal of adjacent-tagged history envelopes.
  Typed transactional mutations stage a full clone, reuse the combat
  controller on staged state, drain and translate the staged legacy queue
  exactly once, attach branch-observed turn/terminal facts, validate the
  journal in pinned order, and publish only on success — gameplay errors
  first, rejection committing nothing. Reads page at most 256 envelopes
  with stale/future cursors and inert semantics; acknowledgements retire
  the contiguous prefix monotonically and idempotently. `history_hash`
  covers the complete canonical wrapper with no exclusions; the legacy
  path — `SimEvent`, free functions, bytes, hashes — is untouched.
- **`continuation` — `ScriptContinuation`, `OpenDialogue`, `QuestProgress`, `ContinuationError`.** The persisted script, dialogue and quest state (T052) and the stage-2 wait countdown; see "Script, dialogue and quest state (T052)".

### The combat module (S1)

`src/combat/` splits the former `combat.rs` into `mod.rs` and eleven children (T180, ADR-0039 row S1). The module map:

| File | Holds |
|---|---|
| `mod.rs` | Module doc and its own imports (`serde`, `Fx16_16`, `Ulid`, `ResourcePool`), the child `mod` lines and glob re-exports, `Combatant` with its `impl`, and `Folds` |
| `definition.rs` | Authored and runtime definitions: constants, time policy, formulas, abilities, effects, the combat definition with its wire forms, state and outcome types |
| `error.rs` | `CombatError` and `LegalActionsError` with their `Display` and `Error` impls |
| `convert.rs` | Wire-to-runtime conversion: outcome and policy maps, refresh and stat reading, formula conversion |
| `start.rs` | Starting an encounter: the `start_encounter` family and the checks only starting uses, including `start_encounter_with_members_tracked` |
| `entry.rs` | Joining and leaving a running encounter |
| `view.rs` | Ability and pool helpers and `entity_view`, the one function building an entity's rules view (base stats, tag projection, effect modifiers) |
| `plan.rs` | Action planning, admission and the legal-action query |
| `resolve.rs` | Performing one action: costs, damage, effects and the tracked variant |
| `rounds.rs` | Round and turn rollover, mode switches, the clock and execution stages, ending an encounter |
| `rules_view.rs` | `record_view`, `RulesView` and `RulesViewError`: the rules view of one creature record outside an encounter |
| `tests.rs` | Crate-private unit tests and the shared fixtures they include by path |

Three rules keep the split mechanical:

- **Private-field types stay in `mod.rs`.** A type whose private fields a sibling reads (`Combatant`, `Folds`) lives in `mod.rs`; a child sees its parent's private items and fields, so nothing in `mod.rs` widens.
- **Only `pub(super)` widens.** An item another child uses widens with `pub(super)` only, never `pub(crate)`; public items keep their visibility and crate-private items stay crate-private. Each child starts with its `//!` header, a blank line and explicit `use` statements naming the defining module (external crates by crate path, other crate modules by `crate::…`, a sibling by `super::<child>::Name`, `Combatant` and `Folds` by `super::`); only `mod.rs`'s `pub use self::…::*;` / `pub(crate) use self::…::*;` re-exports and test modules (`use super::*;`) glob, guarded by `tests/source_walk.rs::combat_production_imports_are_explicit`.
- **A new file is a `mod` line and a glob line.** Add a file under `src/combat/` with its `mod` declaration and its re-export line in `mod.rs`; this table is the only copy of the map.

## Rules view of a record (T181, ADR-0039 A1.8)

One entity's rules view has three parts: base stats (current health and each base `Int` attribute), a tag projection (the entity's own tags and then each active effect's grants, as scratch handles) and effect modifiers (each active effect's kept `Stat`/`Roll`/`Dc` modifiers, effect order then authored order). Every view goes through `entity_view` in `view.rs`; there is no second assembly.

Two sources feed it (`ViewSource`): a combatant's (its health, attributes and tags, plus the effect of each attachment with `expires_round > round` that the definition lists, in attachment order) and a record's (`ViewSource::record`: the record's health, attributes and tags, no active effects; suspended attachments are paused and ignored, Reading 7). A record therefore has no modifiers until F3 adds record sources. The record view takes the caller's ruleset (Reading 6): `World` holds no ruleset store, so `record_view` refuses a record whose ruleset id or attribute names in order differ, and takes the derived list from the caller's ruleset. Its pipeline is `int_definitions` with the bonus-stat policy always present (Reading 8). The view clones `world.interners()` and interns every name, tag and the roll tag into the scratch clone only; nothing in it reaches the world (Reading 13). The action plan's handover from `base_block`/`combatant_tags`/`view_modifiers` to `entity_view` is byte-preserving for scratch handles: the stat and tag tables are separate, every stat name is already interned by `int_definitions`, and tags stay actor-first (Reading 3). `RulesView::int` answers the health stat, each attribute and each derived `Int` stat by name; `RulesView::has_tag` reads the projection.

A check (`roll_check`, `RecordCheck`, `CheckError`) resolves dice plus bonus stats against a difficulty for one record through `crpg-rules`' `resolve` on the named stream `CHECK_ROLL_STREAM` (`"check.roll"`), never `COMBAT_ROLL_STREAM` (Reading 12; the stream name is a durable id once saves and replays carry it). Bonus stats become synthetic `Roll` modifiers from `bonus_modifiers`, the view is the resolution context, and `Against::Dc` uses the record's own entity. Only the `check.roll` entry of `World.rng`'s stream map is created and advanced; every other stream, the interners, events and combat state stay unchanged, and a refusal leaves the world byte-identical with no stream created.

## Operations (T182, ADR-0039 A1.1–A1.6)

An `Operation` is a namespaced id (`<namespace>.<name>`, A1.1), an actor, an optional target and typed arguments. One `OperationRegistry` holds the engine's built-ins and a game's declared operations, is built once with `OperationRegistry::new(bundle, signatures, handlers)` and never changed. It is passed by reference to each call and held by neither `World` nor `HistoryWorld`, so neither shape nor hash changes (Reading 13). T182b ships the vocabulary and A1.3 steps 1–2; T182c adds staged apply (steps 4–7, below); T182d adds the combat built-ins (below); `rest.take` (T182e) extends it. Steps 3 (authority) and 8 (publication) are the host's (F0e).

**The registry** owns one `crpg_data::ActionSignatureStore` built from the caller's bundle id and signatures, plus a map from id to `OperationHandler` (target rule, declared `StoreSet`, a `precondition` on the live world and a `run` on the staged clone; function pointers, Reading 5). `crpg_script::ActionBindings` is not reused because `crpg-sim` has no `crpg-script` edge; the registry copies its fail-closed shape (Reading 4). `new` refuses a bad set with one typed `RegistryError` per fault, first failure in this order: too many operations, an id outside the grammar, an engine-namespace id (`crpg_data::ENGINE_NAMESPACES`), a duplicate id, a handler without a signature, a signature without a handler, then the signature store's own error. Within one fault the lexically first id is reported, signatures before handlers. `identity`, `signature` and `ids` (lexical, built-ins included) read the store.

**Steps 1–2** are `admit`, read-only, first failure wins: the id grammar (`is_operation_id`, before any lookup because `validate_call` accepts any id of 1–128 bytes, Reading 3); a registered handler; the call written by the store's `write_call` under the store's own identity (`Arguments`); the call text within `MAX_OPERATION_CALL_BYTES` (`CallTooLarge`, the bound `HistoryEvent::Operation` keeps); then the target rule (`Target`). `OperationRefusal::step` names the A1.3 step (1, 2, 4, 5, 6 or 7); `apply_operation` re-runs steps 1–2 with the same answer.

**Stores and scopes** (Reading 7; T184a): `Store` is one entry per `World` field except the drained event queue, in field order, then one per `CampaignState` field (`CampaignVariables` today, held by `CampaignState`); `scope` is Campaign for `Quests` and `CampaignVariables`, Encounter for `Timeline`, `Combatants` and `Combat`, Area for the rest. `StoreSet` is a 32-bit set of them (`const`-asserted to hold one bit per store of `Store::ALL`, a new store is a variant, its `ALL` slot, its scope and an arm in `World::store_differs`); the step-6 check compares only stores a handler did not declare. `OperationContext` holds the staged world and a unit budget (`MAX_OPERATION_UNITS`, Reading 6): `read` and `stage` each cost one unit and are refused as `Budget` without running their closure when none is left.

**Staged apply (T182c, A1.3 steps 4–7).** `HistoryWorld::apply_operation(&registry, &operation)` lives in `history/apply.rs` because it reads the wrapper's private world and calls `commit`. It runs `OperationRegistry::check` (steps 1–2, the same answer as `admit`, plus the handler and the canonical call text), then the handler's `precondition` on the live world (`Precondition`, outside the budget), then clones the world once and runs the handler's `run` through an `OperationContext` over that clone. Only `apply_operation` can build a context (`pub(crate)` `new`), so a handler reaches the staged clone and never the live world, and it cannot roll on the live RNG (Reading 15). The context starts at `MAX_OPERATION_UNITS` units; `read` and `stage` each take one, the first call with none left sets a sticky `exhausted` flag, runs nothing and returns `HandlerRefusal::Budget`, while `actor`, `target` and `units_left` are free. A run that never calls the context is not stopped (A1.2 Trust). Step 5 reports `Budget` whenever the flag is set, whatever the run returned (a run that swallows the refusal still fails), else `Run(refusal)`.

`stage` is trusted (Reading 16): it hands the staged `&mut World` to a closure and the context checks nothing. Step 6 does: `World::undeclared_change(&staged, declared)` compares each store of `Store::ALL`, in order, that the handler did not declare, by `==` on the one `World` field it names (the drained event queue is never compared) and returns the first difference as `NotAllowedChange { store }`. `World::script_only_change` stays `run_script`'s separate guard. Step 7 drains the staged event queue and commits `[Operation { id, actor, target, call }]` followed by each drained legacy event translated in drain order, so a consequence (a spawn, say) journals after the operation that caused it. `call` is the registry's canonical call text, never a `DataValue` tree or handler output; no text under `history/` encodes JSON (Reading 17). A commit refusal is `Commit(error)` and no `HistoryError` variant is added (Reading 18). Every refusal drops the staged clone, so the wrapper is byte-identical afterwards, RNG draws and entity allocation included; a committed operation leaves the wrapper at version 4. `Applied::Done` is the result of a handler operation; `Applied::Combat` is the combat built-ins' (below).

**Staged campaign state and the joint step 6 (T184c, ADR-0039 A2.3, AT26).** `HistoryWorld::apply_operation` is `check` plus `apply_checked(entry, call, operation, None)`; `apply_checked` (`pub(crate)`, in `history/apply.rs`) is steps 4–7 for an entry that passed steps 1–2, with an optional `&mut CampaignState`. In a campaign it clones the area world once and the state once, builds the context with `OperationContext::with_campaign` (so a handler can `read_campaign` and `stage_campaign`, one unit each, spent first, and refused as `Rule("campaign.absent")` when none is attached), and step 6 is one check in `Store::ALL` order: the first store the handler did not declare that differs in `World::store_differs` or `CampaignState::store_differs`. Because `CampaignVariables` is last, every existing handler's first refusal is today's. The staged state replaces the campaign's only after `commit` returned `Ok` (`commit` checks every limit before it writes), so any refusal at steps 4–7 drops both clones and leaves wrapper and state byte-identical. Combat entries never see the state. `Campaign::apply_operation(area, &registry, &operation)` runs steps 1–2 itself, refuses an unheld area as `Precondition(Rule("campaign.unknown_area"))`, then calls the area's `apply_checked` with the campaign's state and returns `CampaignApplied::Area(applied)` (`CampaignApplied::Travel` is `area.travel`'s, below). With an empty state an operation that touches no campaign store gives the bare wrapper's result, bytes and journal, and `campaign_hash` still equals that area's `history_hash`.

**Combat built-ins (T182d, Readings 8, 10, 11).** The three `CombatAction` variants are the engine's first operations: `combat.use_ability` (required `ability: ObjectRef`, target `Required`), `combat.end_turn` and `combat.stop` (no parameters, target `Forbidden`). `OperationRegistry::new` puts them first in the store and in its entries (`Entry::Combat(CombatVerb)`; a game's handler is `Entry::Handler`), counts them toward the operation limit and refuses a game id in `combat.` as `EngineNamespace`; `OperationRegistry::builtins()` is the registry of them alone. `CombatAction::to_operation` and the crate-private `CombatVerb::action` are the only bridge between the two shapes, and `CombatAction` keeps its three variants. A combat built-in runs no handler and no context: `HistoryWorld::apply_combat` (in `history/apply.rs`) is its steps 4–7. Step 4 is `validate_action` on the live world; step 5 is `perform_action_tracked` on one staged clone (it validates again on equal state, so every error and its precedence is today's; the second validation is the accepted cost); step 6 is `World::undeclared_change` against `COMBAT_CHANGES` (`Timeline`, `Rng`, `Combatants`, `Combat`, `Interners`); step 7 commits exactly the events `perform_action` always journaled (`ActionResolved`, the drained legacy events, then the transition), with **no `Operation` envelope**, so `history_hash`, the journal and every golden are unchanged and the host's per-command event caps still hold. `apply_combat` stops as `CombatStop::{Precondition, Run, Undeclared, Commit}`. `HistoryWorld::perform_action` is `apply_combat` with the stop mapped back (`Precondition` and `Run` to `HistoryError::Combat`, `Commit` to the history error, `Undeclared` a contract panic because `COMBAT_CHANGES` covers every store the tracked action writes), so every existing test and golden that calls it now enters through the operation path. `apply_operation` on a combat entry maps the same stops to `Precondition(HandlerRefusal::Combat(e))`, `Run(HandlerRefusal::Combat(e))`, `NotAllowedChange { store }`, `Commit(e)` and `Applied::Combat(outcome)`. The free `perform_action(&mut World, ..)`, `validate_action`, `legal_actions`, the real-time order execution in `tick` and `crpg-ai` are not operations and do not change.

**`rest.take` (T182e, Reading 14).** The first handler built-in: required `rest: ObjectRef`, target `Forbidden`, declared change set `Creatures` alone, so a run that touched any other store is refused at step 6. Step 4 (`rest_precondition`, live world, first failure wins) refuses `Rule("rest.in_encounter")` while `world.combat()` is `Some`, a finished but unreleased encounter included, then `Rule("rest.no_record")` when the actor holds no creature record; a dead record may rest. Step 5 (`rest_run`) calls `OperationContext::refresh_record_pools(actor, RefreshEvent::Rest(RestId(rest)))`, which costs one unit and applies `ResourcePool::refresh` to each pool of the record in order, so only a pool whose trigger is `OnRest(that rest)` changes; a rest id no pool names still succeeds and journals. The journal is one `HistoryEvent::Operation { id: "rest.take", actor, target: None, call }` (history version 4) and nothing else; rest costs no clock, and rest kinds and recovery are F2/F3's. `rest.take` joins the registry's built-ins, so it is part of `OperationRegistry::builtins()` and of every registry's `identity()`, and `rest.` is an engine namespace.

**`area.travel` (T184d, ADR-0039 A2.3, A2.4).** The one campaign built-in: required `to: ObjectRef` (the destination area), target `Forbidden`, actor the traveller, and the first row of the table (`"area" < "combat"`), so `OperationRegistry::builtins()` holds five and `identity()` covers it. Its entry is `Entry::Travel`, which runs no handler: it moves an entity between two wrappers, so only `Campaign::apply_operation` runs it. The bare `HistoryWorld::apply_operation` refuses it at step 4 as `Rule("area.no_campaign")` and commits nothing. In a campaign, after steps 1-2, the checks are step-4 rule ids in this order: the actor's area not held (`campaign.unknown_area`), `to` not held (`area.unknown_destination`), `to` the actor's own area (`area.same_area`), then `area::preflight` read-only (`UnboundSource` to `ScriptState`, each mapped by `travel_refusal` to `area.<snake_case>`; a journal error is `Commit(error)`), so a step-4 refusal beats a full journal. Then `HistoryWorld::apply_travel(destination, operation, call)` works on clones: it commits `HistoryEvent::Operation { id: "area.travel", actor, target: None, call }` to the source at its tick and calls `transfer_history_entity` verbatim (the source `Despawned`, the destination `Spawned`, one copy rule), and publishes both clones only if both succeeded, so a refusal anywhere, source journal first, leaves every area and the state byte-identical. The source wrapper becomes version 4; the destination keeps its version; the result is `CampaignApplied::Travel(new_id)`. Travel runs no handler and never sees the campaign state, so no step-6 check applies and the state is unchanged by construction. The campaign keeps both areas, so the area the party left stays held and is not driven.

**The A2.6 scope sites (T184e, AT11).** No field of `World` or `CampaignState` is classified by a wildcard: `World::store_differs` (the step-6 scope table), `World::script_only_change` (the script-batch guard) and `World::transfer_holds` (the transfer classification) destructure `World` with every field named and no `..`, so a new `World` field fails to build at all three until it joins a store, its script rule and its transfer rule. `CampaignState::is_empty`, `CampaignState::store_differs` (the campaign state's scope table), `CampaignState::script_only_change` (the script site: the staged comparison of the campaign batch, so a new campaign field is classified there) and `Campaign::travel` (the transfer site: campaign state belongs to the campaign and never moves with an entity) destructure `CampaignState` the same way. `area::preflight` reads its live, combatant, scheduled, transform, record and script-state checks from `World::transfer_holds`'s `TransferHolds`. `tests/scope_guard.rs` reads the struct declarations and the three source files, failing if any of the seven destructures gains `..` (even in a comment), drops a field or disappears.

**`combat.release` (T204r3, D115).** The second handler built-in: no parameters, target `Forbidden`, declared change set `Combat`, `Combatants`, `Timeline` and `Creatures`. It closes an ended fight, because `rest.take` is refused while `world.combat()` is `Some` and nothing else releases a fight as an operation. Step 4 (`release_precondition`, first failure wins): `Rule("encounter.none")` with no encounter; `Rule("encounter.running")` unless the encounter is terminal (J2's test: turn-based with no active turn, real-time with no two opposed sides standing); `Rule("encounter.not_participant")` unless the actor is a combatant. Step 5 (`release_run`) costs one unit and calls `combat::end_encounter` on the staged world, so the records are exactly what `HistoryWorld::end_encounter` makes. The journal is one `HistoryEvent::Operation { id: "combat.release", actor, target: None, call }`, unlike `end_encounter`, which journals nothing. The id is in `combat`, an engine namespace (`encounter` is not one), so no game package can declare it. **Server-only:** `SERVER_ONLY` (`[COMBAT_RELEASE]`) and `OperationRegistry::is_server_only(id)`, true exactly for the ids in that list, registered or not; the registry only answers, and the host's authority step (T204r4, T171b3) refuses a player's call. It joins the built-ins, so it is part of `builtins()` and of every registry's `identity()`.

| File | Holds |
|---|---|
| `src/operation/mod.rs` | `Operation`, `Applied`, `HandlerRefusal`, `OperationRefusal`, `MAX_OPERATION_UNITS`, `COMBAT_USE_ABILITY`, `COMBAT_END_TURN`, `COMBAT_STOP`, `COMBAT_RELEASE` and `SERVER_ONLY` (T204r3), `REST_TAKE`, `AREA_TRAVEL` (T184d), the re-exports |
| `src/operation/builtins.rs` | `CombatAction::to_operation`, `CombatVerb`, `COMBAT_CHANGES`, `builtin_table`, `rest_precondition`, `rest_run` (T182d, T182e); `release_precondition`, `release_run` (T204r3); `travel_destination`, `travel_refusal` and the `area.*` refusal ids (T184d) |
| `src/operation/tests.rs` | unit tests of the crate-private built-in table and `CombatVerb::action` (T182d) |
| `src/operation/context.rs` | `Store`, `Scope`, `StoreSet`, `OperationContext` (its crate-private `new`, `with_campaign`, `exhausted` and `refresh_record_pools`; public `read_campaign` and `stage_campaign`, T184c) |
| `src/operation/registry.rs` | `TargetRule`, `OperationHandler`, `HandlerBinding`, `OperationRegistry` with `admit`, `builtins` and the crate-private `check`, the crate-private `Entry` (`Combat`, `Handler`, `Travel`), `RegistryError` |
| `src/campaign.rs` | `CampaignState`: the campaign variables store (T184a); `Campaign`, `CampaignError`, `campaign_hash` and the wire form (T184b); `CampaignApplied`, `Campaign::apply_operation` and `CampaignState::store_differs` (T184c); the private `Campaign::travel` (T184d); the A2.6 script and transfer `CampaignState` destructures in `script_only_change` (T185; `area_mut` until T185) and `travel` (T184e); `CampaignQuestError`, `StagedState` and `Campaign::{quests, quest_state, run_script}` (T185); `StagedState::apply_operation`, the private `OperationRecord` and `BatchMark`, `CAMPAIGN_NO_BATCH` and the widened `run_script` guard (F0i-1) |
| `src/world.rs` | `World::store_differs`, `World::script_only_change(staged, declared)` (F0i-1) and `World::transfer_holds` (`TransferHolds`), the three A2.6 `World` destructures (T184e) |
| `src/area.rs` | `area::preflight`, reading `World::transfer_holds` for the transfer refusals (T184e) |
| `tests/scope_guard.rs` | the A2.6 source guard over `src/world.rs`, `src/campaign.rs` and `src/area.rs` (T184e) |

## The campaign (T184, ADR-0039 A2)

`Campaign` (`src/campaign.rs`) is the one value holding the campaign-scope state (`CampaignState`: the campaign variables, T184a) and every area's `HistoryWorld`, each with its own journal. Quests stay in `World` until F0c-2. It is a container with no host, I/O or clock: the host holding one, its save section and `Host::authority_hash` are F0f's, and operations through it (`apply_operation`, T184c; `area.travel`, T184d) are described under "Staged apply".

**Areas are keyed by the wrapper's own area.** The map is `BTreeMap<Option<Ulid>, HistoryWorld>` and the key is each wrapper's `world().area()`, so no separate key can disagree with it. `None` is the one legacy unbound area (at most one, ordered first): today's hosts, the embedded core and two of the three history goldens run unbound wrappers, and binding them would add an `area` key to every save and move every hash. `Campaign::new(area)` holds one area under its key with an empty state; `insert_area` adds one at its first load and refuses a held key as `DuplicateArea`. No call removes an area, and the campaign carries no loaded or unloaded mark (D95, Decision 1 A): "unloaded areas kept" holds because nothing drops a wrapper, and which areas run is the host's working set, re-derived after a load. `area_mut(area, change)` runs a closure on one held wrapper (its typed operations) and asserts afterwards that the wrapper is still bound to the same area, so a caller cannot re-key a held area by assigning a different wrapper. The campaign exposes `&CampaignState` only: campaign state changes through an operation or `restore`, never a raw write.

**`restore` refuses, never normalizes.** `Campaign::restore(state, areas)` checks in order an empty list (`NoArea`) and a list not strictly ascending by key, the unbound one first and a repeated key included (`AreaOrder`); it never sorts or drops a wrapper. `CampaignError`'s `Display` is `<Variant> at campaign` and it has no source.

**Wire form.** A campaign is `{"state":…,"areas":[wrapper,…]}`, `state` omitted when empty and the wrappers ascending by key, each in its own `HistoryWorld` bytes. `CampaignState` is `{"variables":{name:value,…}}`, `variables` omitted when empty (an empty state is `{}`). Decoding denies unknown keys, requires `areas`, accepts `"state":{}` as the empty state, refuses variable names not strictly ascending in the document (a duplicate included) with `campaign variables must be strictly ascending by name`, and ends in `restore`, so its refusal is its `Display` text.

**The hash is a stream, not a wrapper encoding.** `campaign_hash` is BLAKE3 over one byte stream: when the state is not empty, `{"state":` + the state's JSON + `}`, then each area wrapper's JSON in ascending key order, after asserting every held wrapper's transforms finite (`history_hash`'s message). With an empty state and one area the stream is exactly the bytes `history_hash` hashes and BLAKE3's incremental hash equals its one-shot hash on equal bytes, so the two are equal by construction (AT10): no schema bump, no `HISTORY_VERSION` change, no golden re-baseline. The state is framed in braces so that a text value containing `}{` cannot blur the boundary: the stream decodes back into one component list. The function lives in `src/campaign.rs`, outside `src/history/`, whose T8 guard allows exactly three encoding sites.

**Quest reads and the script batch (T185).** `Campaign::quests()` and `Campaign::quest_state(quest)` read the sole held area's `World.quests` until F0c-2d, and refuse `CampaignQuestError::SeveralAreas` when the campaign holds more than one area; reads change no byte. `StagedState` owns a cloned `World` and `CampaignState`, delegates its quest readers and seven staging methods to the world, and exposes no `&mut World`, `&mut CampaignState` or operation context. `Campaign::run_script(area, script)` returns `None` without running `script` when `area` is not held; otherwise it stages both halves, runs `script` once, judges the result with the script-batch guard (`World::script_only_change(staged, declared)` plus the campaign half, `CampaignState::script_only_change` or every differing store declared; F0i-1, below), commits once, and publishes the staged campaign state only after the commit; any refusal drops both clones and the closure's value. The campaign batch ends in `HistoryWorld::commit_page_batch`, whose guard is the one just named; the bare batch reaches the same tail through `HistoryWorld::commit_script_batch(staged, campaign_script_only)`, a forwarder with no records and no declared store, so the bare batch keeps its order, events and bytes.

**Page operations (F0i-1).** `StagedState::apply_operation(&registry, &operation)` runs A1.3 steps 1, 2 and 4–6 for one server-authority call on a page's staged state (step 3 is the page pass's) and records the call for the batch's one commit. A `StagedState` is either a *batch state* or a *plain state*. `Campaign::run_script` builds a batch state, which carries a private `OperationRecord`: the accepted calls' events (the page events pending before each call, then the call's own, as `Recorded::Page` and `Recorded::Run`), the union of their declared sets, a refusal latch and the batch's *mark*, one `Arc<AtomicBool>` shared by every clone of every state of that batch. `StagedState::new` builds a plain state with no record; a clone keeps its kind. Steps 1–2 are the registry's; then a plain state refuses `Precondition(Rule("campaign.no_batch"))` and stages nothing (so T190's adapter, which builds with `new`, cannot lose an event yet keep its change), and `area.travel` refuses `Precondition(Rule("area.no_campaign"))` because travel commits over two wrappers. Steps 4–6 are `stage_entry` in `history/apply.rs`, the one function `apply_checked` also runs (it then commits and publishes): it clones the world with the pending page events drained first, so a handler sees an empty queue as it does live, and a combat built-in journals exactly `apply_combat`'s events with no `Operation` envelope. A refused call changes nothing but sets the latch, and every call on a batch state sets the mark first, at any step. After the closure, `run_script` refuses `NotScriptChange`, before any other check, when the state left is plain while the mark is set (a state rebuilt through `new`, `mem::replace` or `restage` after a call), when it is a batch state of another batch (`Arc::ptr_eq`), or when it is latched; a clone assigned back whole carries its record, a dropped clone takes its effects and record with it. A plain state with the mark clear is judged as T185 judges it. The commit is `commit_page_batch(staged, recorded, declared, campaign_ok)`: it journals the records in execution order and then the page events still queued, in consecutive sequences at the one final staged tick, so a page with one call and no other change leaves the same envelopes, wrapper bytes and hashes as `Campaign::apply_operation` on a twin. The union guard is `World::script_only_change(staged, declared)`: each compared field passes when equal or when its store is declared, and declaring `Entities` skips the holder loops; the campaign half is `script_only_change` or every differing store declared. A refusal there is `HistoryError::NotScriptChange` (no new variant); a call's own undeclared change is `OperationRefusal::NotAllowedChange` at its step 6. Page events must be `Spawned`/`Despawned`, and every `Spawned`/`Despawned` id, the operations' included, must equal the live-id differences, so a page that mints and removes one entity is refused, although a handler that does so in one call is accepted live (a named gap; no built-in does it).

## Today versus planned

| Exists (T007–T008a) | Planned (owner) |
|---|---|
| Skeleton, spawn/despawn/query, skeleton serde | Systems beyond the timeline step (their tasks) |
| Tick loop, `Timeline` advance, `state_hash` (T008a) | Harness + goldens (T008b), replay (T009) |
| `SimEvent` spawn/despawn | Further variants with their systems |
| Combat controller, encounter state, `Died` (T016b) | Multi-ability encounters, effect interpreter (T017+) |
| `Transform` position/velocity | Rotation, movement, collision (later) |
| Reserved `SimDelta` seam (E015) | Full delta shape, `apply_delta` (T018) |
| — | `StatBlock` components (T014), spatial index, dynamic store |

## What consumers inherit

- **Identity semantics** from the arena, unchanged: generations from 1,
  lowest-index reuse, ascending iteration, `u32::MAX` tombstone. Every save
  and every golden hash downstream inherits them.
- **The closed event contract**: envelopes ordered `(tick, seq)`, queue
  bytes part of the hashed world (covered in `state_hash` goldens per
  ADR-0008).
- **The `f32`-spatial / `Fx16_16`-rules split.** Anything a consumer computes
  a rule from must cross into integers or fixed point before `crpg-rules`
  sees it. The boundary is enforced at this crate's edge by the `no-f64`
  lint, not by goodwill.

## Compatibility with B1 shapes (T017b)

The adapter reads the primary authored pool from `Ruleset.pools.first()`
into the unchanged single-pool runtime; fixtures carry legacy-equivalent
values. Action, turn, damage, RNG, persistence, and release semantics are
unchanged. The temporary supported subset (single pool, first-ability
legacy shapes) and its pre-mutation rejection of plural pools, extra costs,
non-ending turns, effects, target-stat defense, and natural selection are
specified in `tasks/T017b.md`; the rejection error itself waits on its
narrow ADR and is not implemented here. Full generalization stays in B3.

As-built (primary part): adapter uses `pools.first()` with legacy fixtures
and two new regressions; sim suites stay green with legacy goldens
byte-identical; boundary plus downstream CLI-migrate consumer update remain
open (see `tasks/T017b.md`).

As-built (boundary, ADR-0015 Accepted): single `UnsupportedAuthored`
gate with per-field Display, pinned validation/field order, first-only
support, and multifault/non-first regressions; 40 combat tests green on
Windows/MSVC with legacy goldens identical; per-field retirement stays
with B3.

## Generalization to multi-ability/pool/effect/turn (T017d, specified before source)

The controller generalizes to per-ability ULID definitions, plural pools
with atomic per-pool costs, target-stat/actor-attribute defense selection
with transient stat views, explicit natural-die selection, lifetime-bearing
attached effects rebuilt from the hashed definition on every query with
effect-scoped policies, and explicit turn completion (`ends_turn: false`
skips the advance; `EndTurn` advances with no spend/draw/damage/effect).
The definition embeds ability/pool/effect vectors with absence-skip hash
preservation (legacy single-ability/pool fields retained from the
first-listed entry; new vectors persisted together only for non-legacy
shapes); the `UnsupportedAuthored` gate retires field-by-field as each
shape gains execution. Decisions: [ADR-0016](../adr/0016-sim-multi-ability-pools-effects-turns.md).
Full execution stays in B3; replay/goldens stay in B4.

As-built: the controller, definition vectors with joint absence-skip
persistence, extended load coherence, deleted gate with six-site
`combat_multi` execution coverage, and unchanged legacy goldens per target;
the breaking API required a user-authorized narrow mechanical fix in the two
downstream adapters (effects wiring plus one `Option` unwrap, no
golden/behavior change); B4 owns replay/goldens, B5 the CLI proof.

## Kernel range (T137, ADR-0029 Follow-on 4)

The adapter executes the T136b authored surface through the `crpg-rules`
kernel. T137a carries typed and derived `Int` stats, the `Constant` and
`ActorStat` defences alongside `ActorAttribute` and `TargetStat`, ability
`bonus_stats`, and `Stat` effect targets; T137b adds the `Opposed` defence,
damage dice, rolled initiative and tag grants. No start rejects a T136b shape
as unsupported: the T136c bridge (`CombatError::UnsupportedAuthored`, its
check and `tests/unsupported_authored.rs`) is deleted.

**Public additions.** `IntFormula`, `DerivedStat` and `InitiativeRule` (the
symbolic sim-owned mirrors; persisted state never holds a `crpg_data` wire
type); `COMBAT_BONUS_MOD_TYPE`; `CombatError::{StatEvaluation, TooManyTags}`;
new last variants `AbilityDefense::{Constant, ActorStat, Opposed}` and
`EffectTarget::Stat` (`EffectTarget` is no longer `Copy`); new last fields
`AbilityDefinition::{bonus_stats, damage_dice}`,
`CombatDefinition::{derived, initiative}`, `EffectDefinition::grants` and
`Combatant::tags`. Every new field is skipped at its
absence value, and `definition_is_legacy` keeps the 15-field definition for
every legacy shape, so no existing hash or golden moves.

**Only `Int` stats execute.** The kernel has no implicit conversion and every
combat consumer (health, attributes, defences, bonus stats, `Stat` targets)
is an `Int`, so no other kind can reach a margin, a key or a fold. A
non-derived `Fixed` stat must be present on a creature and is never read;
`Bool`, `Enum`, `Tags` and `Dice` stats and every derived stat of another
kind are not read at all. `CombatDefinition.attribute_names` is the base
`Int` stats, `derived` the derived `Int` stats in authored order.

**Stat reads.** Every read is one kernel query per operation over the `Int`
definitions (health, each attribute, each derived formula), never cached, so
a `Stat` effect or lost health changes the next read. A combatant's block is
its current health plus each attribute. Each view holds the combatant's
unexpired modifiers: the actor's `Roll` and `Stat` (and `Dc` for
`ActorStat`), the target's `Dc` and `Stat`, one combined view when
self-targeted. Bonus stats become synthetic `Roll` `Add` modifiers under the
reserved type `combat.bonus_stat` (policy `StackAll`, ids the smallest unused
from `1`), and an effect using that type is refused whenever a listed
ability carries bonus stats.

**Start order (B21).** `EncounterActive`, `ModeUnsupported`, collection
bounds and the data-owned asserts; placements, then `MixedArea`, then
`AreaMismatch`; per participant `MissingCreature` then each declared stat
(`MissingStat`, `InvalidStatValue`, `ValueOverflow`); the initiative rule's
dice (`InvalidDice`) and bonus names (`MissingStat`); the derived-stat
preflight (`InvalidStatValue` naming the first derived stat that
fails to evaluate); pool templates; per listed ability the spec entry, the
checked attribute (must be usable), dice, outcome table, costs, defence name
(for `Opposed` its dice, then its bonus names), bonus names, damage dice,
effect, natural die; per referenced effect (ascending) the
empty-shape check, the reserved bonus type, then per modifier the policy
checks and the `Stat` target name; `DuplicateModifier`; `PolicyConflict`;
`TooManyTags`; publication, whose first draws are the rolled initiative keys.
Nothing before publication mutates the world.

**Mid-fight evaluation.** A `Stat` modifier or lost health can zero a divisor
after a clean start, so `validate_action` gains a last stage, after
affordability and only for a definition with derived stats: it builds the
action's plan and queries the defence-side stat, then the actor's bonus
stats, then an `Opposed` defence's bonus stats on the target. A failure is
`StatEvaluation` naming that stat; execution and `legal_actions` inherit it.

**Draws.** An `Opposed` defence resolves as an opposed total: the actor's
dice draw first and the opposing dice second, on `combat.roll`, with no
natural die on the opposing roll. The target's view carries its `Roll`
effects and the opposing bonus (and its `Dc` effects, which no fold reads);
a self-targeted use has one view where the actor's bonus list is followed by
the opposing list, so both rolls fold both. Damage dice are drawn after the
resolution and before the cost is spent: the first flat `damage` entry for the
decided outcome (or `0`) plus the outcome's dice, summed in `i64` and clamped
once into `0..=u32::MAX`; an outcome without dice draws nothing. A ruleset
initiative rule is rolled once at start, in authored participant order after
every check and before the spawn loop, in both modes: the key is the dice
total plus the participants' bonus stats plus the authored key, saturating,
stored in `Combatant.initiative`. A TB start and every TB rollover insert it,
an RT start keys `0` and keeps it, and an RT-to-TB switch rebuilds at it.
Content without these shapes draws exactly as before.

**Tags.** Every combatant carries its creature's tags (sorted, distinct) in
`Combatant.tags` (T139 D5; T139a2 removed the T137 gate that carried them only
when a referenced effect grants), and each effect carries its `grants`. A
record stores the tags and entry reads them back, so a prefab is not re-read
after registration. A view's tag projection is its
combatant's tags plus the grants of its unexpired attachments, interned into
the operation's scratch interner. Nothing reads a tag yet (rebuilt modifiers
carry no condition); the projection is the contract a later condition
consumer reads. The union of one participant's tags and every grant is
bounded by the kernel's 1024: over it is `TooManyTags` at every start, with
or without a grant, and a load error.

**Load coherence.** `World` deserialization tests the usable names (base plus
derived) where it tested attributes, and adds the derived-stat, kernel,
bonus-name (ability, `Opposed` and initiative), `Stat`-target, reserved-type
and combatant tag-bound checks.

**Surface golden (T137c).** `tests/surface_golden.rs` runs the pinned seed-42
three-combatant turn-based schedule (`tests/support/surface_schedule.rs`) that
uses every T137 shape at once, records one `state_hash` per step, and
compares against the per-target `surface_v1.<target>.txt` baseline after a
hand-written oracle of the rolled initiative keys, each action's margin and
each damage total. The authoring example
(`examples/generate_surface_golden.rs`) shares the schedule source.

## Atomic same-pool affordability (T019)

The T018c adjacent defect (same-pool entries passing per-amount validation
then panicking in `spend_costs`) is repaired as ADR-0016 §2's atomic-cost
promise: `perform_action` sums every pool's entries as one `u32` total in
authored template order, primary first, with checked addition. An
unrepresentable sum returns `ValueOverflow`; a representable total above
balance returns `InsufficientAction` with the total and original balance; the
first failing pool in template order wins. Only fully affordable actions reach
resolution/spending (exact sums; zero entries harmless); persisted vectors keep
their order, RNG draw order is unchanged, adapter per-entry validation and load
coherence are preserved, and existing successful actions stay byte-identical
per target. Covered by the 11-test `tests/combat_costs.rs` public-API suite.

## Opt-in authoritative history (T020)

`HistoryWorld` wraps one privately owned `World` with a bounded journal of
`HistoryEvent` envelopes (`Spawned`, `Despawned`, `Died` mirroring the
drained legacy queue; `ActionResolved` with symbolic outcome text and
reported damage; `TurnStarted` and `EncounterEnded` from branch-observed
controller facts, never inferred). Each typed operation validates through
the existing controllers on staged state and publishes only after the
journal validates in pinned order — strings, sequence range, event count
(4096), canonical byte total (one MiB) — with gameplay errors first and
atomic rollback otherwise. Retention is the contiguous suffix
`(acknowledged, next_seq)` with checked non-wrapping sequences, 256-envelope
pages, monotonic idempotent acknowledgement, and a single host consumer
(T022). Persistence keeps `version`, `world`, `acknowledged`, `next_seq`,
`pending` with streaming type-before-value payloads and bounded visitors;
retained-history bounds are distinguished from JSON parser scratch, whose
mandatory pre-parse byte cap is the host loading boundary. `history_hash`
(BLAKE3 over the complete canonical wrapper) has no exclusions. Legacy
`state_hash`, emissions, bytes, and goldens are unchanged per target, and
the new `history_v1` goldens are generated independently per native target
from the pinned sim-local schedule with its hand-authored oracle.

### Journal byte accounting and world-only staging (T097)

The retained journal is a private `Journal`: the envelopes plus their derived
canonical byte total, held to the envelopes at every public boundary (J1) and
never persisted, so wrapper bytes, hashes and goldens are unchanged. Each
mutation stages `self.world.clone()` instead of a wrapper clone and ends in
one `commit`, which validates the additions against the live wrapper in the
pinned order — strings, sequence range, event count, byte total — and then
publishes world, journal and sequence together or not at all. The byte stage
starts from the cached total and encodes only the new envelopes, so a
mutation costs O(new envelopes + world clone) and a zero-event operation
encodes nothing; acknowledgement subtracts the drained prefix, and a fully
drained journal is emptied without encoding. The loader hands the total it
already computes to `Journal::from_loaded` rather than re-encoding. A
`#[cfg(test)]` `thread_local!` `ENCODINGS` counter makes that cost a test
count, never a wall clock.

### The history module (S2)

`src/history.rs` keeps its private-field types and the journal-free helpers,
and the rest of the module lives in `src/history/` (T209, ADR-0039 row S2,
move-only). The module map:

| File | Holds |
|---|---|
| `history.rs` | Module doc, the history constants, `Journal` and `HistoryWorld` (definitions only), `history_hash`, the event translators (`translate_legacy`, `resolved_event`, `push_lead`, `push_transition`, `outcome_text`, `is_valid_outcome`), the test-only `ENCODINGS` counter and `envelope_len`, and `mod tests;` |
| `history/event.rs` | `HistoryEvent` with its `is_v2` / `is_v3` / `is_v4` version predicates, `HistoryEnvelope`, `HistoryError` with its `Display` and `Error` impls |
| `history/journal.rs` | `impl Journal` (its seven methods), `impl Debug for Journal` and `impl Serialize for Journal` |
| `history/apply.rs` | `HistoryWorld::apply_operation`, the staged apply of handler operations (T182c); `apply_combat` and `CombatStop`, the combat built-ins' steps 4–7 that `perform_action` enters through (T182d); `apply_checked` (T184c), now `stage_entry` then `commit`, with `stage_entry`, `stage_combat`, `Recorded` and `StagedEntry` (F0i-1), and `apply_travel`, `area.travel`'s steps 4–7 over two wrappers (T184d) |
| `history/world.rs` | `impl HistoryWorld` (all 41 typed transactional operations, including `commit`, and `commit_page_batch` with its `commit_script_batch` forwarder, F0i-1) and `impl Default for HistoryWorld` |
| `history/de.rs` | The hand-written decoders and bounded visitors for `HistoryEnvelope`, `HistoryEvent` and `HistoryWorld`, and `validate_journal` |
| `history/tests.rs` | Crate-private unit tests and fixtures (not production code) |

Three rules keep the split mechanical:

- **Private-field structs stay in the parent.** `Journal` and `HistoryWorld`
  keep their definitions in `history.rs`; a child sees its parent's private
  fields, so neither struct moves or widens.
- **Only `pub(super)` widens.** An item another child or the parent uses
  widens with `pub(super)` only, never `pub(crate)`; public items keep their
  visibility and crate-private items stay crate-private. Each child starts
  with its `//!` header, a blank line and explicit `use` statements naming the
  defining module (external crates by crate path, other crate modules by
  `crate::…`, a sibling by `super::<child>::Name`, an item of `history.rs` by
  `super::Name`).
- **Imports are explicit.** No production file of `history` globs;
  `history.rs`'s re-export of the event vocabulary is a named list, guarded
  by `tests/source_walk.rs::history_production_imports_are_explicit`.

## Shared read-only combat legality (T028)

`combat` exposes the pure admission check as `validate_action(&World,
&CombatAction)` and a bounded enumerator `legal_actions(&World, EntityId)`
(ADR-0018). `perform_action` runs `validate_action` first, so execution and
queries share one validation path with the pinned multifault precedence and
T019's per-pool sums; neither query interns, creates or draws RNG streams,
emits events, spends, or advances. `legal_actions` validates `EndTurn` for the
actor first (its failure is `LegalActionsError::Actor`), then keeps the
`UseAbility` candidates the validator accepts over abilities in ascending
ULID order and current combatants in ascending full `EntityId` order, with
`EndTurn` last. Output is bounded by `MAX_LEGAL_ACTIONS = 4096` including
`EndTurn`, failing wholly (`TooManyOptions`) rather than truncating; the bound
is on output size, not running time. Options are not leases: host,
network entitlement filtering and AI consumption belong to higher crates,
and execution always revalidates. No persisted field, hash, replay or golden
changes.

## Area identity and explicit transfer (T027a)

`World` gains an optional, immutable authored area ULID (ADR-0020), set only
by `World::new_in_area` / `HistoryWorld::new_in_area`; unbound worlds omit it
and keep legacy bytes, bound worlds persist and hash it in full. The fact is
deliberately minimal: presence in the area is liveness in the world
(`area_of`), so there is no per-entity membership index; death and release
keep presence. A bound world's `start_encounter` rejects participants whose
resolved area differs (`AreaMismatch`). The new `area` module holds the only
producer that moves an entity between worlds: `transfer_entity` for plain
worlds and `transfer_history_entity` for history wrappers, which stage both
authorities, despawn in the source and spawn a fresh identity (with the copied
optional transform) in the destination, and publish both or neither. Only
noncombat, unscheduled entities move. Since T184d the `area.travel` built-in
(see "Operations") is the operation over `transfer_history_entity`: it runs
`preflight` first, journals an `Operation` in the source, and moves the entity
between two wrappers of one `Campaign`. Runtime identity across worlds is
`(area, EntityId)`. Consumers: T027b projects whole-area presence; T027c
validates the authored area against loaded content and owns viewer grants.

## Encounter mode and real-time policy (T138a, ADR-0029)

One encounter is turn-based (TB) or real-time (RT), chosen by the host and never by the sim.

- **State shapes.** `CombatState` gains `mode: EncounterMode` (omitted when TB), `clock: Option<EncounterClock { round_ticks, elapsed }>` (`None` means TB-only) and `pending_mode: Option<EncounterMode>`. `Combatant` gains `order: Option<StandingOrder { ability, target, repeat }>`. `AbilityDefinition` gains `recovery_ticks: Option<u32>` and `repeats_in_real_time: bool`. All are absent in TB-only worlds, so their bytes, hashes and goldens do not move; `ability_is_legacy` also requires both RT fields to be empty so a save of an RT-capable single-ability encounter keeps its vectors. `RT_CLOCK_MAX` is `i32::MAX`.
- **Public API added.** `EncounterMode`, `EncounterClock`, `StandingOrder`, `RT_CLOCK_MAX`, `start_encounter_in_mode`, `request_mode`, `CombatAction::Stop`, `CombatError::{ModeUnsupported, WrongMode}`. `start_encounter` still publishes TB.
- **Admission.** `validate_action` stays the one legality source. In RT only its turn stage is replaced: `UseAbility` and `Stop` meet a terminal gate (`OutOfTurn { active: None }` when fewer than two combatants are alive), `EndTurn` fails `WrongMode`, and `Stop` in TB fails `WrongMode`. An accepted RT `UseAbility` stores the order and returns `Ok(None)`.
- **Tick order.** Stage 2 (`encounter_clock_system`) advances the RT clock by one, delivers `OnTick` refreshes, and at a boundary (`elapsed % round_ticks == 0`) applies a pending RT-to-TB switch or runs the RT round start. Stage 3 (`timeline_system`) then snapshots the entries with key `<= elapsed` and executes each stored order through `validate_action` and the shared `resolve_use`; an invalid due order is cleared, a surviving actor is re-keyed at `elapsed + recovery`, a one-shot order clears. The tick that reaches `RT_CLOCK_MAX` does nothing else and the encounter then freezes. TB and TB-only ticks are unchanged.
- **Switches.** A mode request only sets `pending_mode`. RT to TB applies at an RT boundary (orders cleared, TB round start). TB to RT applies at a TB rollover (everyone keyed at the clock, RT round start). A TB rollover of an RT-capable encounter advances the clock by `round_ticks`, saturating, and delivers `OnTick` refreshes.
- **Load coherence.** `World::deserialize` rejects incoherent RT saves (rules L1-L5 of `tasks/T138.md`) so the stages never meet them at tick time.
- **History.** History v2 (T138b) journals these transitions; see the next section.

## History v2 (T138b, ADR-0029 N5)

`HISTORY_VERSION` is 4 (T182a; 3 was T036c) and versions 1, 2 and 3 are still read. A new wrapper starts at 1 and upgrades lazily and for good: the first successful `commit` whose staged world holds `combat.clock: Some(_)`, or whose events include a v2 variant, sets `version` to 2 (`HistoryWorld::version()` reads it). `commit` stays the only writer of the journal, world, `next_seq` and `version`; a rejected commit changes none of them, so every TB-only history keeps its bytes, hash and `history_v1` goldens.

- **Events.** `HistoryEvent` gains `RoundStarted { round }`, `ModeChanged { mode, round }` and `OrderEnded { actor }`, adjacent-tagged like the rest (`round_started`, `mode_changed`, `order_ended`) with manual duplicate/unknown/missing-key visitors; `OrderEnded` has its own `actor` visitor, not `EntityRef`.
- **Facts.** `TransitionFacts` gains `mode_changed` and `round_started`. `tick_tracked(world) -> TickFacts` returns the stage-2 transition, the stage-3 `TickEvent`s (`Resolved(ActionOutcome)`, `OrderEnded { actor }`) in execution order, and the terminal edge; `tick` is `let _ = tick_tracked(world);`, so its bytes do not change. `World::despawn_tracked` captures the mode and non-dead count before the removal so an RT despawn that drops the count from two or more to below two reports `encounter_ended`.
- **Emission order.** `tick`: `ModeChanged`, `RoundStarted`, `TurnStarted`; then each `ActionResolved` followed at once by its `Died`, and each `OrderEnded`; last one `EncounterEnded`. `perform_action` and `despawn` keep today's order with the trailing transition extended to `ModeChanged`, `RoundStarted`, then `TurnStarted` or `EncounterEnded`. RT order setting, `Stop` and `request_mode` emit nothing; an RT start journals only its `Spawned` events.
- **Operations.** `HistoryWorld::start_encounter_in_mode` and `request_mode` stage, run the combat function and commit; `request_mode` commits zero events and so needs no free slot or sequence. `HistoryWorld::tick` no longer asserts that it emits nothing; a tick whose events would pass a cap returns the history error and commits no clock advance and no RNG draw.
- **Operation event (T182a, ADR-0039 A1.6; Readings 8, 9).** `HistoryEvent::Operation { id, actor, target, call }` is the version 4 vocabulary, adjacent-tagged as `operation`. `id` is the operation id (at most 64 bytes, grammar-checked by `crpg_data::is_operation_id`); `call` is the canonical call text `write_call` produced (at most `MAX_OPERATION_CALL_BYTES` = 4096 bytes), a bounded string and never a data tree or handler output. The decoder reads `id` and `call` through one bounded-string seed (`BoundedText`) that checks the length before keeping the string, and `commit`'s strings stage refuses an oversized one as `StringLimit` before the count stage. `commit` upgrades by `version = max(version, required)` (4 for an `Operation`, 3 for a `Moved`, 2 for an RT-capable world or a v2 event, else 1), so the first committed `Operation` makes the wrapper version 4 for good. Nothing builds an `Operation` yet: T182c does, and every earlier journal, hash and golden is unchanged.
- **Loader.** `version` must be 1, 2, 3 or 4 (`unknown history version`; T036c added 3, T182a added 4). After the v3 rule, a version below 4 whose journal holds an `Operation` is `history journal holds an operation event below version 4`; a version-2 journal holding both a `Moved` and an `Operation` reports the v3 text first. Payloads decode with both vocabularies whatever the version; after all keys are read a version-1 wrapper is rejected if a retained payload is a v2 variant (`history v1 journal holds a v2 event`) or if its world holds `combat.clock: Some` (`history v1 wrapper holds a real-time-capable encounter`).
- **Goldens.** `tests/goldens/history_v2.<target>.txt` is generated independently per native target by `examples/generate_history_v2_golden.rs` from `tests/support/history_v2_schedule.rs`, and checked by `tests/history_v2_golden.rs` after a hand-written event oracle.
- **Join and leave (T139c).** `HistoryEvent` gains `Joined { entity }` and `Left { entity }` (`joined`, `left`), the last two of five version 2 variants (`is_v2` matches them; the loader's v1 block is unchanged, so a version-1 wrapper retaining either fails `history v1 journal holds a v2 event`). Both decode through `EntityRef`, like `spawned`. `HistoryWorld::start_encounter_with_members` journals one `Spawned` per spawned participant in drain order, then the initial `TurnStarted`; members and Enter participants journal nothing. `join_encounter` journals exactly one `Joined`. `leave_encounter` journals `Left`, then `push_transition` of the leave's facts (`ModeChanged`, `RoundStarted`, then `TurnStarted`, else `EncounterEnded`). Each stages a clone, drains the legacy queue once and commits, so a gameplay error (`HistoryError::Combat`) or a journal cap commits nothing, including the draw of a rolled join. `end_encounter` still journals nothing.
- **Records never upgrade the version (T139 D12).** `commit`'s upgrade condition is unchanged: a staged RT-capable encounter or a v2 event. Writing, consuming or retaining a `CreatureState` does not upgrade, so a TB-only history that registers creatures, starts with members and releases stays at version 1; a version-1 wrapper may hold records.

## Persistent creature records (T139a1, T139a2, T139b1, T139b2)

`World.creatures` (`ComponentStore<CreatureState>`, last field after `area`) is the only copy of a creature outside every encounter; an entity holds a record or a `Combatant`, never both. It is skipped when empty, so a world that holds no record keeps its bytes, hash and goldens. T139a1 landed the store, registration and life outside encounters; T139a2 lands the lifecycle at start and release (`Lifecycle`, entry, write-back, tag carriage, `Combatant.fixed`/`entered`), so a start now enters survivors from their records and `end_encounter` writes survivors back.

- **Shape.** A `CreatureState` holds placement, ruleset, base non-derived `Int` attributes, base `Fixed` values, health and maximum, the pools in template order, suspended attachments (ascending effect, at least one round) and the creature's own tags (ascending, distinct). Absent `fixed`, `suspended` and `tags` are skipped. The loader refuses a record for a non-live entity or a combatant, a bad maximum or health, no or duplicate pools, a repeated stat name, unordered or empty suspended entries, a repeated placement, and unordered or over-bound tags (K1-K12).
- **Registration.** `register_creature(world, &CreatureSpec)` checks R1 `TooManyStats`, R2 `AreaMismatch`, R3 `MissingCreature`, R4 the prefab's stat errors (the extracted `read_creature_stats`, shared with start), R5 `PlacementInUse` (a record or a combatant already holds the placement) and R6 `TooManyTags`, in that order and mutating nothing on failure. It then spawns one entity (one `Spawned`) with a full-health record. It draws no RNG, interns nothing and is allowed during an encounter. `HistoryWorld::register_creature` journals the one `Spawned` and never changes the wrapper version.
- **Lifecycle at start.** `CombatState.lifecycle` (`respawns`, `effects_on_exit`) is set from the encounter's `respawns` and the ruleset's `creature_persistence` and `effects_on_exit`, and is skipped at its default. After the definition is built and before the initiative draws, each authored participant spawns (the encounter respawns, or no record holds its placement), is skipped (a dead record: the dead stay dead) or enters (S1 `RulesetMismatch`, S2 `InvalidStatValue`, S3 `TooManyTags`); a start with no spawn and no entrant is `NoEntrants`. Initiative draws run for spawns and entrants only, an entrant's bonus reading its record. An entrant keeps its record's pools unrefreshed, resumes suspended effects as `round + remaining_rounds` when the definition has them, takes its tags and `fixed` from the record, and journals nothing.
- **Members at start (T139b1).** `start_encounter_with_members(world, spec, mode, &[Entrant])` is `start_encounter_in_mode` plus record-holding members; `start_encounter_in_mode_tracked` delegates to `start_encounter_with_members_tracked` with `&[]`, so an empty slice is byte-for-byte today's start. An `Entrant` is `{ entity, initiative }`: everything else comes from the entity's record. After every start check and S1-S3 the member checks run: M0 `TooManyParticipants` (`participants + members > MAX_COMBATANTS`), M1 `AbsentActor` and M2 `AlreadyParticipant` over all members in slice order, then per member M3 `NotCreature` (new variant), M4 `DeadActor`, M5 `RulesetMismatch`, M6 `PlacementInUse`, M7 `InvalidStatValue`, M8 `TooManyTags`; then S4, which now needs members to be empty too. Member keys draw after every participant's draws, in slice order, as roll + the record's bonus + the entrant's base (no rule: the base, nothing drawn). Members are published after the participants, record removed, B14 `Combatant` at round 0, keyed at their initiative in TB or 0 in RT; they are not spawned and enqueue nothing. Joining and leaving are below.
- **Joining (T139b2).** `join_encounter(world, &Entrant)` checks J1 `NoEncounter`, J2 `EncounterTerminal` (TB with no active turn, RT with fewer than two alive), J3 `TooManyParticipants`, J4 `AbsentActor`, J5 `AlreadyParticipant`, J6 `NotCreature`, J7 `DeadActor`, J8 `RulesetMismatch`, J9 `PlacementInUse` (any current combatant, dead or alive), J10 `InvalidStatValue`, J11 `TooManyTags`; a failure mutates nothing. The key is computed as at start (one `combat.roll` draw under an initiative rule, from the record's values, on a scratch interner; otherwise the entrant's base). The record becomes a `Combatant` at the current round, with no pool refresh, no event, `active` unchanged and nothing interned. TB, round 0, `(key, entity)` after the head: inserted at once. TB, round 0, otherwise: under `late_join: after_active` (`Lifecycle.join_after_active`, set at every start, members or not) the entity is appended to `CombatState.pending_joins`, else it waits for the rollover, which re-inserts every alive combatant. TB, round 1 or later: it waits. RT: keyed at `elapsed` with no order (the drawn key is stored for a later RT to TB rebuild).
- **Pending joiners (T139b2).** `advance_tracked` begins by inserting every alive pending joiner at its own key and clearing the list, so the lowest joiner becomes the head with its `TurnStart`; a dead one is dropped. `World::remove_combatant_tracked` also drops the id from `pending_joins`. The loader checks Q1-Q5: pending joins only in a TB round 0 with an active turn, no repeat, each a combatant, none scheduled, each sorting before the head.
- **Leaving (T139b2).** `leave_encounter(world, entity)` checks V1 `NoEncounter`, V2 `NotParticipant`, V3 `AbsentActor`, V4 `DeadActor` (the dead await release or despawn). It removes the combatant, its timeline entry and its pending entry through `World::remove_combatant_tracked` and settles the encounter exactly as `despawn` does, then writes the B16 record when due (`entered || !respawns`; `effects_on_exit` `strip` stores no attachment, `suspend` and `strip_at_release` store them). The entity stays live with its `Transform`; no `Died` or `Despawned` is enqueued. `despawn_tracked` is now the entity, transform and record removal around the same helper, with the same bytes and facts as before whenever `pending_joins` is empty.
- **Death, leave, despawn, release (B31).** Death keeps the entity and a dead `Combatant` (record at release), leave removes the combatant and writes a record, despawn removes everything and writes none, release removes every combatant and writes records (dead included). Only death enqueues `Died` and only despawn enqueues `Despawned`.
- **Release.** `end_encounter` writes each combatant back as a record when it entered from one or its encounter does not respawn, dead included (`health == 0`). Suspended effects are stored per `effects_on_exit` (`suspend`: remaining rounds; `strip` and `strip_at_release`: none at release). A combatant that is not written back stays a bare live entity. `Combatant` gains `fixed` (base `Fixed` stats, carried by every combatant) and `entered`; the loader adds P1 (`combatant fixed stats repeat a name`).
- **Time.** Nothing refreshes, counts down or otherwise touches a record outside an encounter; `tick` leaves the store alone.
- **Despawn and transfer.** `despawn` removes the record with the entity. `transfer_entity` and `transfer_history_entity` move the record to the destination id; a final preflight check, `AreaError::PlacementInUse`, refuses a transfer into an area whose record or combatant already holds the placement, because dropping either record would be silent loss.

## Movement (T036, ADR-0036)

T036a landed the state and the four operations; T036b added stage 4 (the per-tick walk), the movement facts and the three transitions that stop movers; T036c adds the turn-based `perform_move`, `TurnMovement` on the combat definition and history version 3. [ADR-0036](../adr/0036-movement-and-navigation.md) decides; this section records what the code holds.

- **Positions.** A position is `[Fx16_16; 3]` as `[x, y, z]`, `y` up, metres. `Transform` is no longer the source of a position: for a creature with a mover it is the `f32` *mirror* (`to_f32(raw) = raw as f32 / 65536.0`), written by movement code only and read by no rule. Nothing converts an `f32` back. Rotation and facing stay deferred (D46f).
- **Data flow (A2).** Sim never imports the navigation crate. The host bakes a mesh, `bind_nav(NavRevision)` tells sim which one is current (a BLAKE3 of the canonical bytes), the host asks the mesh for a path and hands sim a whole `MoveRoute { revision, tag, points }`. Sim checks only what it can without geometry (`validate_route`: size, bounds, zero segments, length, binding, revision, start, in that order); the host owns snapping, reachability and collision. The `RouteTag` is stored and echoed, never interpreted.
- **State.** `World.movers` (`ComponentStore<Mover>`) and `World.nav` (`Option<NavRevision>`) are the last two fields after `creatures`, each skipped when empty, so a world with no mover and no bound revision keeps its bytes, hash and goldens. A `Mover` holds position, per-tick `speed` (raw `1..=MAX_SPEED_PER_TICK_RAW`), turn-based `step` (raw at least one) and an optional `ActiveRoute { route, segment, along }`. `step` is stored at creation (Reading 2): in v1 no operation changes a `Fixed` stat, so the stored value is the action-time value.
- **Arithmetic.** Pure and total, integer-only. `seg_len` is the *horizontal* `ceil_sqrt(dx^2 + dz^2)` over raw values (`y` is ignored); `point_at` interpolates every component, `y` included, in `i128` with truncating division and returns the endpoint exactly at `d >= len`; `route_length` is the checked sum and `None` outside the coordinate limit (2^29 raw), under two points or on overflow. `route_measure(Measure::Euclidean, ..)` is that length; `snap` is the identity.
- **Creation.** A ruleset that declares `movement` builds a mover for each registered creature (`register_creature`, after R6, as R7-R9) and for each *spawned* participant at start (after every existing check and before the T139 resolution loop, in authored order). The order is position (`InvalidPosition`), speed (`InvalidSpeed`), step (`InvalidStep`). A `Stat(name)` length is the creature's base `Fixed` value, else the ruleset's derived `Fixed` stat evaluated once by the rules kernel on a scratch interner (a zero divisor or a mistyped formula fails the resolution); nothing is interned into the world and no RNG is drawn. Entering participants, members and joiners keep the mover their registration made. Without `movement` nothing is built or checked.
- **Operations.** `World::{bind_nav, place, set_route, clear_route}` and the `HistoryWorld` wrappers. Each validates before it mutates, so a failure leaves the world's bytes unchanged; none draws RNG, enqueues an event or advances time. `bind_nav` to a new revision clears every route and returns the cleared `(entity, tag)` pairs in ascending `EntityId` (not store order); binding the bound revision is a no-op. `place` is a trusted host operation (not a client intent): it sets the position and clears the route. `set_route` refuses a dead creature (a dead combatant *or* a dead record) and a combatant of a turn-based encounter that still has a turn head; combatants of a real-time encounter, survivors of a finished (head-less) turn-based encounter (T157c, ADR-0036 Amendment 1 M4′) and non-participants may set routes. The wrappers commit zero events, so they need no journal slot and never change the wrapper version.
- **Lifecycle.** `despawn` removes the mover with the entity; `leave_encounter` and `end_encounter` leave it alone. `transfer_entity` and `transfer_history_entity` copy the mover *without its route* to the destination id and rewrite its mirror at zero velocity after the transform copy; the destination's `nav` is not read, so the host binds and places next.
- **Load.** `World::deserialize` checks each mover in store order after the creature checks and before the combat checks: L1 a live entity, L2 speed bounds, L3 positive step, L4 position inside the limit, L5 a transform, L6 the transform position equal to `to_f32` of the position (a validation, not a rules read), then, with a route, L7 a bound revision, L8 equal to the route's, L9 geometry valid, L10 segment in range, L11 progress inside the segment, L12 the position equal to `point_at` of the progress.
- **Stage 4 (T036b).** `run_systems` ends with `movement_system`, after the encounter clock (stage 2) and the timeline (stage 3): `// §10 stage 4 (movement) — T036: routes advance, mirrors rewrite.` It runs on every tick, with or without an encounter, in both modes and after an RT clock freeze. Movers with a route are visited in ascending `EntityId` (not store order, which a reused index breaks). A dead creature (a dead combatant or a dead record) loses its route with a `Cancelled { Dead }` fact. Otherwise the mover has a budget of `raw(speed)` U4 units: it walks the rest of the segment, carries what is left over every vertex, and at the last point sets the position to that point exactly, clears the route and reports `Arrived`; leftover budget at arrival is discarded. Then *every* mover (routed or not) gets its mirror rewritten with the tick's displacement as velocity (zero for a mover that did not move; a missing transform is re-inserted). Stage 4 reads only `Fx16_16` positions and never a `Transform`; it touches no pool, order, timeline, RNG or event queue, and a route and an RT order do not clear each other.
- **Facts reader (T036b).** The facts are for the host, never history events. `tick_with_movement(world)` and `HistoryWorld::tick_with_movement()` return them in ascending `EntityId` order; `tick` delegates and discards them, and `HistoryWorld::tick` journals exactly what it always did. `TickFacts` (crate-private) carries them as `moves`; `MovementFact` and `CancelReason` are public.
- **Transitions stop movers (T036b, W3).** The crate-private `stop(world, entity)` clears a route, rewrites the mirror with zero velocity and returns the tag; it is the one way W3 clears routes. It has three call sites, all in `combat.rs`: a turn-based start (on every combatant after publication, so entering participants and members lose their routes; an RT start stops nobody), `join_encounter` into a turn-based encounter (on the joiner; an RT join stops nobody), and `switch_to_turn_based` (on every combatant, dead or alive, before the TB round start, so on the switching tick stage 2 clears the routes and stage 4 moves nobody of the encounter). TB-to-RT, `leave_encounter` and `end_encounter` stop nobody; a non-participant is never stopped.
- **Golden (T036b).** `tests/movement_golden.rs` runs `tests/support/movement_schedule.rs` (also compiled by `examples/generate_movement_golden.rs`): seed 42, MOVE_RT, a three-creature walk with a switch to turn-based at the tick-8 boundary while C keeps walking. A hand oracle (positions, routes, facts, mode) runs before the `state_hash` lines meet `tests/goldens/movement_v1.<target>.txt`.
- **Turn-based move (T036c, W4).** `perform_move(world, actor, route)` is the only way a turn-based participant moves: one atomic, pool-paid step through `validate_move` first. The turn checks are exactly `validate_action(EndTurn { actor })` (`NoEncounter`, `NotParticipant`, `AbsentActor`, `DeadActor`, `WrongMode { RealTime }` before `OutOfTurn`), wrapped as `MoveError::Combat`, so there is one legality source. Then `NotMover` (no mover, or an encounter whose definition holds no movement rules), `validate_route` against the bound revision and the mover's position, and `CannotAfford { cost: u64, current: u32 }` when `ceil(measured / raw(step)) * step_cost` exceeds the balance of the movement pool (the combatant's `action_pool` when the pool is the primary template, else the matching `extra_pools` entry). The cost is computed in `u64`, so one above `u32::MAX` is reported as its true value; `route_cost` is the same formula returning `None` when it does not fit `u32`. On success the pool is spent, the position becomes the route's last point, the route is cleared and the mirror is written at zero velocity; the turn is kept, no RNG is drawn, no event is enqueued and a failure changes nothing. `MoveOutcome { actor, cost, from, to }` is the observed result and is never persisted.
- **TurnMovement (T036c, B-H4).** Start copies `ruleset.movement` into `CombatDefinition.movement: Option<TurnMovement { measure, pool, step_cost }>` (`None` without `movement`). After the mover checks and before S1 a pool outside the ruleset's templates is `MissingPool` and a zero step cost is `InvalidCost { cost: 0, max }`. The field persists after `initiative` in the definition's non-legacy form only when `Some`, `definition_is_legacy` also requires `movement == None` (so a one-ability, one-pool ruleset with movement is written non-legacy), and the world loader rejects a movement pool outside `definition.pools` (`combat movement pool outside its pools`) and a zero step cost (`combat movement step cost is zero`). A definition without movement keeps its exact bytes. **The definition now carries movement, so the `state_hash` of every world started under a ruleset that declares `movement` changed once; the T036b `movement_v1` golden is the only baseline that does so (steps 1-15), and no shipped ruleset declares `movement`.**
- **History version 3 (T036c, B-H1..B-H3).** `HistoryEvent::Moved { entity, points }` (`moved`, raw `i32` points) is the one v3 variant (`is_v3`). `HistoryWorld::perform_move` stages a clone, runs `perform_move` (error: `HistoryError::Move`), drains the empty legacy queue and commits exactly one `Moved` with the route's points. `commit` raises `version` to 3 when the new envelopes hold a v3 event, otherwise the D16 rule (2 for an RT-capable staged encounter or a v2 event); a version never decreases and a rejected commit changes none. An RT-capable wrapper still writes 2 and only a `Moved` makes it 3, so every history without a move keeps its bytes, hash and the `history_v1` and `history_v2` goldens. The loader accepts 1, 2 and 3; after the existing v1 checks, a version below 3 retaining a `Moved` fails `history journal holds a v3 event below version 3`. The `moved` payload decodes through its own map visitor (duplicate, unknown and missing keys as for `order_ended`), and `points` through a bounded sequence visitor that ignores the size hint: a 65th element fails `history move points exceed 64` before it is decoded and fewer than 2 fail `history move points below 2`, in stream order.
- **Golden (T036c).** `tests/history_v3_golden.rs` runs `tests/support/history_v3_schedule.rs` (also compiled by `examples/generate_history_v3_golden.rs`): seed 42, area 131, MOVE, a turn-based start, two paid moves and ticks while C keeps its route. A hand oracle (the seven-entry journal, the version per step, both pools, C's position) runs before the `history_hash` lines meet `tests/goldens/history_v3.<target>.txt`.
- **Ability range (T149b, ADR-0036 X1-X3).** `AbilityDefinition.range: Option<Fx16_16>` is copied from the authored `Ability.range` in every mode (unlike `recovery_ticks`) and written only when `Some`; `ability_is_legacy` requires `range.is_none()`, so a ranged ability makes the definition non-legacy (the `abilities` vector is written and survives a save) and the legacy rebuild sets `None`. A world whose abilities declare no range keeps its bytes, hashes and goldens. `within_range(measure, range, from, to)` (`movement.rs`, public) is the one comparison: `route_measure(measure, [from, to])` is `Some(d)`, `range` raw is not negative, and `d <= raw`; `y` never counts, the root rounds up, a point outside the coordinate limit is `false`, so a range of raw `0` admits only a measure of `0` and a negative one admits nothing. `validate_action` ends with the range stage, after the derived-stat evaluation: no range is `Ok`; otherwise, with the measure of `definition.movement` (Euclidean when `None`), a missing mover on either side or `!within_range` of the two `Mover::position`s is `CombatError::OutOfRange` (`OutOfRange at combat/target`, fieldless). The stage reads no `f32`, interns nothing and draws nothing. Because `legal_actions` and both `perform_action` paths go through `validate_action`, out-of-range targets are omitted and an out-of-range order is refused when issued, in both modes, changing nothing. **X3:** in RT stage 3 (`execution_stage`) a due order whose validation returns exactly `OutOfRange` is neither executed nor ended: the order, its timeline entry and key stay, no `TickEvent` is pushed and nothing is spent, so it is due again on every later tick (at most once per tick) and executes the tick the target is back in range. Every other validation failure still clears the order and reports `OrderEnded`. Since the range stage is last, an out-of-range target for an unaffordable ability reports `InsufficientAction`, and such an order ends rather than waits.

## Action preview (T143, ADR-0029 U9)

The read-only odds query was built in three packages: the `Ruleset.preview` field (T143a, `crpg-data`), the counting layer (T143b) and the query itself, `preview_action` (T143c). [`tasks/T143.md`](../../tasks/T143.md) is the contract.

- **`PreviewCount`** (`src/preview/count.rs`, public). An exact unsigned integer of any size: little-endian base-2^64 limbs with no trailing zero limb, zero being the empty vector. Hand-written (no dependency): `zero`, `is_zero`, `to_u64`, `to_u128`, `From<u64>`, numeric `Ord`, decimal `Display`, and the crate-private `add_assign`, `checked_sub`, `mul`, `mul_small`, `div_small_exact` (panics on a remainder) and `pow_small`. A count is `sides^count` or a sum of such, which overflows `u128` at `25d6`.
- **Distributions** (`src/preview/dist.rs`, crate-private). `distribution(expr, natural_die, rule_faces)` maps `(raw total, natural tag)` to the number of face tuples that give it. The tag is the natural die's face when that face is a rule face, whether or not the die is kept; the offset is added in `i64` and clamped once to `i32`, so clamped totals merge. No face tuple is enumerated:
  - **Summed** (`All`): one die at a time by a sliding window over the reachable totals. A new total's count is the previous new total's count plus the entering old count minus the leaving one (`checked_sub`), so each die costs `T(i) = i * (s - 1) + 1` adds and subtracts.
  - **Kept** (`kh`, `kl`, `dh`, `dl`): a dynamic program over face values `s` down to 1 that chooses how many dice show each value, weighted by the binomial of which dice those are. The state is the dice placed and the sum kept. `KeepLowest` mirrors faces (`f -> s + 1 - f`) and the sum back; `DropHighest(d)` is `KeepLowest(n - d)` and `DropLowest(d)` is `KeepHighest(n - d)`. Binomials come from the multiplicative recurrence (`mul_small`, then `div_small_exact`), with no table.
  - **Natural face** (`r` distinct rule faces in `1..=s`): the same computation with the selected die held at each rule face (one die fewer to place), then the untagged part is the full distribution minus the tagged ones. The die's index does not change counts, because dice are exchangeable.
- **Costs** (B3). `limbs(e) = ceil(n * bitlen(s) / 64)`. Summed: `steps = n + (s - 1) * n * (n + 1) / 2`, plus `2 * r * T(n - 1)`; `cost = steps * limbs`; `rows = T(n) + r * T(n - 1)`. Kept: `steps = s * (n + 1)^2 * (k * s + 1)`, times `(2r + 1)`; `cost = steps * limbs * ceil(n / 64)`; `rows = (k * (s - 1) + 1) * (r + 1)`. All in checked `u64`, `None` on overflow. These are the budget T143c charges before any work, so they describe the algorithms above and change with them.
- **Policy and scope** (T143c). The ruleset owns the policy through `Ruleset.preview`; the sim receives it as `PreviewRules { scope, max_cost }` from `PreviewRules::from_wire` (`None` for absent or `never`) and carries no new hashed state. `PreviewScope::Actionable` runs `validate_action` exactly. `Planning` runs the same admission with two stages skipped: the turn stage, replaced by the terminal gate (fewer than two alive is `OutOfTurn` with no active) in both modes, and affordability. Unknown ability, self-target, the stat evaluation stage and range still run, in their order. The single source is `admit(world, action, Admission)` in `combat.rs`; `validate_action` is `admit(.., Execute)`.
- **The query** (`preview_action`, `src/preview/mod.rs`). Admission first, its error returned unchanged. Then the limit: `min(rules.max_cost, MAX_PREVIEW_COST)` against the sum of the actor cost, the opposing cost, the attack pairing (`rows(actor) * rows(opposing) * limbs * limbs`) and each damage row's cost in table order; the first part whose running total crosses it is named in `TooLarge { part, cost, limit }`, `cost` being the full sum or `None` on overflow. Then the plan: `action_plan` on a clone of the world's interner (so no `TargetStat` stat is interned), the views of `resolve_use`, and, when the defence is not `Opposed`, the kernel's own `resolve` with no dice for the defence value. Each distinct actor raw total (and each opposing one) folds through `query_numeric`; each fold pair is decided once per `(margin, natural tag)` by `OutcomeTable::evaluate`, with the tag, never the opposing face.
- **Rows and damage.** One `OutcomeOdds` per distinct outcome in table order (band outcomes, then `Override` outcomes), zero counts included. `count` sums to `attack_space`; `natural` is the part decided with a natural-face rule matched; the damage list is the outcome's first damage dice distribution shifted by its flat amount and clamped once into `0..=u32::MAX`, merged and ascending, or `[(flat, 1)]` with no dice.
- **Read-only.** `&World` in, nothing out: no write, no RNG draw, no interner entry. Seed-sweep tests (`tests/preview.rs`, G1-G7) compare the preview with `perform_action` draw for draw, so a change to resolution's draws changes the preview in the same task.

## Script, dialogue and quest state (T052)

[`tasks/T052.md`](../../tasks/T052.md) is the contract; the ADR-0008 dated note of 2026-11-19 records the additions. `World` stores three things that must survive save/load and a server restart (spec §5.2 "Serializable mid-execution"). The sim stores them, counts waits down and reports what is due; it never resumes a graph, walks a dialogue or transitions a quest. That is `crpg-script`'s (T053, T054), which depends on `crpg-sim` and never the reverse. No Lua state is ever stored (D17).

- **Storage and counting are the sim's (Reading 1).** Execution is above it: a sim stage that ran graphs would need `crpg-sim -> crpg-script`, an upward edge.
- **Three shapes (Reading 2).** A running graph is its own entity holding a `ScriptContinuation { graph, node, remaining }` in `World.continuations`, minted by `spawn_continuation`, so a creature never carries a graph's state. An open dialogue is an `OpenDialogue { dialogue, node }` in `World.dialogues`, keyed by the *participant* (the entity whose player chooses): one per participant, several participants at once; the speaking NPC is not stored (each `NpcLine` names its speaker). Quest progress is `World.quests: Vec<QuestProgress { quest, state }>`, strictly ascending by quest, and *not entities*: quests are campaign facts, so a `despawn` can never erase progress and no quest journals a `Spawned`. All ids are opaque; the sim never resolves one.
- **The continuation is the resume point only (Reading 3):** graph, node, ticks left. Frames, locals and a subject are T053's to add as last fields with absence defaults.
- **The countdown is stage 2 (Reading 4).** `run_systems` is now the encounter clock, `wait_system`, the timeline, movement: `// §10 stage 2 (timers, durations, refreshes) — T052: script waits count down.` Every positive `remaining` drops by exactly one per `tick`, `tick_with_movement` and `HistoryWorld::tick`; zero stays zero; `end_turn` never touches the stores. The relative count is the contract (an absolute due tick would mean nothing once a continuation moves between areas).
- **Due means `remaining == 0` (Reading 5).** `due_continuations()` lists due holders in ascending `EntityId`, not store order (a reused index makes the two differ). The sim never removes a due record and emits nothing: no `SimEvent`, no `HistoryEvent`, no version change.
- **Operations validate first (Reading 6).** `set_continuation` replaces a holder's whole record (a second `Wait` moves the node too); `open_dialogue`, `set_dialogue_node`, `close_dialogue`; `set_quest_state`, `remove_quest`. Errors are `ContinuationError` (`<Variant> at script/state`); a failure leaves the world unchanged. The stores have read-only getters only. A finished graph is despawned with the existing `despawn`, which strips the continuation and dialogue with the rest (quests are untouched).
- **History (Reading 7).** `HistoryWorld` has the same seven operations, staging a clone and committing. Only `spawn_continuation` journals (one `Spawned`); the other six commit zero events, need no free journal slot and never change `version()`. A refusal is `HistoryError::Script(error)` and commits nothing.
- **No save-version change (Reading 8, D69a).** Each field is skipped when empty and defaulted on load, so every existing save loads as nothing running and every golden is byte-identical; a compatibility shape, not a hash exclusion. An older build opening a newer save drops the new keys silently, as it already does for creatures and movement.
- **Load checks (Reading 9).** After every existing check, in order: L1 `dangling continuation for non-live {id:?}`, L2 `dangling dialogue for non-live {id:?}`, L3 `quest progress breaks ascending order`. The records themselves refuse unknown keys. Whether an id names authored content is the host's and `crpg-script`'s: the sim holds no campaign.
- **Transfer (Reading 10).** `transfer_entity` and `transfer_history_entity` refuse a continuation holder or a dialogue participant as `AreaError::ScriptState { entity }`, the last preflight check, because the move carries only meta, transform, creature and mover and would otherwise drop the state silently.
- **Equivalence (Reading 11).** `tests/continuation.rs` runs the spec's 500 + 500 versus 1000 comparison over `World` and `HistoryWorld` JSON; the restart through the real host file save is the `crpg-server` part (T052b).

## Sides (T157a, ADR-0029 Amendment 1)

A creature's **side** is its faction (`Side::Faction`); a creature with no faction is a side of one (`Side::Alone(entity)`), so a world in which no creature has a faction behaves, serializes and hashes exactly as before. Since T183a, whether two sides are opposed is the pairwise hostility predicate of ADR-0039 A3.6 (below): with no relations every two different sides are opposed, as before.

- **Where it lives (S-A1, S-A2).** `Combatant.faction` and `CreatureState.faction` are `Option<Ulid>`, declared last and skipped when `None`, so an unfactioned world keeps its bytes and its `state_hash`. A spawned participant takes its prefab creature document's `faction`; `register_creature` copies it into the record; entering (start member, joiner) copies the record's into the combatant; leaving and release copy the combatant's back. Nothing else writes either field.
- **Reading it (S-A3, S-A4).** `side_of(world, entity)` is the combatant's side, else the record's, else `None`; `opposed(world, a, b)` is true for two different entities that both have a side and whose sides are opposed under the encounter's pairwise hostility predicate (`Hostility::opposed`, `HOSTILE_BELOW`, ADR-0039 A3.6): a faction regards another as hostile when it has no disposition to it or the disposition is below the threshold, two different sides are opposed when either regards the other as hostile (an `Alone` side opposes every other side, and one side is never opposed to itself), so different sides are opposed unless the encounter's table puts them at peace both ways; with no encounter it is `side_a != side_b`. `fight_is_live(world)` is true when an encounter exists and two of its not-dead combatants stand on opposed sides. `opposition_stands(world)` (crate-private, T183b; it replaced `live_sides`) is that test: it takes the distinct sides of the living combatants and asks `sides_opposed` of every pair, so with an empty table it is "two or more living sides" and with a table a fight whose survivors are all at peace is over.
- **Every "two alive" rule reads "two living combatants opposed" (S-A5, T183b).** Each of these asks `opposition_stands`, never a count of sides. The sites are the action end in `perform_action`, both gates of `advance_tracked`, `rt_running` (and with it stages 2 and 3), stage 3's per-actor break and its end report, the real-time validation stages of `admit` (`Stop` and `UseAbility`), the join refusal of `join_encounter`, and the real-time end on a leave or despawn in `World::remove_combatant_tracked`. `rt_alive` is gone. The load-time real-time coherence check (timeline against living combatants) still counts combatants: it checks scheduling, not the end of a fight.
- **Nothing else changes (S-A6).** No event, history version, error variant or hosted rule was added; the host's two copies of the old count follow in T157d.
- **Hostility (T183a, ADR-0039 A3.6, F0r).** `Hostility` is the authored faction dispositions, `(from, to) -> disposition`, one table per encounter, with the engine threshold `HOSTILE_BELOW` (0). A faction regards another as hostile when it has no disposition to it or the disposition is below the threshold; two different sides are opposed when either regards the other as hostile, an `Alone` side is opposed to every other side, and one side is never opposed to itself. The first entry for a pair wins in `Hostility::new`. The table travels spec to definition to reader: `EncounterSpec.hostility` (`Option<&Hostility>`, `None` is the empty table) is copied by every start path into `CombatDefinition.hostility`, which is fixed for the encounter and dropped with it, and `opposed(world, a, b)` reads it through the crate-private `sides_opposed` (with no encounter it is `a != b`; during an encounter the table covers creature records too). `fight_is_live` and every end-of-fight gate read it through `opposition_stands` (T183b), so a fight lasts while two living combatants stand on opposed sides; tests `tests/opposition.rs` (P1-P11). Wire form: a JSON list of `{from, to, disposition}` objects strictly ascending by `(from, to)`; decode refuses a duplicate, reversed or unsorted list with `hostility entries must be strictly ascending by (from, to)` and never normalizes. Bytes: the definition writes `hostility` only when non-empty, and `definition_is_legacy` requires it empty, so a world with no relations keeps every byte, `state_hash`, `history_hash`, golden and replay; both decode arms carry the key, and an older build refuses a save that holds one (`CombatDefinitionRepr` denies unknown fields). No `CombatError`, `HistoryError` or start check is added; a relation naming a faction nobody has is inert. Contract [`tasks/T183.md`](../../tasks/T183.md); tests `tests/hostility.rs` (H1-H10).
- **Engagement (T157c, ADR-0029 Amendment 1 S3).** An encounter's authored `engage` triggers resolve at start into `CombatDefinition.engage: Vec<EngageRule>` (authored order; absent and empty both give an empty list; the one data kind, `proximity`, becomes `EngageRule::Proximity { distance }`, by a `match` with one arm per data variant so a new kind cannot compile unresolved). A non-positive distance refuses the start with `CombatError::InvalidEngage`, checked after every other start check. The list is serialized, and makes the definition non-legacy, only when non-empty; both `Deserialize` arms carry it and refuse a non-positive distance, so a definition without rules keeps its bytes and hash in both shapes. `engagement_due(world)` is the read-only test a host runs after each real-time tick: true when the encounter is real-time with no pending mode, the fight is live, and some rule holds. `Proximity` holds when two living combatants that both have movers and are `opposed` stand within `distance` horizontally (`seg_len`, integer limit; a failed `u64` conversion means the rule does not hold). The sim never chooses a mode: the host asks for the switch (T157d). Extension points are additive and none is built here: a ruleset default list when `engage` is absent (T158), kinds that read a stat (T159), script and dialogue triggers that make the same host request (T160, T161), and an `ambush` kind (T162); each ends in the one host mode request.

## Script batches (T168a)

[`tasks/T168.md`](../../tasks/T168.md) is the contract (B-1a to B-3a); ADR-0017's dated note of 2026-12-02 records the decision. A host that runs event pages (`crpg-server`, T168b) needs `&mut World` for `crpg_script::Interpreter::advance`, but invariant 11 of the history wrapper forbids a bare mutable world. `HistoryWorld::run_script` is the one door: the sim names no script type, and a batch is checked by what it changed.

- **Staged, then checked (B-1a).** `run_script(script)` clones the owned world, runs the closure on the clone and drains the clone's legacy queue. It is refused as `HistoryError::NotScriptChange`, with the closure's value dropped and the wrapper untouched, if a drained payload is anything but `Spawned`/`Despawned`; if the drained `Spawned` ids, sorted, differ from the ids live in the staged world and not the owned one; if the drained `Despawned` ids, sorted, differ from the ids live in the owned world and not the staged one; or if `World::script_only_change` is false. So each holder change is journaled exactly once and nothing is forged. A holder spawned and despawned inside one batch is refused; `advance` never does that.
- **What counts as script state (B-2a).** With no declared store (`StoreSet::EMPTY`, the bare batch's verdict), `script_only_change` is true when `transforms`, `timeline`, `rng`, `tick`, `combatants`, `combat`, `interners`, `area`, `creatures`, `movers`, `nav` and `dialogues` compare equal and every id live in exactly one of the two worlds holds a continuation there. `quests`, the continuations of ids live in both, the arena's free list and generations, and the event queue are not compared.
- **Commit (B-1a).** Each drained payload goes through `translate_legacy`, in drain order, and `commit(staged, events, staged.tick())` runs once, so a commit refusal (`SequenceExhausted`, `EventLimit`, `ByteLimit`) is returned unchanged with nothing changed and a batch that journals nothing adds no envelope. Both batches share the tail `commit_page_batch`, the bare one through `commit_script_batch` (T185, F0i-1).
- **Equal to the typed methods (B-3a).** A closure making exactly the change of `set_quest_state`, `remove_quest`, `spawn_continuation`, `set_continuation` or `despawn` of a holder leaves the wrapper byte-identical to that method's. `tick`, `tick_with_movement` and every other method are unchanged, no `World` field, serde shape, history version or golden moves, and `run_script` calls no `serde_json`.
- **Dialogue is out for now.** `dialogues` is compared, so a batch that opens one is refused; T054 widens B-2a when it needs it.
- **Tests.** `tests/script_batch.rs` covers the equality with the typed methods, each refusal (non-holder spawn and despawn, `tick`, dialogue, forged payloads), every compared field reachable through a public call, the byte-identical no-op and the refused commit. `movers` has no public `World` call that changes it alone; its comparison is checked by reading.

## Agent log

- 2026-09-06 (UTC) · opencode/muse-spark + T007 · Wrote the crate doc for the skeleton: position above core/data/rules, module map, today-vs-planned table with owners, and what consumers inherit.
- 2026-09-06 (UTC) · opencode/muse-spark + T008a · Moved the loop, advance policy and hash into Exists; recorded the governed-empty exclusion list.
- 2026-09-06 (UTC) · opencode/muse-spark + sim invariant hardening · Recorded validated World/Timeline loading and the explicit non-finite hash guard.
- 2026-09-26 (UTC) · opencode/muse-spark + T016b crate opening · Moved the combat controller, world-owned encounter state with symbolic persistence, and the Died vocabulary into Exists; recorded the live data/rules edges and ADR-0013.
- 2026-09-27 (UTC) · opencode/muse-spark + T016e invariant repair · Recorded the load-time combat coherence check and the despawn-last release semantic in the world module.
- 2026-09-27 (UTC) · opencode/muse-spark + T016f crate opening · Recorded the release operation with retained summary, the despawn-active advance rule, and content-reusing reentry in the combat module with ADR-0014.
- 2026-09-27 (UTC) · opencode/muse-spark + T017b crate opening · Recorded the primary-pool adapter rule with legacy-equivalent fixtures and held the support boundary behind its narrow ADR before source implementation.
- 2026-09-27 (UTC) · opencode/muse-spark + T017b primary implementation · Aligned the module with the as-built pools.first adapter and regressions; boundary and consumer updates remain open per tasks/T017b.md.
- 2026-09-27 (UTC) · opencode/muse-spark + T017b boundary implementation · Aligned the module with the accepted per-field gate, pinned orders, and multifault coverage; retirement stays with B3.
- 2026-09-27 (UTC) · opencode/muse-spark + T017d crate opening · Recorded the accepted multi-ability/pool/effect/turn generalization with absence-skip persistence and per-field retirement under ADR-0016 before source implementation.
- 2026-09-27 (UTC) · opencode/muse-spark + T017d implementation · Aligned the module with the as-built generalization, joint absence-skip persistence, extended coherence, deleted gate with combat_multi coverage, unchanged legacy goldens, and the user-authorized downstream mechanical fix.
- 2026-09-28 (UTC) · opencode/muse-spark + T019 implementation · Recorded the atomic same-pool affordability repair (template-order sums, checked overflow, first-failing wins) with its combat_costs coverage and unchanged per-target goldens.
- 2026-09-29 (UTC) · opencode/muse-spark + T020 implementation · Recorded the opt-in history wrapper with its transactional journal, bounded read/ack, full-wrapper hash, retained-vs-parser-memory persistence boundary, and independently generated per-target history goldens; legacy path unchanged.
- 2026-09-30 (UTC) · claude-code + T028 implementation · Recorded the shared validate_action/legal_actions surface (single validation path, pinned enumeration order, whole-failure output bound) so consumers see a read-only query with no persisted or hash change.
- 2026-09-30 (UTC) · claude-code + T027a implementation · Recorded the persisted area identity, liveness-based presence and the atomic two-world transfer producer, naming the net/host consumers that own disclosure.
- 2026-10-17 (UTC) · opencode-go/deepseek-v4.1-flash + T097 implementation · Recorded the cached journal byte total (J1) and world-only staging through `commit`, which keep every mutation O(new envelopes + world clone) with unchanged bytes, hashes, and goldens; the test-only `ENCODINGS` counter is named so the cost guard stays a count.
- 2026-10-23 (UTC) · opencode-go/deepseek-v4.1-flash + T136c · Recorded the temporary kernel-range bridge: `UnsupportedAuthored` refuses every T136b shape before placement with an unchanged world, and T137 deletes the variant, check, and suite.
- 2026-10-23 (UTC) · claude-code (Sonnet 5.5) + T138a · Recorded the per-encounter mode, RT clock, standing orders, mode requests and the two RT tick stages with their load checks, so readers know TB-only worlds are byte-identical and where history v2 (T138b) will attach.
- 2026-10-24 (UTC) · claude-code (Sonnet 5.5) + T138b · Recorded history v2: the lazy sticky version upgrade, the three new events and facts, the tick emission order, the v1 loader rejections and the v2 golden, so readers know TB-only histories still write version 1.
- 2026-10-24 (UTC) · claude-code (Sonnet 5.5) + T137a · Replaced the bridge section with the kernel-range section: what executes now, the `Int`-only rule, the per-operation stat reads, the start order and the new mid-fight evaluation stage, so readers know T137b still owns `Opposed`, damage dice, initiative and tags.
- 2026-10-24 (UTC) · claude-code (Sonnet 5.5) + T137b · Removed the remaining bridge text and recorded the `Opposed` draw order, damage dice, rolled initiative and tag carriage with the `TooManyTags` bound, so the kernel-range section describes the whole executed surface.
- 2026-10-24 (UTC) · opencode-go/beam-free + T137c · Added the surface golden paragraph and the pinned seed-42 schedule/example/test/baseline, so the generalized surface has a per-target golden with a hand-written value oracle.
- 2026-10-30 (UTC) · claude-code/sonnet-5.5 (implementer) + T139a1 · Recorded the creature store, registration, load checks and the `PlacementInUse` transfer check, and marked the start/release lifecycle as T139a2's, so readers do not look for write-back that does not exist yet.
- 2026-10-30 (UTC) · claude-code/sonnet-5.5 (implementer) + T139a2 · Recorded the start/release lifecycle, the removed tag-carriage gate and P1, replacing the "deferred to T139a2" notes, so the document matches the code.
- 2026-11-07 (UTC) · claude-code/sonnet-5.5 (implementer) + T139b1 · Recorded members at start (`Entrant`, M0-M8, member initiative and publication) in the creature-records section, so a reader finds the start-time half of T139b before the join and leave half lands.
- 2026-11-07 (UTC) · claude-code/sonnet-5.5 (implementer) + T139b2 · Recorded joining (J1-J11, the three schedules, `pending_joins`), leaving (V1-V4, the shared `remove_combatant_tracked`) and the B31 comparison in the creature-records section, so the join and leave halves of T139b are described where the start half is.
- 2026-11-07 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T139c · Recorded the `Joined`/`Left` events, the three journaled wrapper methods and their emission order, and that records never upgrade the history version (D12), so the history section matches the code.
- 2026-11-09 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T036a · Added the Movement section: the `Fx16_16` positions with their `f32` mirror, the nav-host-sim data flow, `Mover`/`World.movers`/`World.nav`, creation, the four operations, transfer and load rules L1-L12, with stage 4 and the turn-based move named as T036b and T036c.
- 2026-11-09 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T036b · Added stage 4 to the tick order, the facts reader, the three W3 call sites of `stop` and the movement golden to the Movement section, and removed the note that a route does not advance.
- 2026-11-09 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T036c · Added the turn-based move, `TurnMovement` on the definition, history version 3 and the `history_v3` golden to the Movement section, and moved the history version statements to 3.
- 2026-11-10 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T149b · Added the ability-range paragraph to the movement section: the persisted field and legacy rule, `within_range`, the last admission stage and the X3 retention of an out-of-range RT order.
- 2026-11-14 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T143b · Added the action-preview section: the exact `PreviewCount`, the three counting algorithms with their cost formulas and the two scoped dead-code allows T143c removes, so the next package reads what exists before `preview_action` lands.
- 2026-11-14 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T143c · Extended the action-preview section with the policy and scope, the limit and its part order, the rows and damage and the read-only guarantee, and dropped the dead-code-allow bullet T143c made false.
- 2026-11-20 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T052 · Added the script, dialogue and quest state section and the `continuation` module bullet, so readers know the sim stores and counts down waits, dialogues and quests and never resumes, walks or transitions them.
- 2026-11-22 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T157a · Added the Sides section: faction on combatants and records, `side_of`, `opposed`, `fight_is_live`, and the sites where every "two alive" rule now reads "two sides", so a later reader finds one end-of-fight rule.
- 2026-11-22 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T157c · Rewrote the `set_route` sentence for the head-less turn-based survivors and added the engagement paragraph to Sides (rules, `engagement_due`, `InvalidEngage`, the legacy shape, the extension points), so a reader finds where a fight starts by itself and what the sim leaves to the host.
- 2026-12-02 (UTC) · claude-code/sonnet-5.5 (implementer) + T168a · Added the Script batches section: the staged-then-checked `run_script`, the compared fields and the commit rule, so the server task that calls it reads what the sim guarantees.
- 2026-12-22 (UTC) · opencode-go/deepseek-v4.1-flash + T180 · Added "The combat module (S1)": the 11-file map of `src/combat/` and the three split rules (private-field types in `mod.rs`, only `pub(super)` widens, a new file is a `mod` and glob line), so the layout has one authoritative map after the move from `combat.rs`.
- 2026-12-22 (UTC) · opencode/deepseek-v4.1-flash-free + T208 · Recorded that combat children import by name from the defining module, only `mod.rs` re-exports and test modules glob, and `combat_production_imports_are_explicit` guards it, so the split's explicit-import convention is not reverted by a new child.
- 2026-12-22 (UTC) · opencode-go/deepseek-v4.1-flash + T181a · Named `entity_view` in the `view.rs` row and recorded that the action plan builds through it, so readers find the single rules-view builder after the extraction.
- 2026-12-22 (UTC) · opencode-go/deepseek-v4.1-flash + T181b · Added the `rules_view.rs` row and the "Rules view of a record" section with the three view parts, the two sources and Readings 3, 6, 7, 8 and 13, so the public record view has one documented shape.
- 2026-12-22 (UTC) · opencode-go/deepseek-v4.1-flash + T181c · Added the check paragraph to the rules-view section (Reading 12): `roll_check` resolves on `CHECK_ROLL_STREAM` only and a refusal changes nothing, so saves that carry the durable stream id stay understood.
- 2026-12-23 (UTC) · opencode-go/deepseek-v4.1-flash + T209 · Added "The history module (S2)": the six-file map of `src/history.rs` and `src/history/` and the three split rules (private-field structs in the parent, only `pub(super)` widens, explicit imports guarded), so the move-only split has one authoritative map.
- 2026-12-23 (UTC) · claude-code/sonnet-5.5 (implementer) + T182a · Extended "History v2" with version 4, the `Operation` payload, its two bounds and the `max(version, required)` upgrade, and the loader's version-4 rule, so the journal format is recorded before its first producer (T182c).
- 2026-12-23 (UTC) · claude-code/sonnet-5.5 (implementer) + T182b · Added the "Operations (T182, ADR-0039 A1.1–A1.6)" section: the registry, its fault order, steps 1–2 and the stores and scopes, so T182c–e extend one recorded shape.
- 2026-12-23 (UTC) · claude-code/sonnet-5.5 (implementer) + T182c · Added the staged-apply, unit-budget and store-comparison paragraphs to "Operations" and the `history/apply.rs` row of the S2 file map, so the step 4–7 path and its refusal order are recorded before the combat built-ins route through it (T182d).
- 2026-12-23 (UTC) · claude-code/sonnet-5.5 (implementer) + T182d · Added the combat-built-ins paragraph to "Operations" (the three ids, `apply_combat`, the unchanged journal, `perform_action` through the path), the `builtins.rs` and `tests.rs` rows and the `apply.rs` row update, so the combat route has one recorded shape.
- 2026-12-24 (UTC) · claude-code/sonnet-5.5 (implementer) + T182e · Added the `rest.take` paragraph to "Operations" and updated the `mod.rs`, `builtins.rs` and `context.rs` rows, so the first handler built-in and its refusal order have one recorded shape.
- 2026-12-24 (UTC) · claude-code/sonnet-5.5 (implementer) + T183a · Rewrote the "Sides" opening sentence and added the Hostility paragraph (the predicate, the spec-to-definition-to-`opposed` carriage, the wire form and the skip-when-empty byte rule), so the sim's one reader of faction relations has a recorded shape before the AI and `crpg-game` parts follow.
- 2026-12-24 (UTC) · claude-code/sonnet-5.5 (implementer) + T183b · Rewrote the Sides bullets that said "two sides" (S-A4, S-A5) and the Hostility paragraph's "still count sides" sentence to name `opposition_stands`, so a reader finds one end-of-fight test that follows the encounter's hostility table.
- 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T183b review fix · Corrected the Sides "Reading it" clause so `opposed` is the pairwise hostility predicate (`Hostility`, `HOSTILE_BELOW`: different sides are opposed unless the table puts them at peace both ways; same side never), not "sides differ", and added the P11b every-pair test, so the doc matches T183a and the pair scan is pinned.
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T184a · Rewrote "Stores and scopes" for the sixteen stores, `CampaignVariables` and the 32-bit set, and added the `src/campaign.rs` row, so the store vocabulary and campaign state have one recorded shape.
- 2026-12-25 (UTC) · claude-code/sonnet-5.5 (implementer) + T184b · Added the "The campaign" section (areas keyed by their own area with one unbound, no loaded mark, refusing `restore`, the wire form and the hash stream) and extended the `src/campaign.rs` row, so the container and its AT10 hash have one recorded shape.
- 2026-12-25 (UTC) · claude-code/sonnet-5.5 (implementer) + T184c · Added the staged-campaign-state and joint step-6 paragraph to "Operations" and extended the `context.rs` and `campaign.rs` rows, so the AT26 publish-after-commit rule and `Campaign::apply_operation` have one recorded shape.
- 2026-12-25 (UTC) · claude-code/sonnet-5.5 (implementer) + T184d · Added the `area.travel` paragraph to "Operations", a sentence to "Area identity and explicit transfer (T027a)" and the new items to the file table, so the one campaign built-in, its refusal order and its journal have one recorded shape.
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T184e · Added the A2.6 scope-sites paragraph and the `world.rs`, `area.rs` and `scope_guard.rs` rows, so the seven wildcard-free destructures, the transfer classification and the source guard have one recorded shape.
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T185 · Added the "Quest reads and the script batch" paragraph, moved the A2.6 script site to `CampaignState::script_only_change`, extended the `src/campaign.rs` row and named the shared tail, so the sole-area reads, `StagedState`, the publish-after-commit batch and `commit_script_batch` have one recorded shape.
- 2026-12-26 (UTC) · claude-code/sonnet-5.5 (implementer) + T191a · Added the "Page operations (F0i-1)" paragraph and rewrote the three sentences it made false (the shared-tail sentence of the T185 paragraph, B-2a's verdict and B-1a's tail), and named the new items in the file table, so the batch and plain states, the mark, `stage_entry` and `commit_page_batch` have one recorded shape.
- 2027-01-02 (UTC) · claude-code/sonnet-5.5 (implementer) + T204r3 · Added the `combat.release` paragraph to "Operations" and the new names to the `mod.rs` and `builtins.rs` rows, so the built-in that closes an ended fight, its refusal order and the server-only list have one recorded shape.
