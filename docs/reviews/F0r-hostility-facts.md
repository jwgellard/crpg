# Fact pack: F0r hostility predicate (ADR-0039 A3.6, AT14)

Base commit: `727f2276dd41a53d0c5b330edfb8d13c09a287af`
(`mgr/session-130-batch`, 2026-12-23 UTC).

## 1. Files and line counts

`crates/crpg-sim/src/combat/`:

| wc -l | file |
|---:|---|
| 349 | `crates/crpg-sim/src/combat/convert.rs` |
| 965 | `crates/crpg-sim/src/combat/definition.rs` |
| 319 | `crates/crpg-sim/src/combat/entry.rs` |
| 308 | `crates/crpg-sim/src/combat/error.rs` |
| 171 | `crates/crpg-sim/src/combat/mod.rs` |
| 547 | `crates/crpg-sim/src/combat/plan.rs` |
| 372 | `crates/crpg-sim/src/combat/resolve.rs` |
| 597 | `crates/crpg-sim/src/combat/rounds.rs` |
| 268 | `crates/crpg-sim/src/combat/rules_view.rs` |
| 1185 | `crates/crpg-sim/src/combat/start.rs` |
| 791 | `crates/crpg-sim/src/combat/tests.rs` |
| 260 | `crates/crpg-sim/src/combat/view.rs` |

`crates/crpg-ai/src/`:

| wc -l | file |
|---:|---|
| 32 | `crates/crpg-ai/src/lib.rs` |
| 341 | `crates/crpg-ai/src/mvp.rs` |
| 122 | `crates/crpg-ai/src/route.rs` |
| 85 | `crates/crpg-ai/src/sides.rs` |

Total 6712 lines. No subdirectories exist under either path.
Note: ADR-0039 A3.6 cites `crpg-sim/src/combat.rs:244–249`, `:339–347`;
on this base those items live in `crates/crpg-sim/src/combat/definition.rs`
(`Side` at 169–179, `opposed` at 192–201).

## 2. Sides today in the sim

### Encounter and participant types have no side/faction field

`crates/crpg-data/src/combat.rs:762–769` (verbatim):

```rust
pub struct EncounterParticipant {
    /// Placed-creature identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_PLACEMENT)))]
    pub placement: Ulid,
    /// Authored initiative key; ties are allowed.
    pub initiative: i32,
}
```

`Encounter` (`crates/crpg-data/src/combat.rs:774–809`) has `id`, `slug`,
`name`, `note`, `ruleset`, `participants: Vec<EncounterParticipant>`
(`:791`), `respawns`, `engage`; no sides, factions or relations.

`EncounterSpec<'a>` (`crates/crpg-sim/src/combat/definition.rs:873–890`,
verbatim):

```rust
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
}
```

It carries no sides, factions or relations. `CombatDefinition`
(`crates/crpg-sim/src/combat/definition.rs:386–430`) likewise has no such
field (`encounter`, `ruleset`, legacy copies, `abilities`, `pools`,
`effects`, `derived`, `initiative`, `movement`, `engage`).

### Faction data fields and how they reach combatants/records

- `Creature.faction: Option<Ulid>` — `crates/crpg-data/src/document.rs:161`
  (`/// Faction reference; explicit null is required when absent.`).
- `Placement.overrides: BTreeMap<String, OverrideValue>` —
  `crates/crpg-data/src/document.rs:443`; a `/faction` override is schema
  legal but not applied at runtime: `crates/crpg-data/src/runnable.rs:71–77`
  (`pattern: "/placements/*/overrides/~1faction"`, `status: "no run time
  applies a placement's faction override"`).
- `Combatant` (`crates/crpg-sim/src/combat/mod.rs:58–94`) holds private
  `faction: Option<Ulid>` (`:90–93`, skipped when absent) and getter
  `Combatant::faction` (`:161–164`).
- `CreatureState` (`crates/crpg-sim/src/creature.rs:62–65`) holds the same
  field, getter at `:119–122`, set from `spec.creature.faction` at `:235`.
- Start copies `creature.faction` into the participant (`crates/crpg-sim/src/combat/start.rs:237`, `:261`), member entry copies `member.faction` (`start.rs:998`); leave/exit copies `combatant.faction` back (`crates/crpg-sim/src/combat/entry.rs:120`), member join copies record faction (`entry.rs:42`, `:69`).

