# T183 — Hostility predicate (ADR-0039 row F0r) — blind draft A

Status: draft for architect comparison (2026-12-24), written blind from
`BRIEF.md`'s inputs at base `70eb3c40` (`mgr/session-130-batch`). The fact pack
`docs/reviews/F0r-hostility-facts.md` was written at `727f227`; every line used
here was re-checked at `70eb3c40`, where T182a–d and T193a–c have landed. T183
has not landed. Decisions marked "Reading" are choices this draft makes; every
choice is repeated in **Open questions for the architect**.

Notation: `u(n)` is `Ulid::from_u128(n)`. `f1 = u(131)`, `f2 = u(132)` as in
`crates/crpg-sim/tests/sides.rs:30-40`. `F(x)` is `Side::Faction(x)`;
`A(e)` is `Side::Alone(e)`. `u8`/`i32` literals are Rust values. "No
relations" means an empty `Hostility` table (the default).

## Task

Give ADR-0039 A3.6 (`docs/adr/0039-crpg-range-and-scope.md:1182-1210`) one
pairwise hostility predicate in `crpg-sim`, carried into each encounter by
`EncounterSpec` and owned by the encounter's `CombatState`, so `opposed`
(`crates/crpg-sim/src/combat/definition.rs:193-201`) stops being
`side_a != side_b` when relations exist. Then make `crpg-ai`'s
`Sides::hostile` (`crates/crpg-ai/src/sides.rs:79-84`) read the same
`crpg_sim::Hostility` type, so the AI has a predicate instead of a partition.
With no relations, every byte, hash, golden and decision stays as today. The
rule (A3.6): absent relation is hostile; disposition `< 0` is hostile;
disposition `>= 0` is not; two different sides are opposed when either regards
the other hostile; the same side is never opposed. Faction A regards B
hostile when A has no relation to B or its disposition is below the engine
constant `0`.

## Parts

| Part | Crate | Scope | Proves |
|---|---|---|---|
| T183a | `crpg-sim` | `Hostility`, `HOSTILE_BELOW`, `CombatState.hostility`, `EncounterSpec.hostility`, `opposed` reads it, mechanical `hostility: None` at every existing spec literal | AT14 (sim half), F0r sim step |
| T183b | `crpg-ai` | `Sides::from_sides`, `Sides::sim_side`, `Sides::hostility`, `hostile` reads the shared predicate; existing `SideId` API kept additive | AT14 (AI half), F0r AI step |

Order: T183a, then T183b, one commit each, one batch. T183b consumes
`crpg_sim::Hostility` and `crpg_sim::Side`; both are already exported from
`crpg-sim` (the second today). No dependency edge changes: `crpg-sim` already
depends on `crpg-data` and `crpg-core`; `crpg-ai` already depends on
`crpg-sim` (`crates/crpg-ai/Cargo.toml:11-13`).

## Readings

1. **The carrier lives in `crpg-sim`, not `crpg-game`.** A3.6 names the
   predicate as `crpg-sim`'s and `crpg-ai`'s shared input
   (`docs/adr/0039-crpg-range-and-scope.md:1198-1201`); `crpg-sim` cannot
   name a `crpg-game` type (`tools/lint/deps.py:56`, `crpg-game` depends on
   `crpg-sim`, not the reverse). `crpg-game::Relations`
   (`crates/crpg-game/src/relations.rs:14-62`) already states the same rule;
   F0r copies the rule into the lower crate as `crpg_sim::Hostility`. A later
   `crpg-game` step converts `Relations` to `Hostility` and fills the spec
   (T193 Reading 12, `tasks/T193.md:132-140`, `:1023-1024`); F0r only adds
   `hostility: None` to `SpecTables::encounter`'s literal
   (`crates/crpg-game/src/placed.rs:184-195`) so it still compiles.
2. **Where the predicate lives.** `CombatState.hostility` in
   `crates/crpg-sim/src/combat/definition.rs` (last field, after
   `pending_joins`, `:831-854`). It is started from `EncounterSpec.hostility`
   (`definition.rs:873-888`), immutable for the encounter, and serialized
   with `CombatState`'s derived `Serialize`/`Deserialize` while
   `#[serde(default, skip_serializing_if = "Hostility::is_empty")]` omits it
   at the default. It is therefore in `state_hash`/`history_hash` exactly when
   non-empty, with no exclusion. Chosen over `CombatDefinition` because
   `CombatDefinition` has a hand-written 15-field legacy `Serialize`
   (`definition.rs:605-658`) and `CombatDefinitionRepr`
   (`definition.rs:660-787`); putting the field there would touch
   `definition_is_legacy` and both legacy arms for no behavioural gain.
3. **How the default is expressed.** `EncounterSpec.hostility: Option<&'a
   Hostility>`: `None` is the default empty predicate, so every existing
   spec literal gets the single mechanical addition `hostility: None`. At
   start, `spec.hostility.cloned().unwrap_or_default()` fills
   `CombatState.hostility`. An empty `Hostility` means every pair of
   different sides is hostile; the predicate's truth table on empty input is
   identical to today's `side_a != side_b` for every `Side` pair
   (`definition.rs:198`), including `Alone(e1)` vs `Alone(e2)`.
