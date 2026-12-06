# R2: change-impact trace of four tier-1 mechanics

Question (README, pass R2): what engine code must change to add a new
mechanic? Four tier-1 mechanics are walked through today's seams, from player
input to the editor, with the closed point at each layer. The result is the
minimum set of seams that would turn those four additions into data or
registrations.

Checked at `b2c1e44` on `mgr/session-126-batch` (read only; nothing was
built or run). ADR-0039 was read from `git show task/T170:docs/adr/0039-crpg-range-and-scope.md`
(Proposed). Findings 2.1, 2.2, 3.1 and 3.5 of
[00-external-review-evaluation.md](00-external-review-evaluation.md) are the
starting claims; this pass re-derives them from the code and corrects one
(S3 below).

Citation form: `path:line` from the repository root; `crates/` is dropped from
paths. "Tags" on every required change:

- **H** changes `state_hash` / `history_hash` for a world that uses it
  (`crpg-sim/src/hash.rs:37-49` hashes the whole `World` JSON;
  `crpg-sim/src/history.rs:1297` hashes the wrapper).
- **V** changes a persisted shape: `World`, the history wrapper, the
  checkpoint (`crpg-server/src/checkpoint.rs`) or the host save
  (`crpg-server/src/save.rs:50`, `HOST_SAVE_VERSION = 1`).
- **P** changes the wire: a new tag, a new code, or a new protocol version.
- "S-set" = any of H, V, P.

## Verdict in ten lines

1. Critical: there is no non-combat operation path. Every player verb is
   `CombatAction` (3 variants) / `IntentBody` (7) / host `Intent` (5);
   rest, equip and a persuade check each need edits in 8 or more places in 7
   crates and a new protocol version (v5), because v4 is frozen by policy.
2. Critical: there is no campaign scope. Quests live in the per-area `World`;
   variables have a declared scope and no run-time store; the only
   area-to-area primitive carries four components and has no host caller; a
   save holds one area. M4 cannot be done at all today.
3. High: the page vocabulary is closed in three places that a Rust "extra"
   cannot widen: `PageEffect` has one variant, the host feeds pages only
   deaths, and checks are read-only booleans. An X3 extra can change quests
   and nothing else.
4. High: rules evaluation outside an encounter does not exist (stats on a
   record, a roll with no combat). M2 and M3 both need it.
5. High: the client bridge is closed to new verbs and new columns, and shows
   one pool of the facts it already receives.
6. High: facts replicate per entity in five families only; nothing at campaign
   scope (quests, variables, clock) reaches a client.
7. Medium: the host's accept/capture path takes `&CombatAction` as evidence
   for every accepted intent, with a synthetic `Stop` standing in for pause,
   mode and move.
8. Medium: three silent-default hazards when a field is added:
   `World::script_only_change` (new field is script-writable by omission),
   `transfer_entity` (new per-entity store is dropped on transfer), and
   `crpgc check` (extras and `RestId` are not judged before host start).
9. Medium: pages are host state, never saved, and not rebound after a
   restore; the dedicated server never binds them (R0 3.6).
10. The minimum fix is six seams, two of them new state (S1 operation path,
    S2 campaign scope) and four enabling (S3 decision: no second custom store,
    S4 rules view of a record, S5 registration with declared surfaces, S6
    facts and bridge columns). Every one is absence-compatible, so no existing
    golden needs re-baselining if S1 migrates `CombatAction` behaviour-
    preserving first.

---

## 1. The common spine

Every tier-1 mechanic walks the same path. These are the closed points; each
mechanic's table below lists only what it adds at them.