### Side derivation (verbatim, `crates/crpg-sim/src/combat/definition.rs:169–216`)

```rust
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

/// Two different entities, both with a side, on different sides (S-A3).
pub fn opposed(world: &World, a: EntityId, b: EntityId) -> bool {
    if a == b {
        return false;
    }
    match (side_of(world, a), side_of(world, b)) {
        (Some(side_a), Some(side_b)) => side_a != side_b,
        _ => false,
    }
}

/// An encounter exists and its living combatants stand on two or more sides (S-A4).
pub fn fight_is_live(world: &World) -> bool {
    world.combat().is_some() && live_sides(world) >= 2
}

/// The number of distinct sides among the combatants that are not dead (S-A4).
pub(crate) fn live_sides(world: &World) -> usize {
    world
        .combatants()
        .iter()
        .filter(|(_, state)| !state.dead)
        .map(|(id, state)| side_for(state.faction, id))
        .collect::<BTreeSet<Side>>()
        .len()
}
```

### Where sides are derived from data outside the sim

- **Sim**: side comes only from the `Ulid` faction (above). No name/display
  text participates.
- **`crpg-godot` presentation**: `Presentation::combatant`
  (`crates/crpg-godot/src/core/authority.rs:432–451`) returns `(name, side)`
  where `side` (`:442–447`) is the locale string for the faction's `name`
  key, else the creature's `name` key, else the placement name. `Presentation`
  collects `factions: BTreeMap<Ulid, String>` keyed by `faction.id` from
  `faction.name` (`authority.rs:374–420`, faction arm `:408–410`).
- **`crpg-godot` side strings**: presentation rows and `npc_sides`
  (`authority.rs:702–742`, `combatant` call `:726`); player/NPC actor split
  compares the side string (`crates/crpg-godot/src/core/mod.rs:1022–1028`);
  `choose_npc` compares side strings (`authority.rs:34–51`);
  `ServerAiHook` paths build `rows: Vec<(EntityId, String)>` from
  `presentation.combatant(*placement).1` and call `ai_sides`
  (`crates/crpg-godot/src/core/mod.rs:822–847`).
- **`crpg-godot` AI side table**: `ai_sides` (`crates/crpg-godot/src/core/authority/v4.rs:155–169`)
  numbers distinct side strings ascending from `SideId(0)` via `BTreeSet` /
  `BTreeMap` (`:156–163`) and calls `Sides::new` (`:164–166`).
- **`crpg-server` dedicated AI**: reads an operator AI file
  `AiFile { sides: Vec<SideEntry>, controlled }` where `SideEntry { entity,
  side: u32 }` (`crates/crpg-server/src/main.rs:341–356`), building
  `Sides::new` from those integers (`main.rs:742–750`), passed to
  `drive_ai` (`main.rs:823`). No production server code builds `Sides` from
  faction documents.
- **`crpg-cli` demo**: `Names::combatant` (`crates/crpg-cli/src/demo.rs:222–233`)
  resolves sides from faction/creature locale strings for display only;
  same pattern at `:120–127`, `:155–171`.
- **`crpg-ai`**: reads no faction at all (`crates/crpg-ai/src/sides.rs:1–7`,
  `crates/crpg-ai/src/lib.rs:12–14`).

## 3. `opposed` and every hostility test in the sim

### Definitions

`opposed` — `crates/crpg-sim/src/combat/definition.rs:192–201` (verbatim in
§2 above; also `side_of` `:181–190`, `side_for` `:177–179`, `Side` `:169–176`).

`fight_is_live` `crates/crpg-sim/src/combat/definition.rs:203–205` and
`live_sides` `:208–216` (verbatim in §2). `live_sides` counts distinct
`Side` values, not hostile pairs.

`engagement_due` rule use — `crates/crpg-sim/src/combat/definition.rs:464–493`,
the `opposed` call is line `:488`:

```rust
                living[index + 1..]
                    .iter()
                    .any(|(b, at_b)| opposed(world, *a, *b) && seg_len(*at_a, *at_b) <= limit)
```

### Every `opposed` call site