4. **The rule and the threshold.** `pub const HOSTILE_BELOW: i32 = 0;` is the
   engine constant; no ruleset field (A3.6: "the threshold is an engine
   constant, 0"). `Hostility::regards_hostile(from, to)` is `true` iff
   `disposition(from, to)` is `None` or `Some(d)` with `d < HOSTILE_BELOW`;
   `Hostility::opposed(a, b)` is `false` when `a == b`, for
   `(F(x), F(y))` is `regards_hostile(x, y) || regards_hostile(y, x)`, and
   `true` for every other unequal pair (`F` vs `A`, `A` vs `A`). Thus
   `disposition >= 0` both ways stops opposition; one way only still opposes
   because the other way is absent (absent is hostile) or negative; a
   negative in either direction opposes. Same faction/side is always
   non-opposed even if a self-relation is negative.
5. **Serialized form and ordering.** `Hostility` holds a private
   `Vec<FactionDisposition>` listed as
   `{"entries":[{"from":ulid,"to":ulid,"disposition":i32}, ...]}` (one
   private, `deny_unknown_fields` entry struct). `Hostility::new` sorts
   entries ascending by `(from, to)` with a stable sort and keeps the first
   of a duplicate pair (the T193 P-6 first-wins rule,
   `crates/crpg-game/src/relations.rs:21-35`); `disposition` scans in order
   and returns the first match, so a loaded unsorted list is accepted as-is
   (no reorder, no new load error). No `HashMap`/`HashSet`, no floats. A
   canonical `Hostility::new` serializes deterministically; a relation-free
   table is empty and its enclosing field is omitted.
6. **No-relations bytes and goldens.** The new `CombatState` field is absent
   from JSON when empty, so `serde_json::to_vec(&world)` and therefore
   `state_hash` (`crates/crpg-sim/src/hash.rs:10-45`) and `history_hash`
   (`crates/crpg-sim/src/history.rs:110-130`) are byte-for-byte unchanged for
   every no-relations world. No `CombatDefinition`, event, journal, history
   version or schema changes. All goldens
   (`crates/crpg-sim/tests/goldens/*`, `crates/crpg-testkit/goldens/*`) are
   unchanged; the Definition of done runs `git diff --exit-code` over them.
7. **`live_sides`/`fight_is_live` are not changed.** A3.6 and row F0r change
   `opposed` and `Sides::hostile`, not the count of distinct sides
   (`definition.rs:203-217`). Two factions made non-hostile by relations are
   still two sides, so `fight_is_live`/rollover/RT-end gates
   (`definition.rs:205`, `entry.rs:148`, `plan.rs:301,377`,
   `resolve.rs:123`, `rounds.rs:165,205,402,474,548`,
   `world.rs:1121,1147`) keep today's count. Whether a fight of mutually
   non-hostile sides should end is a larger end-of-fight change and is
   flagged in Open questions 6.
8. **T183b is additive.** `Sides::new(entries: Vec<(EntityId, SideId)>)`
   (`crates/crpg-ai/src/sides.rs:55`), `entries`, `side`, `SideId` and
   `SidesError` stay byte-for-byte compatible, so every existing host and
   test (`crates/crpg-godot/src/core/authority/v4.rs:155-169`,
   `crates/crpg-server/src/main.rs:742-750`, `mvp_unit.rs`,
   `crpg-testkit/tests/ai_fixture/mod.rs:105-113`) compiles and behaves
   exactly as today. The relation-aware constructor `Sides::from_sides`
   takes `crpg_sim::Side` values plus a `crpg_sim::Hostility`; the old
   constructor maps `SideId(n)` to `Side::Faction(Ulid::from_u128(n as
   u128))` internally with an empty predicate, which is exactly the old
   "different `SideId` hostile" rule. Host drivers move to `from_sides` in
   F0l/F0m-1 when they take sides and relations from the definition; F0r
   does not change those hosts.

## Shared interface (all parts)

`crpg-sim` exports `HOSTILE_BELOW` and `Hostility` (T183a). `crpg-ai` adds
`Sides::from_sides`, `Sides::sim_side` and `Sides::hostility` on the existing
`Sides` type (T183b); `crpg_sim::Side` and `crpg_sim::Hostility` are the
types both sides share. No public error variant is added, no new crate edge,
no new `World`/`HistoryWorld` field, no `EncounterSpec` field other than
`hostility`.

## T183a — the hostility predicate in the sim (`crpg-sim`)

### Interface

`crates/crpg-sim/src/combat/definition.rs` (additions; `Hostility` and its
private entry live in this file, not a new `combat/` child, because
`tests/source_walk.rs:143-181` / `:589-608` pin the exact combat file list):

```rust
/// The engine's hostility threshold (ADR-0039 A3.6): a disposition below
/// this is hostile, one at or above it is not.
pub const HOSTILE_BELOW: i32 = 0;

/// One authored disposition from `from` to `to` in a [`Hostility`] table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FactionDisposition {
    from: Ulid,
    to: Ulid,
    disposition: i32,
}

/// The pairwise hostility predicate over [`Side`]s (ADR-0039 A3.6).
///
/// An empty table is the default: two different sides are hostile. A faction
/// regards another as hostile when it has no relation to it or its
/// disposition is below [`HOSTILE_BELOW`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hostility {
    /// Sorted ascending by `(from, to)` when built by [`Hostility::new`];
    /// first entry for a pair wins on lookup.
    #[serde(default)]
    entries: Vec<FactionDisposition>,
}
impl Hostility {
    /// A canonical table from `(from, to, disposition)` entries; entries
    /// are stably sorted by `(from, to)` and the first duplicate pair wins.
    pub fn new(entries: impl IntoIterator<Item = (Ulid, Ulid, i32)>) -> Self;

    /// The first disposition from `from` to `to`, if any.
    pub fn disposition(&self, from: Ulid, to: Ulid) -> Option<i32>;

    /// `true` when `from` has no relation to `to` or its disposition is
    /// below [`HOSTILE_BELOW`].
    pub fn regards_hostile(&self, from: Ulid, to: Ulid) -> bool;

    /// `false` for one side; for two factions, either regarding the other
    /// hostile; `true` for every other unequal pair (A3.6).
    pub fn opposed(&self, a: Side, b: Side) -> bool;

    /// `true` when the table holds no dispositions.
    pub fn is_empty(&self) -> bool;
}
```

`CombatState` (`definition.rs:830-854`) gains one last public field:

```rust
    /// The encounter's pairwise hostility predicate (ADR-0039 A3.6);
    /// skipped at the default empty table so no-relations bytes stay equal.
    #[serde(default, skip_serializing_if = "Hostility::is_empty")]
    pub hostility: Hostility,
```

`EncounterSpec<'a>` (`definition.rs:872-888`) gains one last public field:

```rust
    /// Pairwise hostility predicate for this encounter (ADR-0039 A3.6);
    /// `None` is the default: every pair of different sides hostile.
    pub hostility: Option<&'a Hostility>,
```

`opposed` (`definition.rs:192-201`) keeps its signature and changes its body:

```rust
/// Two different entities, both with a side, opposed under this encounter's
/// predicate (ADR-0039 A3.6; S-A3).
pub fn opposed(world: &World, a: EntityId, b: EntityId) -> bool {
    if a == b {
        return false;
    }
    match (side_of(world, a), side_of(world, b)) {
        (Some(side_a), Some(side_b)) => match world.combat() {
            Some(state) => state.hostility.opposed(side_a, side_b),
            None => side_a != side_b,
        },
        _ => false,
    }
}
```

`crates/crpg-sim/src/combat/start.rs`: the single `CombatState` literal
(`start.rs:1042-1052`) gains:

```rust
        hostility: spec.hostility.cloned().unwrap_or_default(),
```

`crates/crpg-sim/src/lib.rs`: add `HOSTILE_BELOW`, `Hostility` to the
`pub use combat::{...}` list (`lib.rs:39-53`).

Mechanical edits to every existing `EncounterSpec` literal: add
`hostility: None` as a field (position irrelevant in a struct literal). At
`70eb3c40` `grep -rn "EncounterSpec {" crates --include=*.rs` finds 64
literals in 33 files: in `crates/crpg-sim/src/history/tests.rs:339-347`,
`crates/crpg-sim/tests/{combat.rs,combat_costs.rs,combat_multi.rs,
combat_persistence.rs,history.rs,history_end_encounter.rs,interest_facts.rs,
legal_actions.rs,rt_contract.rs,rt_mode.rs,surface_stats_contract.rs}` and
`crates/crpg-sim/tests/support/{mod.rs,history_schedule.rs,
history_v2_schedule.rs,surface_schedule.rs}`, plus the non-sim files
enumerated in T183a **Owns** (`crates/crpg-game/src/placed.rs:187-194`,
`crates/crpg-godot/src/core/authority.rs:838-848`,
`crates/crpg-cli/src/combat_apply.rs:276`, and the test files listed).
Every one is a one-line mechanical change; no other line of those files
changes.

### Behaviour

- **H-1 The predicate.** For a table built with `Hostility::new`, entries are
  stably sorted by `(from, to)` and the first of an equal pair in input
  order wins. `disposition(from, to)` returns the first entry matching the
  pair, else `None`. `regards_hostile` is `true` when `disposition` is
  `None` or `Some(d)` with `d < HOSTILE_BELOW` (0). `opposed(a, b)` is
  `false` if `a == b`; else for `(F(x), F(y))` it is
  `regards_hostile(x, y) || regards_hostile(y, x)`; else `true`. On the
  empty/default table this is exactly `a != b` for every `Side` pair.
- **H-2 Where `opposed` gets the predicate.** If `world.combat()` is
  `Some(state)`, `opposed` asks `state.hostility` for all entities with a
  `Side` (combatants and creature records), not only combatants; if there is
  no active encounter, it uses today's `side_a != side_b` (equivalent to
  the empty table). `side_of`, `live_sides`, `fight_is_live` and
  `engagement_due`'s structure do not change.