| Layer | Closed point today | Where |
|---|---|---|
| Client verbs | one GDExtension function per verb: `declare_move`, `move_to`, `halt`, `submit_option`, `request_mode`; options are typed as the frozen v1 `IntentBody` (2 variants) | `crpg-godot/src/shell.rs:144-230`; `crpg-godot/src/core/client_v4.rs:23`, `:261-266`; `crpg-net/src/protocol.rs:269-279` |
| Client columns | `view` rows are fixed columns (names, sides, placements, health, movement); of every replicated fact the bridge reads one pool (`movement_pool`) | `crpg-godot/src/core/client_v4.rs:496-560`, `crpg-godot/src/shell.rs:263-410` |
| Client scenes | four fixed scenes, no dialogue, inventory, rest or sheet UI (grep of `apps/client/scripts` and `crpg-godot/src` for dialogue/inventory/equip finds none) | `apps/client/scenes/`, `apps/client/scripts/` |
| Intent wire | v3 tags 0-5, v4 tag 6; v1-v3 frozen, v4 "a new explicitly selected version, no negotiation", and "a new code needs a new version" | `crpg-net/src/protocol_v3.rs:43-53`, `protocol_v4.rs:3-14`, `:30` |
| Delta wire | v3 tags 0-20, v4 tags 21-22; closed `DeltaOp` | `protocol_v3.rs:59-77`, `:753-891`; `protocol_v4.rs:32-34`, `:155-174` |
| Rejection codes | closed `RejectionCode` 1..=30 | `protocol_v3.rs:525-586` |
| Fact families | five, closed: pools, effects, order, stats, tags; per-entity only | `protocol_v3.rs:387-399`; `crpg-net/src/facts_v3.rs:41-86` |
| Codec | one encode and one decode match per version | `crpg-net/src/codec_v4.rs:181-262` (intent), `:278-372` (ops); `codec_v3.rs:595-673` (fact set), `:789-1049` (ops) |
| Client replica | one apply match per version | `crpg-net/src/replica_v3.rs:260-360`, `replica_v4.rs:178-187` |
| Host intent | closed `Intent` (5), resolved per intent in `resolve_v3`; executed in one `admit` match | `crpg-server/src/host.rs:904-915`, `:6864-6911`, `:2513-2598` |
| Host evidence | `commit_accepted`, `capture_accepted`, `involved_entities` take `&CombatAction`; non-combat intents invent `CombatAction::Stop` as evidence | `host.rs:2856-2862`, `:2906-2912`, `:2507-2512`, `:7118-7133` |
| Host refusal | `HostError::Combat(CombatError)`; v3 code table maps nine `CombatError` variants, the rest become `IllegalAction` | `host.rs:664`, `:6981-6994`, `:6998-7004`, `:7008-7040` |
| Host options | `legal_intents` is "active combat head only"; `legal_body` maps 3 `CombatAction` variants | `host.rs:1212-1256`, `:7092-7114` |
| Host publication | exhaustive matches over `HistoryEvent` for v2 and v3 candidates; facts re-read from `World` per page by `read_world` | `host.rs:7228-7285`, `:7293-7321`; `crpg-server/src/host_v3.rs:383-496` |
| Host script pass | pages bound as host state; the pass hands the interpreter `Died` events only | `host.rs:1040-1045`, `:1165-1178`; `crpg-server/src/host/pages.rs:48-65`, `:87-118` |
| Sim action | `CombatAction` (3), `CombatError`, `admit` (starts with `NoEncounter`), `perform_action_tracked` | `crpg-sim/src/combat.rs:1069-1089`, `:1119`, `:3635-3645`, `:3981-3992` |
| Sim state | one `World` per area; fixed set of stores; absence-skipped serde | `crpg-sim/src/world.rs:70-126` |
| Sim journal | closed `HistoryEvent` (12), version upgrade by event kind, one `commit` funnel | `crpg-sim/src/history.rs:90-173`, `:175-192`, `:1214-1277` |
| Sim script seam | `HistoryWorld::run_script` accepts script-state changes only; everything else is `NotScriptChange` | `history.rs:748-790`, `world.rs:1452-1481` |
| Rules | open: `RefreshEvent::Rest`, `SourceRef { kind: String }`, `resolve` with a caller-named stream | `crpg-rules/src/resource.rs:53-72`, `modifier.rs:41-46`, `resolution.rs:272-352`, `:480` |
| Script | `PageEffect` (1 variant), 2 trigger kinds, bool-only read-only checks | `crpg-script/src/pages.rs:32-40`, `:45-70`; `interpreter.rs:226-250`, `:1247-1311`, `:1012-1036` |
| Data | `Document` (22 variants), `ObjectKind` (19), `Trigger` (11), `NodeBody` (8), `DataValue` (8) | `crpg-data/src/document.rs:505-575`, `loader.rs:10-48`, `ir.rs:76-120`, `:139-190`, `types.rs:163-186` |
| Editor | `create` kinds are a closed list of 18 with a per-kind member table; crpg-edit may depend on core, data, rules only | `crpg-edit/src/intent/recipes.rs:28-50`, `:532-551`; `tools/lint/deps.py:61` |

Note on counts: R0 counts 7 `NodeBody` variants; the enum at `ir.rs:139-190`
has 8 including `Check`.

Cost of one wire generation, measured: the v4 files are 3,634 lines in ten
files across three crates (`crpg-net/src/{codec,movement,outbox,pool,positions,projection,protocol,replica}_v4.rs`
2,574 lines, `crpg-server/src/host_v4.rs` 355, `crpg-godot/src/core/client_v4.rs`
705). A v4 session is "a v3 session plus `V4State`" (`host_v4.rs:1-10`), so each
version adds a layer rather than replacing one.

---

## 2. M1: a rest operation

Player asks to rest; OnRest pools refill; a clock advances.

### 2.1 Path and required additions