| site | purpose | pinning test |
|---|---|---|
| `crates/crpg-sim/src/combat/definition.rs:488` in `engagement_due` (`:464–493`) | `EngageRule::Proximity`: RT encounter with live fight and two living opposed movers within distance. Called by host pacing after a successful tick (`crates/crpg-server/src/host/pacing.rs:126–131`) to switch to TB or latch RT engaged. | `crates/crpg-sim/tests/engage.rs:506` `sc4_proximity_by_distance` (faction/no-faction/control cases `:538–567`); `engage.rs:627` `sc5_proximity_ignores_the_dead_and_moverless` |
| `crates/crpg-server/src/host/resolve.rs:174` in `approachable` (`:169–177`) | Host approach-twin classification: `UseAbility` whose only failure is `OutOfRange` and whose target is opposed. Called at `crates/crpg-server/src/host/admission.rs:383` and `crates/crpg-server/src/host/approach.rs:83`, `:188`. | `crates/crpg-sim/tests/sides.rs:264–270` pin `opposed`; no server test names `opposed` directly (approach tests exercise `approachable`, e.g. `crates/crpg-server/tests/host_approach_rt.rs`) |
| `crates/crpg-sim/tests/sides.rs:264,265,266,269,270,276` | Direct `opposed` assertions: faction pair, same faction, self, side-less spawn, faction pair without factions (`Alone`) | itself (`sa4_sides_of_combatants_and_records`, `:256–334`) |

There is no `opposed`/side check in target legality: `validate_action`
(`crates/crpg-sim/src/combat/plan.rs:233–442`) checks presence, participation,
deadness, turn/mode and affordability, not sides; `SelfTarget` is checked at
`plan.rs:388–390`.

### Every `live_sides` / `fight_is_live` call site

| site | purpose | pinning test |
|---|---|---|
| `crates/crpg-sim/src/combat/definition.rs:205` (`fight_is_live`) | public "live fight" predicate (`live_sides >= 2` plus `combat().is_some()`) | `crates/crpg-sim/tests/sides.rs:142,157,162,179,191,216` (`sa1`–`sa3`), `crates/crpg-sim/tests/engage.rs:547,562,604,639,650,667` |
| `crates/crpg-sim/src/combat/entry.rs:148` | J2 `join_encounter` terminal check in RT: `< 2` sides is `EncounterTerminal` | `crates/crpg-sim/tests/sides.rs:507` `sa9_join_refused_once_one_side_is_left` |
| `crates/crpg-sim/src/combat/plan.rs:301` | `validate_action` `Stop` in RT: `< 2` sides is `OutOfTurn { active: None }` | `crates/crpg-sim/tests/sides.rs:530` `sa10_real_time_validation_counts_sides` |
| `crates/crpg-sim/src/combat/plan.rs:377` | `validate_action` `UseAbility` in RT Execute or `Plan` admission: `< 2` sides is `OutOfTurn` | `sides.rs:530` `sa10` (and `sa2b` for TB) |
| `crates/crpg-sim/src/combat/resolve.rs:123` | after an action resolves/removes the dead: `< 2` sides ends the encounter; else actor-dead/ends-turn advances | `crates/crpg-sim/tests/sides.rs:152` `sa2_one_side_left_ends_a_turn_based_action`, `:168` `sa2b_the_action_end_counts_sides` |
| `crates/crpg-sim/src/combat/rounds.rs:165` | `advance_tracked`, timeline empty: `>= 2` sides rolls a round, else ends | `crates/crpg-sim/tests/sides.rs:401` `sa7_rollover_gates_count_sides` |
| `crates/crpg-sim/src/combat/rounds.rs:205` | `advance_tracked`, timeline nonempty: `>= 2` sides picks head, else ends | `sides.rs:401` `sa7` |
| `crates/crpg-sim/src/combat/rounds.rs:402` | `rt_running`: tick stages 2 and 3 gate on `live_sides >= 2` | `crates/crpg-sim/tests/sides.rs:568` `sa11_stage_three_stops_when_one_side_is_left`; `crates/crpg-sim/tests/sides.rs:195` `sa3_one_side_left_ends_a_real_time_fight` |
| `crates/crpg-sim/src/combat/rounds.rs:474` | stage 3 due standing orders stop when `< 2` sides | `sides.rs:568` `sa11` |
| `crates/crpg-sim/src/combat/rounds.rs:548` | after stage 3, `< 2` sides makes the encounter terminal once | `sides.rs:195` `sa3`; `sides.rs:468` `sa8b_a_finished_real_time_fight_ends_once` |
| `crates/crpg-sim/src/world.rs:1120`, `:1146` | `remove_combatant_tracked`: captures RT `live_sides` before removal and ends the encounter when it drops below 2 | `crates/crpg-sim/tests/sides.rs:444` `sa8_real_time_leave_counts_sides`, `:468` `sa8b` |