- **H-3 Default and bytes.** `EncounterSpec.hostility: None` starts
  `CombatState.hostility: Hostility::default()`. The field is skipped in
  JSON when `is_empty()`, so every no-relations world's JSON, `state_hash`
  and `history_hash` are identical to the base; a saved world without the
  field loads as empty (serde `default`). A non-empty table serializes as
  `"hostility":{"entries":[{"from":...,"to":...,"disposition":...}]}` after
  `pending_joins`, round-trips equal, and changes the hash. No
  `CombatDefinition` field, legacy 15-field shape, event, journal, history
  version or schema changes.
- **H-4 Relation mapping.** `disposition >= 0` in both directions:
  `regards_hostile` false both ways, so `opposed` false both ways and the two
  sides are still distinct `Side`s for `side_of`/`live_sides`. One direction
  `>= 0` and the other absent: the absent direction is hostile, so `opposed`
  is true in both argument orders. Either direction `< 0`: opposed true even
  if the other direction is `>= 0`. Two `Side::Faction` values with different
  `Ulid`s are two sides regardless of display names; the sim has no name
  input. A `Side::Alone(e)` is opposed to every unequal side regardless of
  the table.
- **H-5 Same side.** `opposed` returns false for `a == b` and
  `Hostility::opposed` returns false for equal `Side`s even if a self
  relation is negative; the same faction is never hostile to itself.
- **H-6 Call sites.** `crates/crpg-sim/src/combat/definition.rs:488`
  (`engagement_due`) and `crates/crpg-server/src/host/resolve.rs:174`
  (`approachable`, called at `host/admission.rs:383`, `host/approach.rs:83`,
  `:188`) keep their source text and signatures and inherit the predicate
  through `opposed`. Existing direct assertions in
  `crates/crpg-sim/tests/sides.rs:264-276` run under the empty default and
  still pass. No other production `opposed` call site exists
  (`grep -rn "opposed(" crates --include=*.rs` outside `crpg-data`/tests
  finds only those).