| Layer | Required addition | Cite | Tags |
|---|---|---|---|
| Client | a `rest` `#[func]` and a client send path like `request_mode`; the options list cannot carry it (`Offered.body` is v1 `IntentBody`) | `shell.rs:223-230`, `client_v4.rs:305-316`, `:261-266` | P |
| Client | a rest control in a scene; none exists | `apps/client/scripts/*` | none |
| Protocol | new v5 intent `Rest { kind }` (tags 0-6 are taken), its encode/decode, a v5 replica, pool, outbox and projection set; a new rejection code for "cannot rest now" needs the new version (v4 reuses codes only) | `protocol_v4.rs:13-14`, `:30`, `codec_v4.rs:181-262` | P |
| Protocol | pool values already replicate for creature records (`host_v3.rs:445-464`); the bridge reads only the movement pool, so the HUD needs columns | `client_v4.rs:523-538` | none |
| Host | `Intent::Rest`; arm in `resolve_v3`; arm in the `admit` execution match; evidence type for `commit_accepted`; a `HostError` and code-table row for the refusal; a trusted `host_rest` like `host_action` | `host.rs:904-915`, `:6883-6909`, `:2513-2598`, `:2856-2862`, `:6981-6994`, `:5026-5052` | P |
| Host | the rest must journal at least one event: a mode request journals nothing "so it makes no record" (`host.rs:5057-5059`) and capture and v3 pages are built from the journaled range (`host.rs:2921-2931`); I did not trace whether a zero-event v3 page is still published | `host.rs:5054-5077` | V |
| Sim | `rest(world, scope, rest_id)`: needs `creatures_mut` (crate-private) and, for combatants, the pool refresh pattern already used for turn and round; refuse during an encounter with a new error | `world.rs:1252`; `combat.rs:4568-4570`; `combat.rs:1119` | H |
| Sim | the clock: `World` has only `tick`; `advance_tick` is crate-private; ADR-0039 GD10 wants a game-time counter. New field, absence-skipped | `world.rs:77`, `:1188`; ADR-0039 GD10 | H V |
| Sim | `HistoryWorld::rest` and a `HistoryEvent::Rested`; mark it with a wrapper version (pattern: `is_v2` / `is_v3`, upgrade on first journaling); update the loader's variant list | `history.rs:90-173`, `:175-192`, `:1261-1272`; the hand-written event deserializer has one visitor per variant (`:2081` onward), so a new variant needs its own | V |
| Sim | `convert_refresh` already maps `OnRest` to `RefreshTrigger::OnRest`; nothing ever delivers `RefreshEvent::Rest` | `combat.rs:1452-1456`; grep: no `RefreshEvent::Rest` in `crpg-sim` | none |
| Host publication | one arm each for the new `HistoryEvent` in the v2 and v3 candidate matches; v5 candidate and `DeltaOp` if the client should hear "rested" | `host.rs:7228-7285`, `:7293-7321` | P |
| Host checkpoint | the capture journal is validated against the authority; the one variant-aware site is the `ActionResolved` check | `checkpoint.rs:437` | V |
| Rules | none. `RefreshEvent::Rest(RestId)` and `ResourcePool::refresh` exist | `resource.rs:31`, `:69`, `:206-210` | none |
| Data | there is no document that declares a rest: `RestId` is a bare ULID, `validation.rs` has no `OnRest` check, `ObjectKind` has no rest. ADR-0039 F2 adds the family (kinds, refresh, recovery, clock cost): a `Document` variant, a schema tag with a registered migration entry or an additive field (D32c), `ObjectKind`, validation | `crpg-data/src/combat.rs:195-208`, `loader.rs:10-48`, `document.rs:505-575` | none |
| Script | page action `rest.take`: a `PageEffect::Rest`, an `apply_effect` arm, and relaxing `script_only_change` (it compares `creatures` and `tick`, so a refill is `NotScriptChange`) | `pages.rs:32-40`, `interpreter.rs:1135-1175`, `world.rs:1452-1465`, `history.rs:761-782` | none |
| Script | a "rested" trigger: `ScriptEvent`, `TriggerMatcher`, `check_trigger`, `page_events` (death only today); `Trigger::Custom { id }` exists in data and is refused at host start | `interpreter.rs:168-184`, `:226-250`, `:1305-1309`; `host/pages.rs:48-65`; `ir.rs:115-119` | none |
| Persistence | pools and tags of a record already serialise, so the refill is saved and hashed without change; only the clock field is new | `creature.rs:49-66` | (above) |
| Editor | a rest document kind needs a `KINDS` entry, a `takes` row and a recipe; setting `pools[].refresh` is a pointer `set` | `recipes.rs:28-50`, `:532-551` | none |

### 2.2 Could a game creator do it today without editing an engine crate?

**No.** Data can declare an `OnRest(RestId)` pool and it is accepted, then
never refilled (`combat.rs:1456`; ADR-0039 "Still narrow"). The Rust route
does not help either: a registered extra action returns `Vec<PageEffect>` and
`PageEffect` has one variant, `SetQuestState` (`pages.rs:32-40`), so even an
X3 handler cannot write a pool. The binding route (`ActionBindings`) returns
`CombatAction`s and requires an active-turn actor
(`bindings.rs:48-49`, `:419`), so it is combat-only.

Missing: a player-reachable, non-combat verb; a sim function that delivers
`RefreshEvent::Rest`; a campaign clock; a rest declaration in data.

---

## 3. M2: equip an item with a while-equipped stat effect

### 3.1 Path and required additions

| Layer | Required addition | Cite | Tags |
|---|---|---|---|
| Client | equip and unequip verbs, an inventory screen, an equipment column; none exist | `shell.rs:144-230`; `apps/client/scripts/*` | P |
| Client | effective stats on screen: the host projects BASE attributes only (`stat_facts(state.attributes(), state.fixed())`), so a modifier from equipment would not reach the client | `host_v3.rs:442`, `:462`, `:499-514` | P |
| Protocol | v5 intents `Equip { item, slot }` and `Unequip { slot }`; a sixth fact family `equipment`, its codec, its mask flag and its fact row | `protocol_v3.rs:387-399`, `codec_v3.rs:595-673`, `facts_v3.rs:41-86`, `host_v3.rs:420-464` | P |
| Host | the same host additions as M1, plus an `EntityFactGrant` flag for equipment and the grant builders that construct that struct (`crpg-godot` and the dedicated binary both build it) | `host.rs:271-280`; `crpg-godot/src/core/mod.rs:772-783` | P |
| Sim state | `CreatureState.equipped` (the struct is `deny_unknown_fields`, so an absence-skipped field is needed; as part of `CreatureState` it also survives `transfer_entity`) and the same on `Combatant`, with the entry and exit conversions that move attachments (suspend and re-attach) | `creature.rs:47-66`; `combat.rs:2750-2796`; `area.rs:176-215` | H V |
| Sim effects | a lifetime other than `duration_rounds ≥ 1`: today `EffectDefinition.duration_rounds` is required nonzero (`InvalidEffect`), `AttachedEffect.expires_round: u32` is the only lifetime, and a suspended attachment must hold `remaining_rounds ≥ 1` or the world refuses to load | `combat.rs:193-199`, `:458`, `:2031`; `world.rs:252-260` | H V |
| Sim assembly | the modifier view reads `combatant.attached` only; equipment modifiers and tag grants are a new source in `view_modifiers` and `combatant_tags` | `combat.rs:3275-3306`, `:3315-3341` | H |
| Sim spec | `CombatDefinition.effects` holds only effects referenced by an ability; item effects must be added to `EncounterSpec` and to every assembler (Godot authority and the CLI) | `combat.rs:2000-2010`, `:1019-1034`; `crpg-godot/src/core/authority.rs:839`; `crpg-cli/src/combat_apply.rs:276` | V |
| Sim, outside fights | effective stats of a record: "only `Int` stats execute, and only inside an encounter; a creature record holds base values only" | `docs/architecture/crpg-sim.md:191`; ADR-0039 "Still narrow" | none |
| Sim | `HistoryWorld::equip`, `HistoryEvent::Equipped`/`Unequipped` | `history.rs:90-173` | V |
| Rules | none: `SourceRef.kind` is an open string and the sim already uses it for effects (`EFFECT_SOURCE_KIND`) | `modifier.rs:41-46`; `combat.rs:3253` | none |
| Data | `Item` gains `slot` and `equip_effects` (additive optional fields at `crpg.item/2` per D32c, or `/3` with a migration); `Ruleset` gains slots; `Effect` gains a lifetime variant; `Creature.inventory` stays a list of ids (no instance state, ADR-0039 GD9) | `document.rs:141`, `:151-173`, `:519`; `crpg-data/src/combat.rs:340-365`, `:370-420` | none |
| Script | page action `item.equip` and trigger `ItemAcquired` (the trigger exists in data and is refused) | `ir.rs:113-114`; `interpreter.rs:1305-1309` | none |
| Persistence | absence-skip keeps old saves loading; a newer save does not load in an older build (`deny_unknown_fields` on `CreatureState`) | `creature.rs:48` | V |
| Editor | `item` takes only `as, slug, name, set`; new members need a `takes` row; `set` by pointer reaches new fields only if the schema-driven forms support the field type (not checked) | `recipes.rs:532-551` | none |