`fight_is_live` external callers: `definition.rs:470` (`engagement_due`);
`crates/crpg-server/src/host/ai.rs:145` (RT AI gate, "two or more sides
still stand"); `crates/crpg-server/src/host/approach.rs:41`, `:244`;
`crates/crpg-server/src/host/ops.rs:137`, `:173`;
`crates/crpg-server/src/host/read.rs:82`. Server tests at
`crates/crpg-server/tests/host_approach_rt.rs:613,1106`,
`crates/crpg-server/tests/host_engage.rs:320`, `host_rt_fight.rs:784`.

Also `sa5_two_on_each_side_fight_on` (`sides.rs:358`), `sa4c`
(`:336`), `sa6` (`:385`) pin side membership/hash/round-trip.

## 4. `Sides::hostile` and hostility in `crpg-ai`

### Definitions (verbatim, `crates/crpg-ai/src/sides.rs`)

`SideId`, `Sides`, `SidesError` (`:13–34`); `Sides::new` (`:52–63`) sorts by
`EntityId` and returns the least duplicate; `entries` (`:65–68`); `side`
(`:70–76`) binary-searches; `hostile` (`:78–84`, verbatim):

```rust
    /// Both listed, different sides (so never `hostile(e, e)`).
    pub fn hostile(&self, a: EntityId, b: EntityId) -> bool {
        match (self.side(a), self.side(b)) {
            (Some(left), Some(right)) => left != right,
            _ => false,
        }
    }
```

Module contract (`:1–7`): "Two listed entities are hostile exactly when their
sides differ; an unlisted entity is hostile to no one and no one is hostile to
it."

### Call site

Only one production call site: `crates/crpg-ai/src/mvp.rs:74` inside M-2 of
`decide` (`:40–161`):

```rust
    let mut hostiles: Vec<EntityId> = world
        .combatants()
        .iter()
        .filter(|(entity, state)| {
            *entity != actor && !state.dead() && sides.hostile(actor, *entity)
        })
        .map(|(entity, _)| entity)
        .collect();
    hostiles.sort_unstable();
```

(`mvp.rs:69–78`). Hostiles feed M-3 empty check (`:81–90`), M-4 least
attack by `(distance, target, ability)` (`:93–121`), and M-5 approach target
by `(distance, entity)` (`:132–138`). `approach_destination` does not take
`Sides` (`mvp.rs` has `sides` only at `:11`, `:43`, `:74`).

### How `Sides` is built from the sim view

No crate builds `Sides` from `World`/sim factions. Hosts construct it:

- **`crpg-godot` `ServerAiHook`**: rows of `(EntityId, side_string)` are
  read from `prefix.bound` plus `Presentation::combatant` side text
  (`crates/crpg-godot/src/core/mod.rs:822–847`), then `ai_sides`
  (`authority/v4.rs:155–169`) maps equal strings to one `SideId` numbered
  ascending from `0` and calls `Sides::new`. `ServerAiHook` stores it and
  passes it to `host.drive_ai` (`v4.rs:184–205`, `:230`).
- **`crpg-godot` `NpcHook`** (the non-AI hook) does not use `crpg_ai::Sides`:
  it holds `BTreeMap<NetId, String>` side strings (`v4.rs:55–61`) and picks
  with `choose_npc` (`:89`, `authority.rs:34–51`).
- **`crpg-server` dedicated**: from the AI file `SideEntry { entity, side:
  u32 }` → `Sides::new(vec![(s.entity, SideId(s.side))])`
  (`crates/crpg-server/src/main.rs:742–750`), then
  `quic.drive_ai(&sides, &controlled, MVP_AI_BUDGET)` (`:823`).
- **`Host::drive_ai`** (`crates/crpg-server/src/host/ai.rs:85–266`) accepts
  `&crpg_ai::Sides`; it calls `crpg_ai::decide` at `:218` (TB head) and
  `:254` (RT actor). It never builds or inspects sides itself.
- Tests build `Sides` directly from `(EntityId, SideId)`: e.g.
  `crates/crpg-ai/tests/mvp_unit.rs:67`, `crates/crpg-testkit/tests/ai_fixture/mod.rs:105–113`,
  `crates/crpg-server/tests/host_ai.rs:192–199`,
  `crates/crpg-server/tests/host_ai_contract.rs:169–175`,
  `crates/crpg-godot/src/core/authority/v4/tests/ai.rs:347–367`.

### Tests

- `crates/crpg-ai/tests/mvp_unit.rs:63` `u1_sides_sort_and_read`;
  `:88` `u2_sides_duplicate` (least duplicate, `Display` text);
  `:112` `u3_hostile_cases` (`hostile` true for different sides, false for
  same side, self, unlisted either direction, and control `:128–137`).
- `crates/crpg-godot/src/core/authority/v4/tests/ai.rs:334`
  `ai_sides_numbers_side_strings` (string numbering, hostile assertions
  `:357–358`, duplicate fault `:361–367`).
- `crates/crpg-testkit/tests/ai_mvp.rs:110` `g3_tb_same_side_is_not_hostile`
  (same side, enemy side, unlisted), `:716` `g17_rt_no_hostile`, `:952`
  `g23_tb_approach_target_is_the_nearest_hostile`; purity `assert_pure`
  `:25–36`.

## 5. Faction relations in data

`crates/crpg-data/src/document.rs:390–419` (verbatim):

```rust
/// Authored faction relations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Faction {
    /// Stable authored-object identity.
    #[schemars(with = "crate::schema::UlidText")]
    pub id: Ulid,
    /// Renameable human-facing slug.
    pub slug: String,
    /// Locale key for the display name.
    #[schemars(extend("x-locale-key" = true))]
    pub name: String,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Relations in authored order.
    pub relations: Vec<FactionRelation>,
}

/// Authored relation to another faction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FactionRelation {
    /// Target faction identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_FACTION)))]
    pub faction: Ulid,
    /// Rules-interpreted integer disposition.
    pub disposition: i32,
}
```

- Schema family `crpg.faction/1` (`crates/crpg-data/src/document.rs:554–556`,
  `crates/crpg-data/src/schema.rs:115`); root `factions/` family
  (`crates/crpg-data/src/loader.rs:117–118`, `:234`).
- Validation: relation targets are checked as `ALLOWED_FACTION` references
  (`crates/crpg-data/src/inventory.rs:1269–1282`); no duplicate-relation or
  self-relation check found in `crpg-data` (`relations` appears only in
  `inventory.rs:1270,1274` and `runnable.rs:304,306`). The authoring crate
  creates factions with `relations: Vec::new()`
  (`crates/crpg-edit/src/intent/recipes.rs:772–777`).
- **Nothing outside `crpg-data` reads `relations` or `disposition` today**:
  search for `relations`/`disposition` across `crates/` outside
  `crpg-data` finds only `crpg-edit` construction above and unrelated
  transport/comment uses of the word "disposition". `runnable.rs` declares
  the exhaustiveness row `crpg.faction` `/relations` (NonEmpty)
  `status: "no run time reads faction relations yet"`, `owner: "F0r"`
  (`crates/crpg-data/src/runnable.rs:302–308`).

## 6. Determinism and bytes

### World bytes and hashes

- `Combatant.faction` is serialized when present, skipped when `None`
  (`crates/crpg-sim/src/combat/mod.rs:90–93`); `CreatureState.faction`
  likewise (`crates/crpg-sim/src/creature.rs:62–65`). Both are inside
  `World` (`crates/crpg-sim/src/world.rs:71`, `combatants` `:85`,
  `creatures` `:106`).
- `state_hash` is BLAKE3 over `serde_json::to_vec(world)` with no hash
  exclusions (`crates/crpg-sim/src/hash.rs:10–45`).
- `history_hash` is BLAKE3 over `serde_json::to_vec(world)` of the history
  wrapper, covering all serialized authoritative fields with no exclusions
  (`crates/crpg-sim/src/history.rs:110–130`).
- `CombatState.definition: CombatDefinition` is serialized
  (`crates/crpg-sim/src/combat/definition.rs:830–834`), so any new
  serialized field on `CombatDefinition` enters every active combat state's
  bytes and hash.
- `sa1_no_faction_changes_nothing` pins that absent faction writes nothing
  and hashes round-trip (`crates/crpg-sim/tests/sides.rs:132–150`);
  `sa6_faction_round_trips_and_hashes` pins 3 `"faction"` fields, world
  round-trip equal hash, and a different hash from a no-faction world
  (`sides.rs:385–398`).
- Journal events carry only entity ids, no component/faction data:
  `SimEvent` (`crates/crpg-sim/src/event.rs:23–53`).

### Goldens and fixtures (all no-faction today)

Golden files (target-scoped, both `x86_64-pc-windows-msvc` and
`x86_64-unknown-linux-gnu`):

- `crates/crpg-sim/tests/goldens/history_v1.*.txt` (path read at
  `crates/crpg-sim/tests/history_golden.rs:190`);
- `history_v2.*.txt` (`history_v2_golden.rs:192`);
- `history_v3.*.txt` (`history_v3_golden.rs:176`);
- `movement_v1.*.txt` (`movement_golden.rs:170`);
- `surface_v1.*.txt` (`surface_golden.rs:81`);
- `crates/crpg-testkit/goldens/combat_basic_rust-1.98.0_x86_64-{pc-windows-msvc,unknown-linux-gnu}_test-default.golden`,
  `replay_basic_...golden`, `srd_lite_...golden` (read by
  `crates/crpg-testkit/tests/replay_golden.rs:24–37` and siblings).

Fixture factions are null (`"faction": null`):
`crates/crpg-sim/tests/support/history_schedule.rs:213`,
`history_v2_schedule.rs:222`, `surface_schedule.rs:277`,
`crates/crpg-testkit/tests/ai_fixture/mod.rs:309,324`; no golden file or
golden schedule/support file contains any other faction value. Golden step
hashes come from `state_hash` (`crates/crpg-sim/tests/support/movement_schedule.rs:205,213,231,257,266`;
`surface_schedule.rs:381,393,433,441,458,462`;
`crates/crpg-testkit/tests/harness.rs:279,289`) or `history_hash`
(`history` schedules).

### AI decision order

- Hostiles collected by iterating `world.combatants()` then
  `sort_unstable()` ascending `EntityId` (`crates/crpg-ai/src/mvp.rs:69–78`);
  attack chosen by minimum `(distance, target, ability)` (`:93–121`);
  approach by minimum `(distance, entity)` (`:132–138`). Hostility affects
  only the hostiles filter.
- `Sides::hostile` compares `SideId` equality only (`sides.rs:79–84`), so
  `SideId` numeric ordering does not affect decisions. `ai_sides` assigns
  ids by ascending side string (`authority/v4.rs:156–159`), an ordering
  observable in `Sides::entries` tests only.
- Host driver ordering: controlled actors sorted/deduped
  (`crates/crpg-server/src/host/ai.rs:92–95`); TB decides only the head
  (`ai.rs:218`); RT candidates are the sorted controlled set, rotated by
  `server_tick % n` when over budget (`ai.rs:233–260`).

## 7. Same-named factions

- In the sim, a faction side is keyed by `Ulid`,
  `Side::Faction(Ulid)` (`crates/crpg-sim/src/combat/definition.rs:171–179`),
  so two faction documents with different ids but identical `name` (or
  identical locale text) are two distinct sides (`side_a != side_b` at
  `:198`). The public `Side` enum derives `PartialEq`/`Ord` on the `Ulid`
  value; no name text is involved.
- Data validation enforces unique **slug per object kind**
  (`crates/crpg-data/src/validation.rs:1925–1941`, duplicate diagnostic
  `:2241–2245`) and locale-key presence (`locale_refs` at `:1928–2024`); no
  uniqueness check on display `name` text or localized text was found.
- Outside the sim, `crpg-godot` derives sides from **display text**
  (`authority.rs:442–447`), then: `ai_sides` groups equal strings into one
  `SideId` (`authority/v4.rs:156–163`, so equal display names collapse to
  one AI side); the player/NPC actor split compares side strings
  (`core/mod.rs:1025`); `choose_npc` compares side strings
  (`authority.rs:40–41`); presentation rows carry the same string
  (`authority.rs:726–735`).
- `crpg-server` dedicated AI uses explicit per-entity `u32` sides from the
  AI file (`main.rs:341–356`, `742–750`), so it does not merge by name.
- `crpg-cli` demo resolves the same display-text sides for output only
  (`demo.rs:222–233`).

## 8. Risks

- New serialized fields on `CombatDefinition`/`CombatState`
  (`crates/crpg-sim/src/combat/definition.rs:386–430`, `:830–834`) or on
  `World`'s combatants/creatures change `state_hash`/`history_hash` bytes
  and every golden (`hash.rs:37–45`, `history.rs:120–130`); only a
  skip-when-default compatibility shape keeps no-relations bytes equal.
- `EncounterSpec` (`definition.rs:873–890`) has no relation carrier; adding
  one touches every construction site (`crates/crpg-godot/src/core/authority.rs:835–849`,
  `crates/crpg-cli/src/combat_apply.rs:276`, `crates/crpg-sim/src/history/tests.rs:339–347`,
  `crates/crpg-sim/tests/support/mod.rs:283,433,459,908`,
  `crates/crpg-testkit/tests/ai_fixture/mod.rs:402,473`).
- `live_sides` counts distinct side ids, not hostile pairs
  (`definition.rs:208–216`): two sides made non-hostile by relations still
  count 2, so `fight_is_live`/turn-end/RT-end gates (`§3` sites) would keep
  the fight live while `opposed`/`Sides::hostile` say otherwise.
- `opposed` feeds host approach-twin classification
  (`crates/crpg-server/src/host/resolve.rs:169–177`,
  `admission.rs:383`, `approach.rs:83,188`), so a predicate change alters
  host intent admission.
- `engagement_due` pairs are built in `combatants()` order
  (`definition.rs:471–493`); it is a boolean `any`, so order only matters if
  a new predicate is non-pure or stateful.
- `crpg-godot` AI sides come from display strings
  (`authority.rs:442–447`, `core/mod.rs:822–847`, `v4.rs:155–169`): two
  same-named factions collapse in the AI and actor partition (AT14 last
  clause) while the sim keeps them apart by `Ulid`.
- `crpg-server` dedicated AI reads an operator AI file (`main.rs:742–750`),
  not the definition; a definition-driven relation table would not reach it
  without a carrier change.
- AI hostility filtering feeds decision selection and order
  (`crates/crpg-ai/src/mvp.rs:69–138`), so any sim/AI predicate mismatch
  changes AI actions, journaled events and state hashes through the host.
- `Sides::new` sorts by `EntityId` and reports the least duplicate
  (`sides.rs:52–63`); refusal text/order at `v4.rs:164–168` and
  `main.rs:743–749` is observable contract.
- Determinism rules: these paths use `BTreeSet`/`BTreeMap`/sorted `Vec`
  (`definition.rs:3`, `:209–215`; `v4.rs:156–163`; `sides.rs:55–62`); a new
  relation index must avoid `HashMap`/`HashSet` and floats in sim/ai.
- The sim's `Side::Alone(EntityId)` is per-entity (`definition.rs:171–179`),
  so with no facet any two factionless combatants are opposed (`:193–200`);
  a predicate must preserve same-side-never-opposed and distinct `Alone`.
- Missing-faction records (`CreatureState.faction`, `creature.rs:62–65`) and
  `Combatant.faction` skipped when absent (`mod.rs:90–93`) mean a
  relation-only carrier that serializes unconditionally breaks the
  `sa1` byte contract (`sides.rs:132–150`).

## Agent log

- 2026-12-23 (UTC) · opencode-go/deepseek-v4.1-flash + T183-facts · Recorded the F0r hostility fact pack at base `727f227` with exact file:line citations for sides, `opposed`, `Sides::hostile`, data relations, bytes/goldens and same-named-faction handling.