- **H-7 No new error or panic.** No `CombatError`, `HistoryError`,
  `CombatDefinition` load check or validation error is added; any `Ulid`
  pair is legal data. `Hostility::new` is infallible.

### Tests

New file `crates/crpg-sim/tests/hostility.rs` (with `mod support;` as
`tests/sides.rs:9` does; build specs manually with `Fixture::bundle()` and
the `EncounterSpec` literal including `hostility`, or use a local helper
`spec(fx, &hostility)`). `f1 = u(131)`, `f2 = u(132)`, `f3 = u(133)`,
entities from `Fixture::start` or `World::spawn`.

- **hostility_predicate_truth_table** (`Hostility` methods and H-1). Empty
  table: `opposed(F(f1), F(f2))`, `opposed(F(f1), F(f1)) == false`,
  `opposed(F(f1), A(e))`, `opposed(A(e), F(f1))`, `opposed(A(e1), A(e2))`,
  `opposed(A(e1), A(e1)) == false`; `regards_hostile(f1, f2) == true`;
  `disposition(f1, f2) == None`. Table `[(f1, f2, 0)]`: `disposition ==
  Some(0)`, `regards_hostile(f1, f2) == false`, `regards_hostile(f2, f1) ==
  true`, `opposed(F(f1), F(f2)) == true` (one way only). Add `(f2, f1, 0)`:
  `opposed` false both orders. Add `(f1, f2, -1)`: `regards_hostile` true.
  `HOSTILE_BELOW == 0`.
- **first_entry_wins_and_new_sorts** (H-1). `Hostility::new([(f2, f1, 5),
  (f1, f2, 0), (f1, f2, -5)])`: `disposition(f1, f2) == Some(0)`,
  `disposition(f2, f1) == Some(5)`, `is_empty() == false`;
  `Hostility::new([]) == Hostility::default()` and `is_empty() == true`.
  Re-serializing a hand-built unsorted table preserves its bytes and lookup
  still finds the first listed pair.
- **both_ways_nonnegative_stops_opposed_in_sim** (AT14 sim clause, H-2/H-4).
  Three-combatant fixture with A in `f1`, B in `f2`, C in `f1`, started in
  TB with `hostility: Some(&Hostility::new([(f1, f2, 0), (f2, f1, 0)]))`:
  `opposed(&w, a, b) == false`, `opposed(&w, b, a) == false`,
  `side_of(&w, a) == Some(F(f1))`, `side_of(&w, b) == Some(F(f2))` (still
  two sides), `opposed(&w, a, c) == false` (same side), `fight_is_live(&w)
  == true`. Repeat with disposition `5` both ways: same results.
- **one_way_nonnegative_still_opposes_in_sim** (AT14 one-way clause, H-4).
  Same fixture with only `(f1, f2, 0)`: `opposed(&w, a, b) == true` and
  `opposed(&w, b, a) == true` (B has no relation to A, hence hostile).
  Control with `(f1, f2, 0), (f2, f1, -1)`: still true both orders.
- **negative_disposition_stays_hostile** (H-1/H-4). Table `[(f1, f2, -1),
  (f2, f1, 5)]`: `regards_hostile(f1, f2) == true`,
  `regards_hostile(f2, f1) == false`, `opposed` true both orders; table
  `[(f1, f1, -1)]` still `opposed(F(f1), F(f1)) == false` and
  `opposed(&w, a, c) == false`.
- **same_named_factions_stay_two_sides_in_sim** (AT14 same-name clause).
  Construct two `crpg_data::Faction` documents with distinct ids `f1`, `f2`,
  distinct slugs and the same `name` key (e.g. `"shared.name"`), set A's
  creature faction to `f1` and B's to `f2`, start with `hostility: None`:
  `side_of` gives `F(f1)` and `F(f2)` (not equal) and `opposed(&w, a, b)`
  is true; with both-ways disposition 0 they are still two distinct
  `Side::Faction` values and `opposed` is false. Names feed no sim input
  (`definition.rs:169-179`).
- **no_relations_keeps_bytes_hashes_and_load_shape** (AT14 no-relations
  clause, H-3). Start A/B/C with `f1`/`f1`/`f2` and `hostility: None`:
  `serde_json::to_string(&w)` contains no `"hostility"`; a second start with
  `Some(&Hostility::default())` serializes to the identical JSON and has the
  same `state_hash`; deserialize that JSON into `World`, assert equality and
  equal `state_hash`; an old JSON with no `hostility` field also loads with
  the same equality. Remove the field from a world with non-empty table:
  loading yields the default empty table and `opposed` is true. The golden
  guard is the Definition of done diff (no golden file changes).
- **relations_round_trip_and_change_hash** (H-3). With `f1`/`f2` and
  `Hostility::new([(f1, f2, 0), (f2, f1, 0)])`: JSON contains `"hostility"`,
  round-trips to an equal `World` with equal `state_hash`, `state_hash`
  differs from the no-relations start, and the serialized table has entries
  in ascending `(from, to)` order.
- **engagement_due_reads_the_predicate** (H-6). Use an RT fixture with the
  standard two combatants in `f1`/`f2`, movers 2 m apart and one
  `EngageTriggerWire::Proximity` rule (the shape of
  `crates/crpg-sim/tests/engage.rs:504-567`), started with
  `Hostility::new([(f1, f2, 0), (f2, f1, 0)])`: `engagement_due(&w) ==
  false`; the same world with `Hostility::new([(f1, f2, 0)])` (one way) or
  no relations has `engagement_due(&w) == true`. Existing
  `tests/engage.rs`, `tests/sides.rs` and server approach tests still pass
  unchanged with default `None`.