### 3.2 Could a game creator do it today without editing an engine crate?

**No.** An item can carry stats, tags and a model in data (`document.rs:151-173`)
and a creature can list item ids (`document.rs:141`), and nothing reads either:
no sim, server, net or script code touches `inventory` or `Item` except the
page-subject tag lookup (`crpg-script/src/campaign.rs:66`). Effects cannot be
permanent. There is no equip operation, and no X3 path to add one (M1 reasoning).

Missing: slots and equipped state, a permanent or conditional effect lifetime,
a modifier source for equipment, stat evaluation of a record outside a fight,
an equip operation, equipment facts.

---

## 4. M3: a non-combat skill check from a dialogue choice

### 4.1 Path and required additions

| Layer | Required addition | Cite | Tags |
|---|---|---|---|
| Client | a dialogue screen and a choose verb; `submit_option` handles combat options only | `shell.rs:179-184`; `apps/client/scripts/*` | P |
| Protocol | v5 `Choose`/operation intent; dialogue facts (node, choices) to the participant; a result op. `ActionResolved` carries actor, target, ability, outcome and damage and is combat-typed | `protocol_v3.rs:812-823` | P |
| Host | open and close dialogue are history methods with no non-test caller anywhere in the workspace (grep over `crates/` outside tests finds none); the host needs a dialogue operation, a choice resolver and legal choices | `history.rs:684-720`; `host.rs:1212-1256` | P V |
| Host/script | nothing executes `DialogueBody::on_select` calls: the interpreter runs `EventGraph` nodes only; `NodeBody::Condition`/`Branch` are refused at start; `Trigger::DialogueNode` is refused | `document.rs:260-272`; `interpreter.rs:598-607`, `:1011-1129`, `:1305-1309` | none |
| Sim roll | the sim's only roll path is `resolve_use`, which needs `combat.definition`, combatants and an interned roll tag, on the fixed stream `combat.roll`; `admit` fails `NoEncounter` first | `combat.rs:4090-4170`, `:60`, `:3645`; `world.rs:306-310` | H V |
| Sim view | actor stats and tags for a record outside a fight (S4) | `combat.rs:3396-3590`; `creature.rs:80-86` | none |
| Sim | `HistoryEvent::CheckResolved`; the draw advances `World.rng` (serialised and hashed) | `world.rs:76`; `history.rs:90-173` | H V |
| Rules | none. `resolve(request, context, rng)` is pure and `RollRequest.stream` is a caller-named string | `resolution.rs:281-300`, `:480` | none |
| Data | the check definition: `Ability` carries `cost`, `ends_turn`, `damage`, `requires_target` and a combat outcome table; `DefenseWire::Constant(i32)` gives a fixed DC. Either an additive flag on `Ability` or a `check` kind. Dialogue conditions are opaque strings (typed conditions are F8) | `crpg-data/src/combat.rs:233-256`, `:649-706`; `document.rs:250`, `:265` | none |
| Script | a roll must be an effect (handlers see a read-only context and cannot draw RNG: `PageContext` has no `rng_mut`; `InvocationContext` documents the same as `compile_fail`), so `PageEffect::RollCheck`; its outcome must be stored for the next `Check` node, which needs M4's variable store; branching on outcome bands needs `Branch`, which is refused | `pages.rs:45-61`; `bindings.rs:89-103`; `interpreter.rs:598-607` | H V |
| Persistence | dialogues and RNG are already in `World` and saved | `world.rs:121-122`, `:76` | none |
| Editor | `dialogue-choice` can be created; its `on_select` calls are raw `ActionCall` data, and `crpg-edit` cannot link `crpg-script` or `crpg-sim` to learn a vocabulary (`deps.py:61`), so the vocabulary must arrive as data | `recipes.rs:28-50`, `:1048`; `deps.py:61` | none |

### 4.2 Could a game creator do it today without editing an engine crate?

**No.** The check can be described in data (an `Ability` with a constant
defence and a self-target) but cannot run: the only roll is inside an
encounter and the dialogue has no executor. Success could be recorded as a
quest state with the existing `quest.set` page action, but there is nothing
to call it from a roll.

Missing: a dialogue executor (T054), a non-combat roll with the ruleset's
resolution, a result store, a page effect that rolls, a client dialogue
screen, facts and wire for all of it.

---

## 5. M4: campaign state that survives leaving an area, in the save and the hash

### 5.1 Path and required additions

| Layer | Required addition | Cite | Tags |
|---|---|---|---|
| Client | show quest and variable state; nothing replicates it | `protocol_v3.rs:387-399`, `facts_v3.rs:86`, `:379` | P |
| Protocol | v5 campaign-scope facts (variables, quests, clock) behind a grant; the existing grants are per-entity booleans plus encounter and host flags | `host.rs:271-296`, `facts_v3.rs:86-99` | P |
| Host | one `HistoryWorld` per host: `Host.history` is used 75 times in `host.rs`; there is no area-change operation; a travel needs a host operation, a page action and a client area change (ADR-0039 F11) | `host.rs:1000`, `:1058`; `docs/reviews/architecture-2026-12/00-external-review-evaluation.md` finding 3.1 | V |
| Host | pages are host state, never saved, `None` after a restore; a loaded save must be rebound by the caller or quest and variable pages stop running | `host.rs:1040-1042`, `:1165-1178` | none |
| Sim state | quests are in the area `World` (`quests: Vec<QuestProgress>`); a campaign object "does not exist yet"; the new store and its carry on travel | `world.rs:64-68`, `:123-125`, `:1393-1413`; `continuation.rs:44-51` | H V |
| Sim travel | `transfer_history_entity` copies `EntityMeta`, `Transform`, `CreatureState` and `Mover` only, and refuses a holder of a continuation or dialogue (`ScriptState`); its only references are its own definition and the `lib.rs` export | `area.rs:176-215`, `:219-260`, `:72`, `:156`; `lib.rs:37` | V |
| Sim guard | `script_only_change` lists the fields a script batch may not touch; `quests`, `continuations` and the arena are absent from the list, so a new field is script-writable unless it is added | `world.rs:1452-1481` | V |
| Data | variables have a declared type and scope (`Campaign`, `World`, `Area`, `Graph`) and no run-time reader: the only users outside `crpg-data` are `crpg-edit` recipes and tests | `types.rs:211-256`, `document.rs:81`, `:485-495`; grep for `VarDecl`/`VariableScope` | none |
| Data | the sim must not resolve authored ids (`continuation.rs:11-12`), so the declared-type check lives in the registry layer, not in the store | `continuation.rs:11-12` | none |
| Script | `var.set` page action, `var.is` check, `PageEffect::SetVariable` with an `apply_effect` arm and a fault; `VariableScope::Graph` cannot work (a script keeps no state between calls, ADR-0039 X2) and must be refused at check time | `pages.rs:32-40`, `interpreter.rs:1135-1175`; ADR-0039 X2 | H V |
| Persistence | the checkpoint wraps one `HistoryWorld`; the host save header names one campaign and `HOST_SAVE_VERSION = 1`; area-scoped state of an unloaded area has nowhere to live | `checkpoint.rs:112`, `:124`; `save.rs:14-22`, `:50` | V |
| Hash | hashing is `blake3(serde_json(World))`; a field in `World` is hashed and saved with no extra code | `hash.rs:37-49` | H |
| Editor | `create variable` always writes `VariableScope::Campaign`; a scope member is not in the recipe; `on` pages are not compiled on this branch (T103f unmerged) | `recipes.rs:1685-1760`, `:1744`; `intent/mod.rs:599-609` | none |

### 5.2 Could a game creator do it today without editing an engine crate?

**Partly, and only inside one area.** A quest state set by the built-in
`quest.set` page action is in `World.quests`, so it is checkpointed and
hashed (`world.rs:123-125`, `hash.rs:46-47`). It does not survive leaving the
area: there is no host path that switches area, and the one sim primitive for
moving between worlds copies four components and no quests. Variables cannot
be set or read at all. Nothing is replicated to clients. After a load, pages
are unbound (`host.rs:1040-1042`), and the dedicated server never binds them
(R0 3.6).

Missing: a campaign scope, a travel transition that carries it, a variable
store, replication, save coverage for more than one area, and rebinding.

---

## 6. Findings