### Owns

- `crates/crpg-sim/src/combat/definition.rs`
- `crates/crpg-sim/src/combat/start.rs`
- `crates/crpg-sim/src/lib.rs`
- `crates/crpg-sim/tests/hostility.rs`
- `crates/crpg-sim/AGENTS.md`
- `docs/architecture/crpg-sim.md`
- Mechanical one-line `hostility: None` additions (no other change):
  `crates/crpg-sim/src/history/tests.rs`,
  `crates/crpg-sim/tests/{combat.rs,combat_costs.rs,combat_multi.rs,combat_persistence.rs,history.rs,history_end_encounter.rs,interest_facts.rs,legal_actions.rs,rt_contract.rs,rt_mode.rs,surface_stats_contract.rs}`,
  `crates/crpg-sim/tests/support/{mod.rs,history_schedule.rs,history_v2_schedule.rs,surface_schedule.rs}`,
  `crates/crpg-cli/src/combat_apply.rs`, `crates/crpg-cli/tests/demo.rs`,
  `crates/crpg-cli/tests/play.rs`, `crates/crpg-game/src/placed.rs`,
  `crates/crpg-game/tests/overrides.rs`,
  `crates/crpg-game/tests/overrides_contract.rs`,
  `crates/crpg-godot/src/core/authority.rs`,
  `crates/crpg-net/tests/events_v2.rs`,
  `crates/crpg-net/tests/support/fixture.rs`,
  `crates/crpg-script/tests/{action_bindings.rs,audit_gaps.rs}`,
  `crates/crpg-script/tests/support/mod.rs`,
  `crates/crpg-testkit/tests/ai_fixture/mod.rs`,
  `crates/crpg-testkit/tests/host_movement.rs`,
  `crates/crpg-testkit/tests/support/{combat.rs,headless.rs,srd.rs}`.

## T183b — `Sides::hostile` reads the shared predicate (`crpg-ai`)

### Interface

`crates/crpg-ai/src/sides.rs` (imports add
`use crpg_sim::{Hostility, Side};`; `SideId`, `SidesError` and existing
method signatures stay unchanged):

```rust
pub struct Sides {
    entries: Vec<(EntityId, SideId)>,   // existing partition view, unchanged
    sides: Vec<(EntityId, Side)>,       // ascending EntityId, same order
    hostility: Hostility,
}
impl Sides {
    /// Existing constructor, unchanged: sorts by `EntityId`, least duplicate
    /// first. Its sides are distinct synthetic `Side::Faction` values (one per
    /// `SideId`) under the empty default predicate.
    pub fn new(entries: Vec<(EntityId, SideId)>) -> Result<Self, SidesError>;

    /// Relation-aware constructor: each entity's real [`Side`] and the shared
    /// pairwise predicate (`crpg_sim::Hostility`). Sorts by `EntityId`; the
    /// least duplicate is `SidesError::Duplicate`.
    pub fn from_sides(
        entries: Vec<(EntityId, Side)>,
        hostility: Hostility,
    ) -> Result<Self, SidesError>;

    /// The existing partition view, ascending `EntityId` (synthetic ids for
    /// `from_sides`: distinct `Side` values numbered ascending from 0).
    pub fn entries(&self) -> &[(EntityId, SideId)];

    /// The existing partition lookup.
    pub fn side(&self, entity: EntityId) -> Option<SideId>;

    /// The entity's side as the sim names it, if listed.
    pub fn sim_side(&self, entity: EntityId) -> Option<Side>;

    /// The predicate this table consults.
    pub fn hostility(&self) -> &Hostility;

    /// Both listed and opposed under the predicate; never `hostile(e, e)`
    /// and unlisted entities are hostile to no one.
    pub fn hostile(&self, a: EntityId, b: EntityId) -> bool {
        match (self.sim_side(a), self.sim_side(b)) {
            (Some(left), Some(right)) => self.hostility.opposed(left, right),
            _ => false,
        }
    }
}
```

`crates/crpg-ai/src/lib.rs` keeps `pub use sides::{SideId, Sides, SidesError};`
(`lib.rs:32`) and its doc sentence changes to say the caller supplies both
sides and the shared predicate. `crates/crpg-ai/src/mvp.rs:74` is unchanged:
`decide` still calls `sides.hostile(actor, *entity)`; only the body of
`Sides::hostile` changes. No dependency change.

### Behaviour

- **A-1 Default path.** `Sides::new` maps `SideId(n)` to
  `Side::Faction(Ulid::from_u128(u128::from(n)))` internally, stores
  `Hostility::default()`, and `hostile` asks `Hostility::opposed`: two
  different side ids are distinct factions, hence opposed; the same id is
  the same faction, hence not; unlisted or self are false. This is exactly
  today's `left != right` (`sides.rs:78-84`), so `U1`–`U3`
  (`tests/mvp_unit.rs:63-139`), `g3_tb_same_side_is_not_hostile`
  (`crates/crpg-testkit/tests/ai_mvp.rs:110`), `g17_rt_no_hostile` and
  `g23_tb_approach_target_is_the_nearest_hostile` are unchanged.
- **A-2 Predicate path.** `Sides::from_sides(entries, hostility)` stores each
  entity's `crpg_sim::Side`; `hostile(a, b)` is `false` unless both are
  listed, else `hostility.opposed(side(a), side(b))`. Thus `disposition >= 0`
  both ways stops hostility in both argument orders; one way only leaves the
  absent direction hostile, so the pair stays hostile; a negative in either
  direction is hostile; two distinct `Side::Faction` ids are two sides
  regardless of display names. Self is never hostile because equal sides are
  not opposed; an unlisted entity is hostile to no one.