| # | Sev | Finding | Evidence | Recommendation |
|---|---|---|---|---|
| F1 | critical | **No non-combat operation path.** Each mechanic needs edits in client, net (new version), host, sim, history, script, data, editor: more than 8 sites in 7 crates. The existing generic seam, `run_script`, is limited to script state by `script_only_change`. Combat is the only typed path (`CombatAction` is named in 15 files, tests included) | spine table; `history.rs:748-790`; `world.rs:1452-1481`; `CombatAction` count by grep over `crates/` | S1 |
| F2 | critical | **No campaign scope.** M4 is unbuildable; M3's result store depends on it | §5; `world.rs:64-68`; `area.rs:176-215`; `host.rs:1000`; `save.rs:50` | S2 |
| F3 | high | **Page vocabulary is closed three ways.** `PageEffect` has one variant; 2 of 11 triggers run and the host feeds only `Died`; checks are read-only booleans. A Rust extra can change quests only. Extras are declared in code and no production code passes any (`PageVocabulary::builtin()` is the only call outside tests) | `pages.rs:32-70`, `:203-234`; `interpreter.rs:1305`; `host/pages.rs:57`; `crpg-godot/src/core/mod.rs:934` | S1, S5 |
| F4 | high | **No rules evaluation outside an encounter.** Stats of a record, roll and modifiers are assembled only for combatants | `combat.rs:3396-3590`, `:3645`; `crpg-sim.md:191` | S4 |
| F5 | high | **The bridge is closed.** New verbs need Rust `#[func]`s and a client send path; new columns need Rust; the options list carries only the frozen v1 intent; of the replicated facts the client shows one pool | `shell.rs:144-410`; `client_v4.rs:261-266`, `:496-560` | S6 |
| F6 | high | **Wire and facts are versioned by tag.** One new verb is one new protocol generation (3,634 lines for v4); fact families are five and per-entity; nothing at campaign scope reaches a client | `protocol_v4.rs:3-14`; `protocol_v3.rs:387-399` | S1 (one v5), S6 |
| F7 | medium | **Host evidence is `&CombatAction`.** Pause, mode and move invent `Stop` as evidence; an operation has no honest value to pass | `host.rs:2507-2512`, `:2856-2862`, `:7118-7133` | S1: an `Accepted` evidence enum |
| F8 | medium | **Silent defaults on field addition.** (a) `script_only_change` lists protected fields, so an unlisted new field is script-writable; (b) `transfer_entity` copies four named components, so a new per-entity store is dropped; (c) `World::deserialize` validates each store by hand | `world.rs:1452-1481`, `:167-300`; `area.rs:176-215` | a test that destructures `World` and `transfer_entity`'s inputs exhaustively, so a new field fails to compile until decided |
| F9 | medium | **Declared but unjudged.** `RestId`, `Trigger::Custom`, `NodeBody::Condition`, extras' signatures and `VariableScope::{World, Graph}` are accepted by `crpgc check` and refused at host start or never judged. `walk_page_calls` judges `quest.*` only | `validation.rs:2316-2342`; `interpreter.rs:598-607`, `:1305`; `combat.rs:208` (R0 2.4 is the same point) | S5: the declared bundle is a data file `check` reads |
| F10 | medium | **The editor cannot see the registry.** `crpg-edit` may depend on core, data, rules only, so declared surfaces (X5) must be data; `ActionSignatureStore` has a file format and no campaign loader reads it | `deps.py:61`; `action_signatures.rs:740-792`; grep for `read_action_signatures` | S5 |
| F11 | medium | **Pages are not saved or rebound.** After a restore, a bound host is `None` | `host.rs:1040-1042` | S5: the bootstrap rebinds (R1/A3) |
| F12 | low | **AI and CLI are consumers of `CombatAction`** (`crpg-ai/src/mvp.rs:61-142`, `crpg-cli/src/play.rs:188-218`, `combat_apply.rs:112-132`); migrating combat onto operations must not force them to move | grep | S1 keeps `CombatAction`, adds an adapter |

---

## 7. The minimum seams

Principle: keep the typed, validated, closed style (`ActionSignatureStore`,
`ActionBindings::new` fail-closed startup, staged-clone commit), widen what
the style carries, and add no untyped map or plugin lifecycle. Everything
below is legal under `tools/lint/deps.py:46-72` and the AGENTS.md direction
`core <- data <- rules <- sim <- {net, ai, script} <- server`.

### S1. One operation path

**What.** An `Operation { id, actor: EntityId, target: Option<EntityId>, call: ActionCall }`.
`id` is a namespaced string (`combat.use_ability`, `rest.take`, `item.equip`,
`check.roll`, `var.set`, `area.travel`). `actor` and `target` are typed
header fields because `DataValue` has no entity category (`types.rs:163-186`);
`call.args` carry authored refs and numbers, validated by the existing
`ActionSignatureStore::validate_call` (`action_signatures.rs:605`). An
`OperationRegistry` is built once at startup and immutable, with the
fail-closed checks of `ActionBindings::new` (`bindings.rs:323-380`). A handler
is `fn(&mut OperationCtx, &Operation) -> Result<(), OperationError>`; the
context exposes typed sim methods (records, pools, named RNG stream, campaign
state, journal), never the raw `World`.

**Where it lives.**

| Part | Crate and module | Why legal |
|---|---|---|
| types, registry, `HistoryWorld::apply_operation`, built-in handlers | `crpg-sim/src/operation.rs` | sim depends on core, data, rules; built-ins need crate-private mutators (`creatures_mut`, `combatants_mut`) |
| signatures | `crpg-data` `ActionSignatureStore` (reused) | already the declaration format |
| wire | `crpg-net` v5: `IntentBody::Operation` (id, optional target `NetId`, bounded args), `DeltaOp::OperationResult`, one new rejection code | net may use core, data, sim; `DataValue` is data |
| host branch | `crpg-server` `Intent::Operation` | server may use all but godot and edit |
| page bridge | `crpg-script` `PageEffect::Operation(Operation)`; `apply_effect` calls the registry | script depends on sim |
| editor | none in code: reads the signature bundle (S5) | `crpg-edit` cannot link sim or script |

**First user.** `CombatAction`, by a behaviour-preserving adapter (not a
rewrite): `impl From<CombatAction> for Operation`, the three built-ins call
`validate_action` / `perform_action_tracked` unchanged, and `Host::admit`
keeps its existing combat arm. The second user, and the proof that the seam is
open, is `rest.take`. `host.rs:2856-2862` and `:7118-7133` change from
`&CombatAction` to an `Accepted` enum with `Combat(CombatAction)` and
`Operation(OperationId, actor, target)`, which also retires the synthetic
`Stop` at `:2507-2512`.

**Allowed-change set.** `apply_operation` stages on a clone and commits
through `commit` (`history.rs:1214`), like `run_script`, but each handler
declares which stores it may change, replacing the blanket `script_only_change`
for operations (the script guard stays as is for pages).

**Compatibility.**