- **A-3 No partition for the predicate.** The predicate path uses only
  `Side` and `Hostility`; `SideId` numbering is derived for the compatibility
  accessors only (`from_sides`: distinct `Side` values collected ascending
  and numbered `0..` in ascending `Side` order, then assigned to the sorted
  entries; deterministic, no map iteration order). It never affects
  `hostile`.
- **A-4 Purity and determinism.** `Sides` remains `Clone`, `Default`,
  `PartialEq`, `Eq`, `Debug`; no floats, no `HashMap`/`HashSet`, no RNG, no
  clock, no I/O, no new crate edge. `decide` stays read-only; only the
  hostiles filter at `mvp.rs:69-78` reads `hostile`.
- **A-5 Compatibility.** Existing `Sides::new` call sites in
  `crates/crpg-godot/src/core/authority/v4.rs:155-169`,
  `crates/crpg-server/src/main.rs:742-750`, server/godot tests and
  `crates/crpg-testkit/tests/ai_fixture/mod.rs:105-113` compile without
  edits. A host with relations builds `Hostility` (from the definition in
  F0l/F0m-1) and calls `Sides::from_sides(entities mapped to
  crpg_sim::Side, hostility)`. The old display-string/u32 hosts are not made
  relation-aware here; that is F0l/F0m-1's row (A3.6 says the host's
  relation read is proven by AT16, not AT14).

### Tests

New file `crates/crpg-ai/tests/hostility.rs` (imports:
`use crpg_ai::{Sides, SideId, SidesError}; use crpg_core::{EntityMeta, Ulid};
use crpg_sim::{Hostility, Side, World};`; `f1 = u(131)`, `f2 = u(132)`,
`f3 = u(133)`; entities via `World::new(7).spawn(EntityMeta {})`).
Existing `tests/mvp_unit.rs` and `tests/approach_unit.rs` are unedited and
must pass.

- **default_predicate_matches_partition_behaviour** (A-1, A-2). On a world
  with `e0 < e1 < e2 < e3`: `sides = Sides::from_sides(vec![(e0, F(f1)),
  (e1, F(f2)), (e2, F(f1))], Hostility::default())`; `hostile(e0, e1)` and
  `hostile(e1, e0)` true; `hostile(e0, e2)`, `hostile(e0, e0)`,
  `hostile(e0, e3)`, `hostile(e3, e0)` false; `sides.sim_side(e2) ==
  Some(F(f1))`, `sides.sim_side(e3) == None`; `sides.hostility()` is
  `&Hostility::default()`. Also `A(e0)` vs `A(e1)` from a second
  `from_sides` table are hostile, `A(e0)` vs `A(e0)` is not. Control:
  `Sides::new(vec![(e0, SideId(1)), (e1, SideId(2))])` keeps the same
  answers and `entries()`/`side()` as before.
- **both_ways_nonnegative_stops_hostility_in_ai** (AT14 AI clause, A-2).
  `h = Hostility::new([(f1, f2, 0), (f2, f1, 0)])`, `s = Sides::from_sides(
  [(e0, F(f1)), (e1, F(f2))], h)`: `s.hostile(e0, e1) == false`,
  `s.hostile(e1, e0) == false`, `s.sim_side(e0) == Some(F(f1))`,
  `s.sim_side(e1) == Some(F(f2))` (still two sides). Repeat with `5` both
  ways: same false answers.
- **one_way_nonnegative_still_hostile_in_ai** (AT14 one-way clause, A-2).
  `Hostility::new([(f1, f2, 0)])`: `s.hostile(e0, e1) == true` and
  `s.hostile(e1, e0) == true` (B has no relation to A). Control
  `Hostility::new([(f1, f2, 0), (f2, f1, -1)])`: still true both ways.
- **negative_disposition_stays_hostile_in_ai** (A-2).
  `Hostility::new([(f1, f2, -1), (f2, f1, 5)])`: hostile both ways.
- **same_named_factions_stay_two_sides_in_ai** (AT14 same-name clause,
  A-2). Distinct `f1`, `f2` (as two factions with the same display name
  would be; `Sides` has no name input at all):
  `Sides::from_sides([(e0, F(f1)), (e1, F(f2))], Hostility::default())` has
  `hostile(e0, e1) == true`; the same two entities both `F(f1)` has
  `hostile(e0, e1) == false`; with both-ways disposition `0` between `f1`
  and `f2`, `hostile(e0, e1) == false` while `sim_side` stays distinct.
- **from_sides_sorts_and_refuses_least_duplicate** (A-2/A-3).
  `Sides::from_sides(vec![(e2, F(f1)), (e0, F(f2))], Hostility::default())`
  has `entries()` in ascending `EntityId`, `side(e2) == Some(...)`,
  `sim_side(e0) == Some(F(f2))`; duplicate `e1` twice returns
  `SidesError::Duplicate { entity: e1 }`; `Sides::default()` has empty
  entries and `hostile(e0, e1) == false`. `sim_side` on an entry listed via
  `Sides::new` returns `Some(Side::Faction(...))` matching its `SideId`.
- **hostility_accessor_returns_the_supplied_predicate** (A-2).
  `Sides::from_sides([(e0, F(f1)), (e1, F(f2))], h).hostility() == &h`; the
  predicate is not copied into a second rule.

### Owns

- `crates/crpg-ai/src/sides.rs`
- `crates/crpg-ai/src/lib.rs`
- `crates/crpg-ai/src/mvp.rs` (only if a doc/comment touch is needed; the
  `sides.hostile` call itself is unchanged)
- `crates/crpg-ai/tests/hostility.rs`
- `crates/crpg-ai/AGENTS.md`
- `docs/architecture/crpg-ai.md`

## Errors

No new error variant or text in `crpg-sim` or `crpg-ai`. `Hostility::new`
and `Hostility::opposed` are infallible; `Sides::from_sides` returns the
existing `SidesError::Duplicate { entity }` with the unchanged
`Duplicate at sides/{entity:?}` text (`crates/crpg-ai/src/sides.rs:36-43`).
No `crpg-data`, `crpg-rules` or `crpg-game` error changes.

## What must not change

- Every golden under `crates/crpg-sim/tests/goldens` and
  `crates/crpg-testkit/goldens`, byte for byte, after every part; run the
  golden diff in the Definition of done. No re-bless.
- Every `CombatDefinition` field, its legacy 15-field serialization, the
  history event vocabulary and `HISTORY_VERSION == 4`, and every
  `state_hash`/`history_hash` for a no-relations world.
- Every existing test and test-support file except the mechanical one-line
  `hostility: None` additions to the 64 `EncounterSpec` literals listed in
  T183a Owns; in particular `crates/crpg-sim/tests/sides.rs`,
  `crates/crpg-sim/tests/engage.rs`, `crates/crpg-ai/tests/mvp_unit.rs`,
  `crates/crpg-testkit/tests/ai_mvp.rs` are unedited. Any other failing or
  edited existing test is a stop-and-report.
- Existing public signatures and semantics of `side_of`, `fight_is_live`,
  `opposed`'s signature, `Sides::new`, `Sides::entries`, `Sides::side`,
  `SideId` and `SidesError`; `crpg-data`, `crpg-rules`, `crpg-core`,
  `crpg-game`'s logic, `crpg-server`'s logic, `crpg-godot`'s logic, schemas,
  `campaigns/`, `rulesets/`.
- No new dependency; no `HashMap`/`HashSet`; no floats in `crpg-sim` beyond
  existing spatial ones (none here) and none in `crpg-ai`.

## Definition of done

**T183a** (base `<base>` = the batch base commit):
```
cargo fmt --all
cargo clippy -p crpg-sim --all-targets --locked -- -D warnings
cargo test -p crpg-sim --locked
cargo check --workspace --all-targets --locked
git diff --exit-code <base> -- crates/crpg-sim/tests/goldens crates/crpg-testkit/goldens
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```
**T183b**:
```
cargo fmt --all
cargo clippy -p crpg-ai --all-targets --locked -- -D warnings
cargo test -p crpg-ai --locked
cargo check --workspace --all-targets --locked
git diff --exit-code <base> -- crates/crpg-sim/tests/goldens crates/crpg-testkit/goldens
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```
After T183b, `git diff --name-only <base>` lists only the Owns files of the
two parts. Documentation (signed, in the part named): T183a extends
`docs/architecture/crpg-sim.md` "Sides (T157a, ADR-0029 Amendment 1)"
(`:545-552`) with the `Hostility` rule, carrier and no-relations byte rule
and adds the public names to `crates/crpg-sim/AGENTS.md` with traps (field in
`CombatState`, skip-when-empty, no `CombatDefinition` change, no floats/no
HashMap, S0b banned substrings in `definition.rs`); T183b extends
`docs/architecture/crpg-ai.md` `sides` section (`:55-60`),
`crates/crpg-ai/AGENTS.md` "Hostility is the caller's table" (`:47-48`) and
the crate doc (`lib.rs:13-14`) with the shared predicate and `from_sides`.

## Out of scope

- Wiring faction relations from the definition into `EncounterSpec.hostility`
  or `Sides::from_sides` in any host (`crpg-game` `Relations` → `Hostility`,
  `crpg-godot`, `crpg-server`, `crpg-cli`, `crpg-testkit` fixtures); that is
  a later `crpg-game` step plus F0l/F0m-1/F0n (T193 Reading 12, AT16).
- Changing `live_sides`, `fight_is_live`, rollover/RT-end gates or
  target-legality rules (A3.6 does not ask for them).
- Removing `SideId`/the old partition API or migrating existing hosts to
  factions (F0l/F0m-1).
- `crpg-data` validation for duplicate/self relations; the threshold as a
  ruleset field; campaign-scope standing (A2.1) changes.
- Any code in this draft, contract edits under `tasks/`, ADR edits.

## Open questions for the architect

1. **Carrier name and file.** Pick `crpg_sim::Hostility` in
   `crpg-sim/src/combat/definition.rs`. Options: new `combat/hostility.rs`
   (requires updating `tests/source_walk.rs:143-181`, `:589-608`), or a
   trait/closure predicate (cannot be serialized in `World`). With a new
   file, the source-walk lists and its "ten combat files" message change.
2. **Where stored: `CombatState.hostility` vs `CombatDefinition.hostility`.**
   Pick `CombatState` (last field, derived skip-when-empty; no legacy
   `CombatDefinition` serialize/repr/`definition_is_legacy` edits). If the
   architect prefers the definition, H-3 changes to the hand-written
   serializer and `CombatDefinitionRepr`, and `definition_is_legacy` must
   include `hostility.is_empty()`.
3. **Spec field shape.** Pick `EncounterSpec.hostility: Option<&'a
   Hostility>` (`None` = default; 64 mechanical `hostility: None` edits).
   Options: `&'a Hostility` with a `Hostility::EMPTY` const (every literal
   names `&Hostility::EMPTY`, no temporary lifetime issue if const), or owned
   `Hostility` (`Hostility::default()` at each literal). If owned, start
   needs no clone.
4. **Hostility wire shape.** Pick `{"entries":[{"from","to","disposition"}]}`
   with stable sort in `new`, first duplicate wins, linear first match on
   load. Options: reject unsorted/duplicate tables at load with a new world
   load error (needs a `World` coherence check and error text), or
   `#[serde(transparent)]` bare array (custom `Deserialize` normalization).
   I did not add a load error.