| Area | Impact | Reason |
|---|---|---|
| `state_hash` | none for worlds that never run a non-combat operation | adapter calls the same functions, so the `World` bytes are the same |
| History | one additive `HistoryEvent::Operation`; wrapper version 4, upgraded lazily on first journaling, exactly as v2 and v3 are (`history.rs:1261-1272`) | existing journals and goldens never see it |
| Save | checkpoint v1 and v2 still read; `HOST_SAVE_VERSION` unchanged; a new-event save does not load in an old build (forward only, as for every journaled event so far) | `save.rs:50`; `checkpoint.rs` header |
| Protocol | one new version, v5, once. v1-v4 untouched. After v5, a new mechanic is an operation id, not a tag | `protocol_v4.rs:3-14` |
| D32c | an additive enum variant and optional fields at current schema tags; no bump | `tasks/DECISIONS-D32-DRAFT.md` D32c |

**Proving tests** (in `crpg-testkit/tests/`, since cross-layer tests live
there per AGENTS.md):

1. **Parity.** The existing replay goldens (`replay_golden.rs`,
   `combat_replay.rs`) pass byte-identical when every action is fed as an
   operation. Fails without the adapter; proves no re-baseline.
2. **Rest with no new tag or variant.** A ruleset with an `OnRest` pool is
   spent, a `rest.take` operation arrives over a v5 session, the pool is
   full, `World.creatures()` shows it, `state_hash` differs from before, and
   `CombatAction` still matches exhaustively with its three arms (a compile
   check on a `match` with no wildcard). Fails without S1.
3. **Typed refusal (ADR-0039 L4).** An unknown id, a wrong parameter category,
   a rest during an encounter and an actor the peer does not control are each
   refused with a typed code and `history_hash` unchanged.
4. **Handler cannot write what it did not declare.** A test handler that
   touches an undeclared store fails with `NotAllowedChange` and commits
   nothing.

### S2. State scopes: campaign (new), area, encounter, session

The four scopes already exist except the first; the work is to name them and
add the missing one.

| Scope | Today | Rule |
|---|---|---|
| Session | `Host` fields: `pages`, `page_runs`, `approaches`, `timer`, grants (`host.rs:1021-1045`) | never saved, never hashed |
| Encounter | `CombatState`, `Combatant` (`world.rs:87-88`) | saved and hashed; released at encounter end |
| Area | `World` stores: entities, transforms, creatures, movers, continuations, dialogues (`world.rs:71-126`) | saved and hashed with the area's `World` |
| Campaign | **absent**; quests sit in `World.quests` | survives travel and area unload; saved and hashed with the save |

**What.** `CampaignState { variables: BTreeMap<String, DataValue>, clock: u64 }`
with quest progress exposed through it, held as `World.campaign` with
`#[serde(default, skip_serializing_if = "CampaignState::is_empty")]`
(pattern `world.rs:84-125`). Variable names and values use the bounds of
`action_signatures.rs:37-49`. Declared-type checking happens in the registry
layer that holds the `VarDecl` table, since the sim never resolves authored
ids (`continuation.rs:11-12`). Travel is an operation (`area.travel`) built
on `transfer_history_entity` (`area.rs:219`), which moves the campaign state
from the source world to the destination and leaves the source's empty; the
preflight keeps refusing a holder of a continuation or dialogue.

**Where.** `crpg-sim/src/campaign.rs`, `world.rs`, `area.rs`, `history.rs`. It
goes in `World`, not beside it in `HistoryWorld`, because `state_hash` takes
`&World` (`hash.rs:37`) and the checkpoint wraps the `HistoryWorld`: a field in
`World` is hashed and saved with no extra code.

**First user.** `quest.set` and `quest.is` (read through the new accessors,
unchanged on the wire). `World.quests` keeps its key in the JSON; moving it
under `campaign` would change the bytes of every world holding a quest and
re-baseline their goldens, so it is left where it is and only wrapped.

**Compatibility.** Absence-skip means no hash or golden moves while no variable
or clock is set. The checkpoint and save are unchanged in shape. Replication
is S6 (v5 only). One decision is left open: a save holds one `HistoryWorld`
(`checkpoint.rs:112`, `:124`), so area-scoped state of an unloaded area has no
home. NWN-style area variables need `Universe { areas: BTreeMap<Ulid, HistoryWorld> }`
in the host (75 `self.history` sites, `host.rs`). Recommended as a second
step, after campaign scope, and decided by whether a tier-1 contract names
unloaded-area persistence (ADR-0039 F11, GD2).

**Proving test.** Two-area campaign: set a variable and a quest state in area
A; `area.travel` to B; checkpoint; load; read both in B; `state_hash`
differs from a run without the set, and is equal across two runs of the same
sequence; the same script with the carry removed loses both (the failing
control). Also: an entity holding a continuation is still refused by the transfer preflight (`ScriptState`).

### S3. Custom state: no second store for tier 1 (decision)

R0 2.1 recommended a typed, namespaced custom-state store for X3 systems.
This trace finds that none of M1-M4 needs one:

- entity state is stats, tags and the typed fields the ruleset needs
  (`CreatureState.equipped` for M2) (X2);
- campaign state is typed variables, which are the `VarDecl` store of S2
  (`types.rs:247-256`: name, `ValueType`, default, scope), with `List` and
  `Map` for structured values within the existing depth and size bounds;
- no state lives in scripts (X2).

So the custom-state store is not a new type: it is S2's variable store, with
a namespace convention (`pkg.name`) for the names. A separate store becomes
justified when a tier-1 contract names per-entity state that stats, tags and
variables cannot hold (a spellbook or journal per creature). Until then adding
one is untyped growth. This is a recommendation to narrow R0 2.1, not a
disagreement about the risk.

### S4. A rules view of a record

**What.** Extract the view-building half of `action_plan` (`combat.rs:3396-3590`)
and its helpers `view_modifiers` (`:3275`) and `combatant_tags` (`:3315`) into
`view_of(world, entity, scratch) -> View` that works on a `Combatant` or a
`CreatureState`, including equipment and permanent effects (M2's new
sources), and a `roll_check(...)` over `resolve` (`resolution.rs:480`) on a
stream named by the caller (`check.roll`).