5. **Threshold constant duplication.** Pick `crpg_sim::HOSTILE_BELOW = 0`;
   `crpg_game::relations::HOSTILE_BELOW = 0` already exists
   (`crates/crpg-game/src/relations.rs:10`). F0r cannot edit `crpg-game`'s
   logic under this row, so the two constants will agree by test/citation
   until the later `crpg-game` carrier-fill step; a later step could make
   `crpg-game` re-export or test equality. Alternative: omit the sim
   constant and write `0` in `regards_hostile`, which leaves one named
   constant only in `crpg-game`.
6. **Does a friendly pair end a fight?** Pick: keep `live_sides` counting
   distinct `Side`s, so two factions with both-ways `disposition >= 0`
   remain two sides and `fight_is_live` stays true while both are alive.
   Option B: make `fight_is_live`/`live_sides` require an opposed pair
   (or a hostile edge), which would end fights when relations stop all
   hostility and would change many gates listed in Reading 7; A3.6/F0r do
   not name it. This is the largest semantic risk in the fact pack (§8).
7. **`opposed` scope with records and no encounter.** Pick: active
   `CombatState.hostility` applies to every entity with `side_of` in that
   world; no active encounter falls back to `side_a != side_b`. Alternative:
   apply the table only to combatants and leave creature records on the
   default (would make `opposed(record, combatant)` inconsistent); or store
   the table on `World` instead of the encounter (new `World` field, new
   hash shape, `Store`/load changes).
8. **Mechanical literal edits in T183a vs companion parts.** Pick: T183a
   edits the 64 `EncounterSpec` literals (one line each, 17 non-sim files)
   in the same commit, as T017d's narrow downstream adapter fix did.
   Options: companion parts per crate (more commits; brief asks two parts)
   or defaulting via `#[non_exhaustive]`/builder (breaks every external
   literal outright). Same question for the 17 non-sim files' ownership.
9. **T183b API: additive vs replace `SideId`.** Pick: additive
   `Sides::from_sides` + `sim_side` + `hostility`, keeping `SideId` and the
   old `new` constructor so 12 host/test files stay untouched and U1–U3 stay
   byte-identical. Options: (A) replace entries with `(EntityId, Side)` and
   delete `SideId`, updating every host/test — matches "the AI no longer
   needs a partition" more literally but breaks `crpg-godot`, `crpg-server`
   and tests in this row; (B) keep `SideId` and make the predicate over
   `SideId` pairs — cannot read the Ulid-keyed definition table without a
   mapping. If the architect wants A, the affected files are
   `crates/crpg-ai/tests/mvp_unit.rs`, `crates/crpg-godot/src/core/authority/v4.rs`
   and its tests, `crates/crpg-server/src/main.rs` and its seven server test
   files, and `crates/crpg-testkit/tests/ai_fixture/mod.rs`; also decide
   what display-string/u32 hosts map to `Side` before F0l.
10. **`Sides::new` synthetic side mapping.** Pick:
    `SideId(n)` → `Side::Faction(Ulid::from_u128(n as u128))` internally;
    default empty predicate gives exactly the old inequality rule. Option:
    keep a tagged internal `SideKey::{Partition(SideId), Sim(Side)}` enum
    (no synthetic Ulid, slightly more code; `sim_side` would return `None`
    for partition entries). I chose synthetic so `sim_side` always answers.
11. **`from_sides` compatibility accessors.** Pick: `entries()`/`side()`
    return synthetic `SideId`s numbered by ascending distinct `Side`;
    alternative: leave `entries()`/`side()` returning empty/`None` for
    `from_sides`, or change them to return `Side` (breaking existing
    callers/tests). This affects only the legacy accessors, never `hostile`.
12. **Sides with duplicate or same-`Alone` entries.** Pick: duplicate
    `EntityId` is `SidesError::Duplicate` as today (least entity); two
    different entities listed with the same `Side::Alone(e)` are treated as
    the same side (not hostile), because `Hostility::opposed` compares `Side`
    values; callers should use `Side::Alone(entity)` per entity. Option:
    reject duplicate `Side::Alone` values or force `Alone` to the listed
    entity's own id inside `from_sides` (would make `from_sides` dependent on
    the listed entity rather than its `Side` value).
13. **AI test file and `decide` coverage.** Pick: new
    `crates/crpg-ai/tests/hostility.rs` tests `Sides::hostile` directly;
    `decide`'s only call site `mvp.rs:74` is unchanged and covered by
    existing testkit `g3`/`g17`/`g23`. Option: add a testkit
    `ai_mvp`/host contract test that starts an encounter with relations and
    observes `Decision::Act`/`Move` against a non-hostile faction — that
    needs `crpg-data` in a fixture and crosses T183's two-crate scope; I
    left it out, and note the AT14 host half is explicitly AT16/A3.9's.
14. **Which display same-name test layer.** Pick: sim test constructs two
    `crpg_data::Faction` documents with the same `name` and distinct ids; AI
    test proves `Sides` takes only `Side::Faction(Ulid)` (no names) and
    keeps two ids distinct. Option: a single `crpg-testkit` test over a
    compiled campaign (requires the T193 `GameDefinition` carrier fill,
    which is out of F0r).

## Agent log

- 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T183-draft-a · Drafted the blind F0r contract with a `crpg-sim` `Hostility` carrier in `CombatState`/`EncounterSpec` whose empty default keeps no-relations bytes and goldens identical, and an additive `crpg-ai` `Sides::from_sides`/shared-predicate path, naming every behaviour test and open choice.