**Where.** `crpg-sim/src/view.rs`, called from `combat.rs` and `operation.rs`.
No rules change (`SourceRef`, `RollRequest.stream` are open).

**First user.** `UseAbility`'s own plan, a pure refactor.

**Compatibility.** No hash change for combat (same modifiers, same order: the
existing goldens prove it). A check draws from `World.rng`, a saved and hashed
field, so `check.roll` is H only for worlds that roll.

**Proving test.** Existing combat goldens unchanged (refactor); then a record
with an equipped item has a higher effective `Int` stat than its base through
`view_of` outside any encounter, and a `check.roll` on stream `check.roll`
draws without touching `combat.roll` (compare the two stream states). Fails
without the view.

### S5. Registration with declared surfaces (X3 and X5)

**What.** One `GameExtensions { operations, page_actions, page_checks,
triggers }` with the immutable, fail-closed discipline of `ActionBindings`
and `PageVocabulary::new` (`pages.rs:203-234`), constructed by the game
creator's crate and passed to the single host bootstrap that R1/A3 asks for.
Every entry carries its `ActionSignature`. A `crpgc extensions export`
writes the signatures as the existing `ActionSignatureStore` bundle file
(`action_signatures.rs:740-792`); `crpgc check` and `crpg-edit` read that
file as data and judge calls against it, extending the narrow `quest.*` judge
at `validation.rs:2316-2342`. Triggers: the closed `TriggerMatcher`
(`interpreter.rs:226-250`) gains a registered-kind arm so `Trigger::Custom { id }`
(`ir.rs:115-119`) runs and the host can feed non-death events.

**Where.** `crpg-script` (types), `crpg-data` (judging against a bundle),
`crpg-cli` (export), `crpg-server` (bootstrap). `crpg-edit` reads the file
only.

**Compatibility.** No hash, save or wire change. Bundle identity
(`ActionBundleIdentity`, `bindings.rs:328`) already ties a campaign to a build.

**Proving test.** A campaign using an extra action id that is not in the
bundle fails `crpgc check` with a positioned error, today it starts and fails
at host start. And a registered extra operation runs end to end with no engine
edit (F3's first test).

### S6. Facts and bridge columns

**What.** In v5 only: a sixth entity family `equipment`, and one campaign
fact (`variables`, `quests`, `clock`) behind a grant, each a typed struct with
bounds, not a map. In the bridge: columns generated from the replicated facts
(one table of named columns instead of `movement_pool` alone) and a generic
`send_operation(id, target, args)` `#[func]`, so a new mechanic needs no new
Rust `#[func]`.

**Where.** `crpg-net` v5, `crpg-server/src/host_v3.rs` (`read_world`),
`crpg-godot`. Grant builders (`host.rs:271-296`) gain the two flags.

**Compatibility.** v5 only; v1-v4 and their goldens are untouched.

**Proving test.** A GDScript-level or bridge-level test that reads a pool, an
equipment row and a variable by name through the generic columns, and sends
`rest.take` through `send_operation` with no new `#[func]`.

### Sequence

S4 (refactor, no behaviour) first, then S1 and S2 in `crpg-sim` with no
protocol, then the host branch and v5, then S5, then S6. S1 and S2 are the
two decisions that T171b-e contracts must cite (R0's A1, A2).

## 8. M1-M4 after the seams

| Mechanic | Data (creator, editor) | Registration (creator, Rust) | Engine, once |
|---|---|---|---|
| M1 rest | a rest kind and clock cost (F2); pool `refresh`; the page or option that offers it | none for a standard rest; a custom rest rule is an operation | `rest.take` built-in, `World.campaign.clock`, `HistoryEvent::Operation` |
| M2 equip | item slot, `equip_effects`, effect lifetime, ruleset slots | a custom equip rule is an operation | `CreatureState.equipped`, permanent lifetime variant, modifier source, `item.equip` built-in |
| M3 check | a check definition, dialogue `on_select` calling `check.roll` and `var.set` | a custom resolution step is an operation | dialogue executor (T054), `check.roll` built-in, S4 |
| M4 state | `crpg.variables/1` declarations, `var.is` in conditions | none | `World.campaign`, `area.travel`, `var.set`/`var.is` built-ins, S6 fact |

The engine column is the one-time cost; each later mechanic of the same kind
is a row in the first two columns.

## 9. What I did not check

- Did not build, run or test anything; all claims are from source reading.
- `crpg-cli` beyond `play.rs` and `combat_apply.rs`; `crpgc check`'s
  diagnostics in `crpg-cli` (R0 says there is no `unsupported_*` code there).
- `crpg-edit` field forms (`fields.rs`) and whether a pointer `set` reaches a
  newly added field; explorer groups. `Op::On` is not compiled on this branch
  (`intent/mod.rs:599-609` routes it to `fields::compile_op`; T103f is
  unmerged).
- `crpg-persist` beyond the host adapter's use of it; whether a zero-event v3
  page is still published (`host.rs:2921-2931`, `:5057-5059` read, not traced).
- `crpg-net-quic` and `crpg-server/src/quic.rs`; `crpg-nav`; `crpg-ai`
  beyond `CombatAction` uses.
- The GDScript scenes beyond a grep for dialogue, inventory, equip and rest.
- Whether `ActionSignatureStore`'s bounds (65,536 bytes per call) are right for
  an intent frame; S1 would set a smaller wire bound.
- Single-player/dedicated host parity (R1) and trust boundaries (R4); touched
  only where they affect M4.

## Agent log
- 2026-12-06 (UTC) · claude-code (reviewer) + architecture review R2 · Traced four tier-1 mechanics through every layer on today's seams and derived the minimum operation, campaign-scope and registration seams, so that T171's contracts cite seams instead of inventing them.
