# Draft contract T183 — the F0r hostility predicate (blind draft B)

Status: **draft for architect comparison** (not approved, not scheduled).
Blind: written without sight of any other draft; no other draft was sought.
Base: `70eb3c40` (`mgr/session-130-batch`, 2026-12-24 UTC). Every
current-code claim cites `file:line` at that base.

Sources, in the order the brief names:
1. `docs/reviews/F0r-hostility-facts.md` (base `727f227`). Re-checked at
   HEAD: the file/line table still holds (`crpg-sim/src/combat/definition.rs`
   keeps `Side` at `:171`, `opposed` at `:193`; T182a–d landed elsewhere in
   the crate). Two fact-pack statements are stale at HEAD and are corrected
   here: §5 ("nothing outside `crpg-data` reads `relations`") — `crpg-game`
   reads it now (`crates/crpg-game/src/relations.rs:21–61`);
   §2's note that ADR A3.6 cites `combat.rs:244–249` — those items are
   `crates/crpg-sim/src/combat/definition.rs:169–216`.
2. Determinism rules (root `AGENTS.md`) and the encounter-spec / history
   schema rules (`crates/crpg-sim/AGENTS.md:194–207`, `:270–307`, `:511–527`);
   how AT14's byte clause is kept is Readings 6–8 and T183a B-3.
3. Form: `tasks/T182.md`, `tasks/T193.md` (Parts, Readings, Shared interface,
   per part Interface / Behaviour / Tests / Owns, Errors, What must not
   change, Definition of done, Out of scope).

ADR rows: F0r `docs/adr/0039-crpg-range-and-scope.md:1794`; A3.6 `:1182–1210`;
AT14 `:1950`; A1.5 names `crpg-ai`'s one change in section A as this
predicate (`:663`). T193 Reading 12 (`tasks/T193.md:130–138`) already records
the key split: "`crpg-sim` cannot name a `crpg-game` type, so F0r defines its
own carrier and a later `crpg-game` step fills it."

Notation: `u(n)` is `Ulid::from_u128(n)`. "Peace pair" is this draft's word
for one unordered faction pair that does **not** oppose.

## Task
Give the encounter one pairwise hostility predicate (ADR-0039 A3.6, row
F0r). `opposed` stops being `side_a != side_b` and reads a predicate carried
in by the encounter spec from the definition; `crpg-ai`'s `Sides::hostile`
reads the same predicate type and the same value semantics. The default is
today's behaviour: every pair of different sides is hostile. Two parts, in
crate order: T183a (`crpg-sim`), T183b (`crpg-ai`). AT14 has no host half
(A3.6 test sentence, `docs/adr/0039-crpg-range-and-scope.md:1208–1210`), so
no host row is inside this contract.

## Parts
| Part | Crate | Scope | Proves |
|---|---|---|---|
| T183a | `crpg-sim` | `Hostility` (the carrier), `EncounterSpec.hostility`, `CombatDefinition.hostility` and its bytes, `opposed` reads it; the mechanical `EncounterSpec` literal edits | AT14 clauses 1–4 in the sim |
| T183b | `crpg-ai` | `Sides` keyed by `crpg_sim::Side`, `Sides::hostile` reads the same predicate | AT14 clauses 1–4 in the AI |

Order: T183a then T183b (T183b names `crpg_sim::Hostility`). One implementer
run each; each part's `tests/<name>_contract.rs` is written by a second model
from that part's Tests section alone, through the public API (T182's
convention). A Claude reviewer reviews each part.

## Readings
Decisions this draft makes; each is approved with it.

1. **Where the predicate lives.** One type, `crpg_sim::Hostility`, in
   `crates/crpg-sim/src/combat/definition.rs` beside `Side` (`:169–179`),
   re-exported by `crates/crpg-sim/src/lib.rs:40–50`. Owner: `crpg-sim`
   (T193 Reading 12). `crpg-ai` depends on `crpg-sim`
   (`crates/crpg-ai/Cargo.toml`, `tools/lint/deps.py:56`), so both readers
   name one type; `crpg-sim` gains no dependency.
2. **Key space.** Pairs are faction `Ulid`s. A side is `Side::Faction(Ulid)`
   or `Side::Alone(EntityId)` (`definition.rs:171–176`); a peace pair can
   only name two factions, so an `Alone` side is opposed to every other side
   and same-named factions stay two sides (AT14 clause 4 falls out of the
   key). No display text enters the predicate anywhere (A3.6: "They never
   come from display text or an operator file").
3. **The default.** `Hostility::default()` holds no peace pair = A3.6's
   "absent means hostile": every pair of different sides is hostile. It is
   exactly today's `side_a != side_b`
   (`crates/crpg-sim/src/combat/definition.rs:193–201`). An absent spec field
   means this default.
4. **How faction relations map onto it** (A3.6 rule, AT14 clauses 2–3). For
   two distinct factions A and B the pair is a peace pair exactly when **both**
   A→B and B→A hold a relation with `disposition >= 0` (`HOSTILE_BELOW`, an
   engine constant 0). Absent either way, or `disposition < 0` in either
   direction, leaves the pair hostile. Duplicates: the first relation from A
   to B in input order wins (parity with `crpg_game::Relations`' first-wins
   table, `crates/crpg-game/src/relations.rs:21–33`). Self-relations are
   ignored (a side is never opposed to itself). The one production
   implementation of this mapping in F0r is `Hostility::from_dispositions`;
   the later `crpg-game` fill step (T193 Reading 12) forwards
   `Faction.relations` (`crates/crpg-data/src/document.rs:393–419`) into it.
5. **The AI side (T183b).** `Sides` stops deriving hostility from label
   inequality ("the AI no longer needs a partition", A3.6): it carries per
   entity `crpg_sim::Side` plus one `Hostility`, and `Sides::hostile` is
   `Hostility::opposed` on those sides. `SideId(pub u32)` stays as a legacy
   **input** label only, mapped by `From<SideId> for Side` to a synthetic
   faction `Ulid::from_u128((1 << 127) | label)`; the reserved top bit keeps
   it distinct from every authored ULID (whose 48-bit timestamp keeps the top
   bit clear for millennia). This keeps every existing `Sides::new` caller
   compiling and behaving identically (Open question 1).
6. **Carriage and bytes.** `EncounterSpec.hostility: Option<&'a Hostility>`
   (`None` = default) carries the predicate in from the definition; start
   copies it into `CombatDefinition.hostility: Hostility`
   (`crates/crpg-sim/src/combat/start.rs:718–741`, the one construction).
   `CombatDefinition` is serialized inside `CombatState.definition`
   (`definition.rs:806–856`) and therefore in every active combat's
   `state_hash`/`history_hash` (`crates/crpg-sim/src/hash.rs:10–45`,
   `crates/crpg-sim/src/history.rs:110–130`, no exclusions).
7. **AT14's byte clause.** The field is serialized **only when non-default**,
   exactly as `engage` (`definition.rs:652–653`) and `movement`; and
   `definition_is_legacy` (`definition.rs:521–527`) requires
   `hostility.is_default()`, so a legacy-shaped definition can never drop the
   field (the T036c `movement` trap, `crates/crpg-sim/AGENTS.md:725–726`).
   With no relations every definition serializes byte-identically to today,
   so every committed golden (target-scoped, `crates/crpg-sim/tests/goldens`,
   `crates/crpg-testkit/goldens`) passes unedited — the golden guard in the
   Definition of done is the clause-1 proof, alongside `sa1`/`sa6`
   (`crates/crpg-sim/tests/sides.rs:132–150`, `:385–398`) and H1.
8. **History schema.** No new `HistoryEvent`, no new journal byte, no
   `HISTORY_VERSION` bump (records never upgrade the version,
   `crates/crpg-sim/AGENTS.md:683`; `movement`/`engage`/`derived` set the
   precedent that definition fields do not bump it). An older build reading a
   relation-carrying save fails the definition's `deny_unknown_fields`
   (`definition.rs:675–679`) exactly as it does for `movement` today. The
   predicate is world state, not an event: it hashes with the world and only
   that.
9. **`opposed` keeps its signature** (`(&World, EntityId, EntityId) -> bool`),
   reading `world.combat()`'s definition, and with no encounter falling back
   to today's `side_a != side_b`. This is why no call site changes code:
   `crpg-server`'s `approachable`
   (`crates/crpg-server/src/host/resolve.rs:169–177`, call at `:174`;
   callers `crates/crpg-server/src/host/admission.rs:383`,
   `crates/crpg-server/src/host/approach.rs:83`, `:188`) keeps compiling
   untouched. A signature change would force a third-crate edit F0r does not
   own (Open question 9).
10. **The predicate is outside an encounter.** Outside a live encounter there
    is no definition to carry one, so `opposed` between two creature records
    or a record and a combatant keeps today's answer. Both production call
    sites run inside an encounter (`engagement_due` requires `world.combat()`,
    `definition.rs:465–467`; `approachable` runs on an admitted combat
    action).
11. **`fight_is_live` and `live_sides` are not in F0r.** The row names
    `opposed` and `Sides::hostile` only; the end-of-fight gates keep counting
    distinct sides (`definition.rs:204–217`; invariant 16,
    `crates/crpg-sim/AGENTS.md:341–347`). Consequence, spelled out in Open
    question 5: two mutually peaceful sides keep a fight "live" while
    nothing opposes and the AI finds no hostile.
12. **No new error.** A `Hostility` is canonical by construction (private
    field, canonicalizing constructors), so start needs no `CombatError`;
    save decode validates the wire pairs and refuses with one custom text
    (`engage`'s pattern, `definition.rs:703–706`). `SidesError` is unchanged
    (`crates/crpg-ai/src/sides.rs:26–50`).
13. **Determinism.** The carrier is a `BTreeSet<(Ulid, Ulid)>` (canonical
    `x < y`, sorted iteration); no `HashMap`/`HashSet`, no floats
    (root `AGENTS.md` bans; `tools/lint/determinism.py` scans both crates).
    Load rejects non-canonical pair lists instead of normalizing them
    (`crates/crpg-sim/AGENTS.md:240–244`: "Deserialize rejects duplicates
    instead of normalizing").
14. **S0b/S1 layout.** The carrier goes in `combat/definition.rs` beside
    `Side`; no new combat child, so `combat/mod.rs`'s module map and
    `tests/source_walk.rs`'s `impl_needles`
    (`crates/crpg-sim/tests/source_walk.rs:425–442`) are untouched. The
    banned-substring scans still read `combat/*.rs`
    (`crates/crpg-sim/AGENTS.md:505–509`): new identifiers avoid those words.

## Shared interface (all parts)
`crates/crpg-sim/src/combat/definition.rs`, exported at the crate root
(`crates/crpg-sim/src/lib.rs:40–50` gains `Hostility`, `HOSTILE_BELOW`):

```rust
/// The engine's hostility threshold: a disposition below it is hostile (ADR-0039 A3.6).
pub const HOSTILE_BELOW: i32 = 0;

/// The pairwise hostility predicate (ADR-0039 A3.6, row F0r).
///
/// Holds exactly the unordered pairs of distinct factions that do not oppose
/// each other; the default (empty) is "absent means hostile", every pair of
/// different sides hostile. Sides are keyed by faction identity, never by
/// name text; a `Side::Alone` is opposed to every other side and never in a
/// peace pair.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hostility {
    /// Canonical pairs `(x, y)`, `x < y`, distinct factions, ascending.
    peaceful: BTreeSet<(Ulid, Ulid)>,
}

impl Hostility {
    /// Canonicalizes `pairs`: each pair sorted `(min, max)`, self-pairs
    /// dropped, duplicates collapsed, output ascending.
    pub fn new(pairs: impl IntoIterator<Item = (Ulid, Ulid)>) -> Self;

    /// The A3.6 mapping over authored relations `(from, to, disposition)`,
    /// input order, first relation from `from` to `to` wins (T183a B-2).
    pub fn from_dispositions(
        relations: impl IntoIterator<Item = (Ulid, Ulid, i32)>,
    ) -> Self;

    /// Whether the two sides are opposed: false for one side; for two
    /// factions, true unless the pair is a peace pair; an `Alone` side is
    /// opposed to every other side.
    pub fn opposed(&self, a: Side, b: Side) -> bool;

    /// Whether this is the default predicate (no peace pairs).
    pub fn is_default(&self) -> bool;

    /// The peace pairs, ascending, each `(x, y)` with `x < y`.
    pub fn peaceful_pairs(&self) -> impl Iterator<Item = (Ulid, Ulid)> + '_;
}
```
`Serialize` writes the canonical pair array (two ULID strings per pair;
`Ulid` serializes as its text form, `crates/crpg-core/src/ulid.rs:92–107`).
There is no public `Deserialize`: the definition's repr decodes
`Vec<(Ulid, Ulid)>`, validates, and folds through `Hostility::new`.

### Where the predicate sits, end to end
`crpg-game` (later fill) → `EncounterSpec.hostility` (T183a B-5) →
`CombatDefinition.hostility` (T183a B-3, serialized, hashed) → `opposed`
(T183a B-4) → host AI rows → `Sides::with_hostility` (T183b) →
`Sides::hostile` (T183b). One value, one type, one rule.

### Every call site of `opposed` / `Sides::hostile`
| Site (base `70eb3c40`) | Code change | Behaviour change |
|---|---|---|
| `crates/crpg-sim/src/combat/definition.rs:488` (`engagement_due`) | none | yes: a peace pair within the proximity distance no longer starts engagement |
| `crates/crpg-server/src/host/resolve.rs:174` (`approachable`; callers `admission.rs:383`, `approach.rs:83`, `:188`) | none | yes: an `OutOfRange` action against a peace-pair target is no longer an approach twin |
| `crates/crpg-sim/tests/sides.rs:264–276` | none | none (default predicate; assertions unedited) |
| `crates/crpg-ai/src/mvp.rs:74` (M-2 hostiles filter) | none | yes when the caller supplies a non-default predicate |
| `crates/crpg-ai/tests/mvp_unit.rs:112–137` (`u3_hostile_cases`) | none | none (default predicate) |
| `crates/crpg-godot/src/core/authority/v4/tests/ai.rs:357–358` | none | none (legacy labels, default predicate) |

## T183a — the predicate in the sim (`crpg-sim`)
### Interface
`crates/crpg-sim/src/combat/definition.rs` (Shared interface above), plus:
```rust
impl CombatDefinition {
    /// The encounter's pairwise hostility predicate (ADR-0039 A3.6).
    /// Serialized only when non-default.
    pub hostility: Hostility,            // last field, after `engage` (`:431`)
}
pub struct EncounterSpec<'a> {
    // ... the seven fields unchanged (`:873–890`) ...
    /// The pairwise hostility predicate; `None` is the default (A3.6).
    pub hostility: Option<&'a Hostility>,
}
/// Whether every pair is two distinct factions in ascending order and the
/// list is strictly ascending (B-3).
fn hostility_pairs_are_valid(pairs: &[(Ulid, Ulid)]) -> bool;   // private
```
`opposed` (`definition.rs:193–201`) keeps its signature; its body becomes:
```rust
pub fn opposed(world: &World, a: EntityId, b: EntityId) -> bool {
    if a == b {
        return false;
    }
    match (side_of(world, a), side_of(world, b)) {
        (Some(side_a), Some(side_b)) => world
            .combat()
            .map_or(side_a != side_b, |state| {
                state.definition.hostility.opposed(side_a, side_b)
            }),
        _ => false,
    }
}
```
Doc updates: `opposed`'s line (`:192`) and the `Side` block's header (`:169`)
gain one A3.6 sentence each. `Side`, `side_for`, `side_of`, `fight_is_live`,
`live_sides` (`:169–217`) are otherwise untouched.

### Behaviour
- **B-1 The carrier.** As the Shared interface. `Hostility::new` sorts each
  pair `(min, max)`, drops `a == b`, collapses duplicates, and keeps the set
  ascending; `opposed` is `a != b && !peaceful(a, b)` for two factions,
  `true` for any pair involving a distinct `Alone`, `false` for `a == b`;
  `is_default` is `peaceful.is_empty()`; `peaceful_pairs` iterates the set's
  ascending canonical order. No float, no `HashMap` (root `AGENTS.md`).
- **B-2 `from_dispositions`.** One pass over the input in order into a
  `BTreeMap<(Ulid, Ulid), i32>` with first-wins insertion (`or_insert`, as
  `crates/crpg-game/src/relations.rs:26–29`); then for each unordered pair
  `{x, y}`, `x != y`, the pair is a peace pair exactly when both
  `disposition(x, y)` and `disposition(y, x)` are `Some(d)` with
  `d >= HOSTILE_BELOW`. Self pairs (`from == to`) are recorded and ignored.
  The three AT14 configurations: none → default; both-ways `0` → peace pair;
  one-way `0` (other side absent) → hostile; any `d < 0` in either direction
  → hostile.
- **B-3 `CombatDefinition.hostility` and its bytes.**
  `definition_is_legacy` (`definition.rs:521–527`) gains
  `&& definition.hostility.is_default()`; the non-legacy `Serialize`
  (`:605–658`) appends `shape.serialize_field("hostility", &self.hostility)`
  after `engage` (`:652–653`) only when `!self.hostility.is_default()`, and
  the `len` sum (`:614–622`) gains `+ usize::from(!self.hostility.is_default())`.
  `CombatDefinitionRepr` (`:675–693`) gains
  `#[serde(default)] hostility: Vec<(Ulid, Ulid)>,` after `engage` (`:691`).
  In `Deserialize` (`:694–791`), **after** the existing `engage` check
  (`:703–706`, so an input failing both reports the engage text), a list
  failing `hostility_pairs_are_valid` is refused with the custom text
  `"hostility pairs must be distinct factions in ascending order"` (self
  pair, reversed pair, duplicate pair, or unsorted list — one text for all
  four). Both decode arms (`:740–783`) carry
  `hostility: Hostility::new(repr.hostility)` where they carry
  `engage: repr.engage` today (`:758`, `:783`), so hostility survives the
  legacy rebuild exactly as `engage` does (`sc2_engage_survives_the_legacy_shape`,
  `crates/crpg-sim/tests/engage.rs:293`).
- **B-4 `opposed`.** As the Interface. With no encounter, or a default
  predicate, the answer is today's `side_a != side_b` for every input;
  `side_of` (`:182–190`) still resolves combatants then creature records, so
  `crates/crpg-sim/tests/sides.rs:264–276` passes unedited.
- **B-5 Carriage.** `EncounterSpec` gains `hostility: Option<&'a Hostility>`
  as its last field. `start` copies it at the one `CombatDefinition`
  construction (`crates/crpg-sim/src/combat/start.rs:718–741`):
  `hostility: spec.hostility.cloned().unwrap_or_default(),` after `engage`
  (`:740`). No start check is added (a `Hostility` is canonical by
  construction; Open question 10).
- **B-6 Engagement.** `engagement_due` (`definition.rs:464–492`) is unchanged
  code; its `opposed` call (`:488`) now honours the predicate. `fight_is_live`
  (`:204–206`) and `live_sides` (`:209–217`) are unchanged (Reading 11).
- **B-7 The mechanical `EncounterSpec` literal edits.** Every `EncounterSpec
  { .. }` literal gains exactly one line `hostility: None,` (or, in
  `tests/support/mod.rs`, the fixture's optional predicate — B-8). 64 sites
  in 28 files at this base; each is one line and changes no behaviour:

| File | Sites (line numbers at `70eb3c40`) |
|---|---|
| `crates/crpg-cli/src/combat_apply.rs` (production) | 276 |
| `crates/crpg-cli/tests/demo.rs`; `tests/play.rs` | 269; 333 |
| `crates/crpg-game/src/placed.rs` (production) | 187 |
| `crates/crpg-game/tests/overrides.rs`; `tests/overrides_contract.rs` | 365; 725 |
| `crates/crpg-godot/src/core/authority.rs` (production) | 839 |
| `crates/crpg-net/tests/events_v2.rs`; `tests/support/fixture.rs` | 1645; 290 |
| `crates/crpg-script/tests/action_bindings.rs`; `tests/audit_gaps.rs`; `tests/support/mod.rs` | 244; 221; 416 |
| `crates/crpg-sim/src/history/tests.rs` | 340 |
| `crates/crpg-sim/tests/combat.rs` | 94, 126, 154, 186, 218, 250, 281, 307, 329, 355, 381, 450, 478, 503, 1695 |
| `crates/crpg-sim/tests/combat_costs.rs` | 433 |
| `crates/crpg-sim/tests/combat_multi.rs` | 302, 694, 715, 742, 769, 1076, 1101, 1158, 1175, 1193, 1210 |
| `crates/crpg-sim/tests/combat_persistence.rs` | 359, 468 |
| `crates/crpg-sim/tests/history.rs`; `tests/history_end_encounter.rs` | 32; 11 |
| `crates/crpg-sim/tests/interest_facts.rs`; `tests/legal_actions.rs` | 57, 282; 142 |
| `crates/crpg-sim/tests/rt_contract.rs`; `tests/rt_mode.rs` | 222; 23 |
| `crates/crpg-sim/tests/support/history_schedule.rs`; `history_v2_schedule.rs`; `surface_schedule.rs` | 298, 403; 320; 370 |
| `crates/crpg-sim/tests/support/mod.rs` | 283, 433, 459, 908 (B-8) |
| `crates/crpg-sim/tests/surface_stats_contract.rs` | 28 |
| `crates/crpg-testkit/tests/ai_fixture/mod.rs`; `tests/host_movement.rs` | 402, 473; 301 |
| `crates/crpg-testkit/tests/support/combat.rs`; `headless.rs`; `srd.rs` | 485; 275; 599 |

  This is the one place T183a touches files outside its crate; Open question
  7 offers the T182s/T182n companion-part split as the alternative.
- **B-8 The fixture can carry one.** `crates/crpg-sim/tests/support/mod.rs`
  gains a `hostility: Option<Hostility>` field on `Fixture` (default `None`)
  and its four spec literals (`:283`, `:433`, `:459`, `:908`) pass
  `hostility: self.hostility.as_ref()`. Existing fixtures keep `None`, so
  every existing test is unchanged.
- **B-9 The unit-table row.** `definition_is_legacy_follows_its_table`
  (`crates/crpg-sim/src/combat/tests.rs:281–330`) gains an 8th row
  `("hostility", |d| d.hostility = Hostility::new([(u(1), u(2))]))`; the table
  is declared `[(&str, Edit); 7]` today and the length becomes 8. (The table
  has no `movement`/`engage` rows today; T183a adds the hostility row only.)

### Tests
Files `tests/hostility.rs` (implementer) and `tests/hostility_contract.rs`
(two-keys writer, public API only), `mod support;`. Fixtures follow
`tests/sides.rs`'s `three()`/`faction()` pattern
(`crates/crpg-sim/tests/sides.rs:39–70`): A is creature 121, B 122, C 123,
factions `f1 = u(131)`, `f2 = u(132)`, plus `f3 = u(133)` where a third side
is needed. "default" means `hostility: None`.
- **H1 `no_relations_keep_the_definition_bytes`** (AT14 clause 1, Reading 7).
  Input: `three()` with `ac_vs_b` factions started default. Expect: the
  world JSON contains no `"hostility"`; it reloads equal with an equal
  `state_hash`; the same fixture started with
  `hostility: Some(&Hostility::default())` serializes **the same bytes**.
  The clause's "including goldens" half is the untouched golden set in the
  Definition of done plus `sa1`/`sa6` (`tests/sides.rs:132–150`, `:385–398`)
  and `sc1`–`sc5` (`tests/engage.rs`) passing unedited.
- **H2 `both_way_relations_stop_two_factions_opposing`** (AT14 clause 2).
  Input: `three()` with A in `f1`, B in `f2`, C in `f3` (three sides) and
  `hostility: Some(&Hostility::from_dispositions([(f1, f2, 0), (f2, f1, 0)]))`
  (the peace pair `(f1, f2)`).
  Expect: `opposed(&w, a, b)` and `opposed(&w, b, a)` are `false`;
  `opposed(&w, a, c)`, `(b, c)` are `true`; `opposed(&w, a, a)` is `false`.
  Behavioural twin: the same world real-time with movers and one
  `EngageRule::Proximity` (the `sc4_proximity_by_distance` setup,
  `tests/engage.rs:506`) gives `engagement_due(&w) == false` for the peace
  pair where the default predicate gives `true`.
- **H3 `one_way_relations_still_oppose`** (AT14 clause 3). Inputs and
  expectations: `from_dispositions([(f1, f2, 5)])` (A→B only) →
  `opposed(a, b)` `true` both ways ("absent means hostile" for B→A);
  `[(f1, f2, 5), (f2, f1, -1)]` → `true`; `[(f1, f2, -1), (f2, f1, 0)]` →
  `true`; control `[(f1, f2, 0), (f2, f1, 0)]` → `false` (H2's case).
- **H4 `same_named_factions_stay_two_sides`** (AT14 clause 4). Input: A in
  `u(201)`, B in `u(202)`, C in `u(203)`; the three creatures carry equal
  `name` text in the fixture (the sim never reads it:
  `crates/crpg-sim/src/creature.rs:235` copies only `faction`). Expect under
  the default: `side_of` returns three distinct `Side::Faction` values and
  every pair is opposed. With `from_dispositions([(u(201), u(202), 0),
  (u(202), u(201), 0)])`: exactly `(A, B)` stops opposing; `(A, C)` and
  `(B, C)` still do. The predicate keys by `Ulid`; no name or locale text
  participates (Reading 2).
- **H5 `alone_sides_are_opposed_to_every_other_side`** (Reading 2). Input:
  `three()` with no factions and a non-default `Hostility` carrying peace
  pairs (which cannot name an `Alone`). Expect: `opposed(bare_a, bare_b)`
  `true`, `opposed(bare_a, factioned)` `true`, `opposed(x, x)` `false` —
  pinning `tests/sides.rs:264–276`'s matrix under a non-default predicate too.
- **H6 `hostility_round_trips_and_faults`** (B-3). Input: started world with
  `from_dispositions([(f2, f1, 0), (f1, f2, 0), (f1, f2, 5)])` (first-wins;
  canonical `(f1, f2)`). Expect: the definition JSON holds
  `"hostility": [["<f1 text>","<f2 text>"]]` (one sorted pair) and the world
  reloads equal with an equal `state_hash`. Faults, each decoded from a
  hand-edited world JSON, each error text
  `"hostility pairs must be distinct factions in ascending order"`: a self
  pair `[[f1, f1]]`; a reversed pair `[[f2, f1]]`; a duplicated pair
  `[[f1, f2], [f1, f2]]`; an unsorted list `[[f2, f3], [f1, f2]]`. Legacy
  twin (mirrors `tests/engage.rs:293`): a legacy-shaped definition whose JSON
  gains `"hostility"` reloads holding the pairs (the field survives the
  15-field rebuild, and a non-default value forces the non-legacy shape).
- **H7 unit tests in `src/combat/tests.rs`** (implementer only): the
  `Hostility::new` canonicalization cases (input order, self-pair, duplicate,
  reversed input); the `from_dispositions` matrix of B-2; the `opposed` matrix
  (two factions default / peace pair, `Alone` rows, `a == b`);
  `is_default`; `hostility_pairs_are_valid` (four faults and the accepted
  boundary shapes, including empty); and the B-9 table row.

### Owns
- crates/crpg-sim/src/combat/definition.rs
- crates/crpg-sim/src/combat/start.rs
- crates/crpg-sim/src/combat/tests.rs
- crates/crpg-sim/src/lib.rs
- crates/crpg-sim/tests/hostility.rs
- crates/crpg-sim/tests/hostility_contract.rs
- crates/crpg-sim/tests/support/mod.rs
- crates/crpg-sim/AGENTS.md
- docs/architecture/crpg-sim.md
- plus the one-line mechanical edits of B-7 (28 files listed there; they are
  edits to files this part does not otherwise own — see Open question 7)

## T183b — `Sides::hostile` reads the predicate (`crpg-ai`)
### Interface
`crates/crpg-ai/src/sides.rs`:
```rust
use crpg_core::Ulid;
use crpg_sim::{Hostility, Side};

/// A legacy side label from a host file or side string (T056a). It maps
/// through `From<SideId> for Side`; hostility is keyed by `Side`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SideId(pub u32);                                // unchanged shape

impl From<SideId> for Side {
    /// `Side::Faction(Ulid::from_u128((1 << 127) | u128::from(label.0)))`.
    fn from(label: SideId) -> Side;
}

pub struct Sides {
    entries: Vec<(EntityId, Side)>,
    hostility: Hostility,
}
impl Sides {
    /// Unchanged signature (T056a). Each `SideId` maps through
    /// `From<SideId> for Side`; the predicate is the default. Sorts by
    /// `EntityId`; the first entity listed twice is `SidesError::Duplicate`.
    pub fn new(entries: Vec<(EntityId, SideId)>) -> Result<Self, SidesError>;

    /// Sides as the sim sees them (ADR-0039 A3.6); the default predicate.
    /// Same sort and duplicate rule as `new`.
    pub fn from_sides(entries: Vec<(EntityId, Side)>) -> Result<Self, SidesError>;

    /// The predicate `hostile` reads; replaces the default (consumes).
    pub fn with_hostility(self, hostility: Hostility) -> Self;

    /// The predicate `hostile` reads.
    pub fn hostility(&self) -> &Hostility;

    /// The entries, ascending `EntityId`.
    pub fn entries(&self) -> &[(EntityId, Side)];            // return type changes

    /// The entity's side, if listed.
    pub fn side(&self, entity: EntityId) -> Option<Side>;      // return type changes

    /// Both listed and opposed under the predicate (so never `hostile(e, e)`).
    pub fn hostile(&self, a: EntityId, b: EntityId) -> bool;
}
```
`SidesError` and its `Display` (`crates/crpg-ai/src/sides.rs:26–50`) are
unchanged. `crates/crpg-ai/src/lib.rs:32` re-exports `SideId`, `Sides`,
`SidesError` as today. The module doc (`sides.rs:1–7`) is rewritten: "Two
listed entities are hostile exactly when the carried predicate says their
sides are opposed; with the default predicate, exactly when their sides
differ. An unlisted entity is hostile to no one and no one is hostile to it."
`crates/crpg-ai/src/lib.rs:13–14` ("Hostility is caller-supplied") keeps its
meaning and gains "as `Side`s plus a `Hostility`".

### Behaviour
- **I-B1 Storage and constructors.** `new` and `from_sides` both sort by
  ascending `EntityId` and report the least duplicate
  (`sides.rs:55–63`'s rule unchanged); `new` maps each label through
  `From<SideId> for Side` (Reading 5). `with_hostility` replaces the default
  predicate; `hostility` returns it. `Sides::default()` is empty entries and
  the default predicate (derived `Default` still holds).
- **I-B2 `hostile`.** `match (self.side(a), self.side(b)) { (Some(x), Some(y))
  => self.hostility.opposed(x, y), _ => false }`. With the default predicate
  this is exactly today's `left != right` (`sides.rs:78–84`) for every input,
  including `hostile(e, e)` and unlisted entities.
- **I-B3 `decide` is unchanged code.** The M-2 filter keeps calling
  `sides.hostile(actor, *entity)` (`crates/crpg-ai/src/mvp.rs:69–78`, the only
  production call site); M-3/M-4/M-5 (`mvp.rs:81–138`) are untouched, so
  decision order, tie-breaks and purity (M-9) hold.
- **I-B4 Determinism.** No float, no `HashMap`/`HashSet`, no new dependency
  (`crpg-ai`'s allowed edges are `crpg-core`, `crpg-rules`, `crpg-sim`,
  `crpg-nav` and no dev edges: `tools/lint/deps.py:56`). `Side` is `Copy +
  Ord` (`definition.rs:170`), so the binary searches and sorts are unchanged.
- **I-B5 Zero external fallout.** `Sides::new`'s signature, `SideId`'s shape
  and `SidesError` are unchanged, and no crate outside `crpg-ai` reads
  `entries()` or `side()` except one assertion (the allowed edit below), so
  `crpg-godot` (`ai_sides`, `crates/crpg-godot/src/core/authority/v4.rs:152–169`),
  `crpg-server` (`crates/crpg-server/src/main.rs:743–746`) and every host,
  server and testkit test compile and pass unedited.

### Tests
Files `tests/hostility_ai.rs` (implementer) and
`tests/hostility_ai_contract.rs` (two-keys writer, public API only).
Entities `e0..e3` from `World::new(0).spawn`; sides `u(201)`, `u(202)`,
`u(203)` as `Side::Faction`.
- **I1 `the_predicate_overrides_side_inequality`** (AT14 clause 2). Input:
  `from_sides` with `e0` on `u(201)`, `e1` on `u(202)`, `e2` on `u(203)` and
  `with_hostility(from_dispositions([(u(201), u(202), 0), (u(202), u(201), 0)]))`.
  Expect: `hostile(e0, e1)` and `hostile(e1, e0)` `false`; `hostile(e0, e2)`
  and `hostile(e1, e2)` `true`; `hostile(e0, e0)` `false`; `hostile(e0, e3)`
  and `hostile(e3, e0)` `false` (unlisted).
- **I2 `one_way_relations_still_oppose_in_the_ai`** (AT14 clause 3). Input:
  `from_dispositions([(u(201), u(202), 5)])` on the I1 sides. Expect
  `hostile(e0, e1)` `true` both ways; `[(u(201), u(202), 5), (u(202), u(201), -1)]`
  → `true`; control the both-ways `0` pair → `false` (I1).
- **I3 `no_relations_is_todays_table`** (AT14 clause 1, AI half). Input:
  `Sides::new(vec![(e0, SideId(1)), (e1, SideId(2)), (e2, SideId(1))])`.
  Expect: every assertion of `u3_hostile_cases`
  (`crates/crpg-ai/tests/mvp_unit.rs:112–137`) holds unchanged: `hostile(e0,
  e1)` and `hostile(e1, e0)` `true`, `hostile(e0, e2)` `false`, self and
  unlisted `false`. Plus: `new` equals `from_sides` with the mapped labels
  (`Sides::new(vec![(e0, SideId(1))]) == Sides::from_sides(vec![(e0,
  Side::from(SideId(1)))])`), and both hold `Hostility::default()`.
- **I4 `same_named_sides_stay_two`** (AT14 clause 4, AI half). Input:
  `e0`, `e1` on distinct `Side::Faction(u(201))`, `Side::Faction(u(202))`
  (the crate holds no display text; `Side` and `Hostility` have none) with no
  peace pair. Expect `hostile(e0, e1)` `true`; with the both-ways peace pair
  `false`; a third side `u(203)` is hostile to both under either predicate.
  The point pinned: the key space is identity, so no two labels can be
  merged by any name (H4 pins the sim half).
- **I5 `existing_ai_tests_hold`** (clause 1 and the pin rule). `u3_hostile_cases`
  (`mvp_unit.rs:112–137`), `u2_sides_duplicate` (`:88–108`), the `decide`
  calls at `:241`, `:252` and `crates/crpg-testkit/tests/ai_mvp.rs`'s `g3`
  (`:110`), `g17` (`:716`), `g23` (`:952`) pass unedited with the default
  predicate. Exactly one assertion outside the crate changes representation:
  `crates/crpg-godot/src/core/authority/v4/tests/ai.rs:348–356` compares
  `sides.entries()` with `[(e0, SideId(2)), …]`; the allowed edit wraps each
  expected label as `SideId(n).into()`, keeping the assertion's meaning. The
  duplicate-fault text assertion (`:361–367`) is unedited.

### Owns
- crates/crpg-ai/src/sides.rs
- crates/crpg-ai/src/lib.rs
- crates/crpg-ai/tests/hostility_ai.rs
- crates/crpg-ai/tests/hostility_ai_contract.rs
- crates/crpg-ai/tests/mvp_unit.rs (only the representation edits at
  `:68–70`, `:79`, `:81–84`)
- crates/crpg-ai/AGENTS.md
- docs/architecture/crpg-ai.md
- crates/crpg-godot/src/core/authority/v4/tests/ai.rs (only `:348–356`)

## Errors
| Value | Text | Notes |
|---|---|---|
| `CombatDefinition` decode, bad hostility list | `hostility pairs must be distinct factions in ascending order` | one text for self, reversed, duplicate and unsorted; runs after the existing `engage` check (`definition.rs:703–706`) so a doubly-bad save reports the engage text |
| `SidesError::Duplicate` | `Duplicate at sides/{entity:?}` (`crates/crpg-ai/src/sides.rs:38`) | unchanged |
| everything else | unchanged | no `CombatError`, `HistoryError`, `MoveError`, `LegalActionsError` or `RegistryError` change; `crates/crpg-sim/src/combat/error.rs` is not edited |

## What must not change
- Every golden under `crates/crpg-sim/tests/goldens` and
  `crates/crpg-testkit/goldens`, byte for byte, after each part (AT14
  clause 1); the guard in the Definition of done is mandatory.
- Every existing test's assertions, byte for byte, except exactly these
  allowed edits: the one-line `hostility: None` (or fixture field) edits of
  B-7/B-8 (28 files, each a struct literal); the 8th row of the unit table at
  `crates/crpg-sim/src/combat/tests.rs:284` (B-9); `crates/crpg-ai/tests/mvp_unit.rs:68–70, 79, 81–84`
  and `crates/crpg-godot/src/core/authority/v4/tests/ai.rs:348–356`, whose
  expected values change representation only (I5). Any other failing or
  edited existing test is a stop-and-report.
- `Side`, `side_for`, `side_of`, `fight_is_live`, `live_sides`,
  `engagement_due`'s code, `Combatant.faction`
  (`crates/crpg-sim/src/combat/mod.rs:90–93`, `:161–164`),
  `CreatureState.faction` (`crates/crpg-sim/src/creature.rs:62–65`,
  `:119–122`, `:235`), and every start/release/join/leave fact the sides
  tests pin (`crates/crpg-sim/tests/sides.rs` sa1–sa11).
- `opposed`'s and `Sides::hostile`'s signatures; `Sides::new`'s signature and
  refusal order; `SidesError`; `decide`'s M-1..M-9 order and purity;
  `approachable` (`crates/crpg-server/src/host/resolve.rs:169–177`).
- `HistoryEvent`, `HISTORY_VERSION` (4), `commit`, the journal's bytes and
  every history golden (`crates/crpg-sim/AGENTS.md:511–527`).
- `World`'s fields and coherence checks; `CombatError`; `crpg-data`,
  `crpg-rules`, `crpg-core`, `crpg-contracts`, `rust-toolchain.toml`; no new
  dependency in any crate; no `HashMap`/`HashSet`; no floats.
- The only serialized-shape change is the new definition field, written only
  when non-default (Reading 7).

## Dependency edges
None. `crpg-sim` keeps `crpg-core`, `crpg-data`, `crpg-rules`; `crpg-ai`
keeps `crpg-core`, `crpg-rules`, `crpg-sim`, `crpg-nav`
(`tools/lint/deps.py:56`). `crpg-sim` must not name `crpg_game::Relations`
(T193 Reading 12); `crpg-ai` gains no dev edge (so its tests cannot build an
`EncounterSpec`, which is why the decide-level proof crosses layers — see
Manager edits).

## Definition of done
**Sim gate** (after T183a):
```
cargo fmt --all
cargo clippy -p crpg-sim --all-targets --locked -- -D warnings
cargo test -p crpg-sim --locked
git diff --exit-code <base> -- crates/crpg-sim/tests/goldens crates/crpg-testkit/goldens
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```
**AI gate** (after T183b), the sim gate's lints plus:
```
cargo clippy -p crpg-ai --all-targets --locked -- -D warnings
cargo test -p crpg-ai --locked
cargo check --workspace --all-targets --locked
cargo test -p crpg-testkit --locked
cargo test -p crpg-server --locked
cargo test -p crpg-godot --locked      # at minimum: the `hostile` assertions
git diff --exit-code <base> -- crates/crpg-sim/tests/goldens crates/crpg-testkit/goldens
```
After T183b also `git diff --name-only <base>`: only the Owns files and the
allowed-edit files listed above. `<base>` is the batch's base commit.

Documentation (signed, in the part named):
- `docs/architecture/crpg-sim.md` (T183a): the predicate beside "Sides"
  (T157a's section), the carriage path and the skip-when-default byte rule.
- `crates/crpg-sim/AGENTS.md` (T183a): `Hostility`, `HOSTILE_BELOW` in the
  public list; traps: a new definition field must join
  `definition_is_legacy` and both decode arms or a legacy save drops it; the
  pairs are canonical on the wire and rejected otherwise; `opposed` is the
  only hostility reader in the sim.
- `docs/architecture/crpg-ai.md` and `crates/crpg-ai/AGENTS.md` (T183b):
  `Sides` carries `Side`s and one `Hostility`; `SideId` is a legacy label;
  the "hostility is the caller's table" rule is restated as "the caller's
  sides and predicate".

## Out of scope
- Every host row: building `Sides` from faction identity instead of display
  strings (`crates/crpg-godot/src/core/authority.rs:442–447`,
  `core/mod.rs:822–847`, `core/authority/v4.rs:152–169`) or an operator AI
  file (`crates/crpg-server/src/main.rs:341–356`, `:743–746`) — A3.6 forbids
  both sources, and A3.9's changed-relation control (AT16) proves the host
  reads relations from the definition. That is F0l/A3.9's work.
- The `crpg-game` fill step (T193 Reading 12): `Relations`
  (`crates/crpg-game/src/relations.rs:21–61`) → `Hostility::from_dispositions`
  at `crates/crpg-game/src/placed.rs:187`.
- Campaign-scope standing as a hostility source (A3.6's "once a contract
  makes standing change").
- Changing `fight_is_live`/`live_sides` to hostile groups (Reading 11,
  Open question 5); any change to `engagement_due`'s rules or `EngageRule`.
- The `crpg.faction /relations` `not_executed` row
  (`crates/crpg-data/src/runnable.rs:302–308`, `owner: "F0r"`): `crpg-data`
  is not F0r's; the fill step's row restates its status text.
- Any ADR, `tasks/` or `crpg-contracts` edit (this file is a review draft).

## Manager edits this contract implies (not made here)
- `tasks/BACKLOG.md` rows: `T183a` and `T183b`, one implementer run each,
  order T183a → T183b.
- A later `crpg-game` row: pass `Some(&hostility)` at
  `crates/crpg-game/src/placed.rs:187`, forward `Relations` into
  `Hostility::from_dispositions`, and pin the two threshold copies with one
  line `assert_eq!(crpg_game::HOSTILE_BELOW, crpg_sim::HOSTILE_BELOW);`
  (T182's "two copies of D17's limit" pattern,
  `tasks/T182.md:1130–1132`).
- Host rows (F0l, A3.9/AT16): build `Sides` with `from_sides` +
  `with_hostility` from the definition's factions; retire `ai_sides`'s
  display-string numbering and the operator file's side ids (A3.6); the
  decide-level cross-layer proof of AT14's "in the AI" clauses lives in
  `crpg-testkit` (`tests/ai_mvp.rs`) where an `EncounterSpec` can be built
  (crpg-ai cannot: `tools/lint/deps.py:56` gives it no `crpg-data` edge).
- `crates/crpg-godot/src/core/authority/v4/tests/ai.rs:348–356` and
  `crates/crpg-ai/tests/mvp_unit.rs:68–84` stay as the allowed representation
  edits of T183b; a later host row replaces `SideId`'s shim with real sides
  and retires `From<SideId> for Side`.

## Open questions for the architect
1. **The AI's key space (my pick: `Side`, with a `SideId` shim).** A3.6's
   "read one pairwise predicate … the AI no longer needs a partition" can
   mean (a) `Sides` is re-keyed onto `crpg_sim::Side` so both readers share
   one key space and one value (pick; cost: `entries()`/`side()` return types
   change and two assertions change representation), or (b) `Sides` keeps
   `SideId(u32)` labels and carries a second, label-keyed table (zero
   fallout, but "the same predicate" becomes two tables a host must keep in
   step, and same-named factions can only be kept apart by the host's
   numbering — today's numbering is display text
   (`crates/crpg-godot/src/core/authority/v4.rs:152–169`), which A3.6
   forbids). I pick (a); the shim keeps every caller green.
2. **What the carrier stores (my pick: resolved peace pairs).** (a) The
   resolved pairwise truth (pick: compact, `is_default` is emptiness, the
   wire is the predicate itself) or (b) raw `(from, to, disposition)`
   triples, keeping authored facts in the save and resolving at read (two
   directions looked up per query; the rule then runs on every read).
3. **Where the A3.6 mapping rule lives (my pick: `Hostility::from_dispositions`
   in `crpg-sim`).** (a) Pick: the rule is implemented once in the carrier,
   so the AT14 tests exercise production code in both crates; the cost is a
   second expression of the rule beside `crpg_game::Relations`
   (`crates/crpg-game/src/relations.rs:42–61`), mitigated by the pin of
   `HOSTILE_BELOW`. (b) Only `crpg-game` resolves and the sim stores pairs
   (one rule, but T183a/T183b tests then drive a test-local copy of the
   mapping and the fill step is untestable inside F0r's crates).
4. **`HOSTILE_BELOW`'s owner (my pick: `crpg-sim`, with a pin).**
   `crpg_game::HOSTILE_BELOW` already exists
   (`crates/crpg-game/src/relations.rs:9–10`, T193c). Either the sim's
   constant is canonical and a later crpg-game row pins equality (pick,
   T182's D17-limit pattern), or crpg-game's stays canonical and the sim
   carries no threshold because it stores resolved pairs (open question 2b).
5. **`fight_is_live` under peace pairs (my pick: unchanged).** The row names
   `opposed` and `Sides::hostile` only, so `live_sides` keeps counting
   distinct sides (`definition.rs:209–217`). Consequence: a fight whose only
   two sides are mutually peaceful stays "live" forever (turn-end and RT-end
   gates pass, the AI holds/ends turns, engagement never fires). Options:
   (a) unchanged (pick; hosts never start such a fight; a later row decides),
   (b) count mutually hostile sides now (touches `sa2`/`sa3`/`sa7`–`sa11`'s
   world and every end-of-fight test; grows F0r past its row), (c) let the
   fight end when no opposed pair stands (a new predicate over pairs, new
   behaviour for `fight_is_live`). AT14 pins none of these.
6. **The `EncounterSpec` field's shape (my pick: `Option<&'a Hostility>`).**
   (a) `Option<&'a Hostility>`, `None` = default: the 64 literal sites gain
   `hostility: None` (pick), (b) `&'a Hostility` plus a `DEFAULT` const and
   `hostility: &Hostility::DEFAULT` at each site (one type but const
   promotion at literal sites is fragile), (c) an owned `Hostility` on the
   spec (a clone per start, and the spec is `Debug`-only today,
   `definition.rs:872`).
7. **The cross-crate mechanical sweep (my pick: inside T183a as an
   allowed-edit table).** T183a must touch 64 `EncounterSpec` literals in 28
   files across 7 crates (B-7), three of them production
   (`crpg-cli/src/combat_apply.rs:276`, `crpg-game/src/placed.rs:187`,
   `crpg-godot/src/core/authority.rs:839`). Options: (a) one implementer run
   with the exact table and a `git diff --name-only` check (pick, T017d's
   "narrow mechanical fix" precedent), (b) T182s/T182n-style one-line
   companion parts per crate (keeps "one task = one crate" clean, adds four
   parts and four gates). The root rule "One task = one crate" argues for
   (b); the brief's "two parts" argues for (a). I follow the brief.
8. **`SideId`'s fate (my pick: legacy input, retired by the host rows).**
   Keep `SideId(pub u32)` with the reserved-bit `From` shim (pick; no
   caller breaks; a synthetic label can never collide with an authored ULID
   because a ULID's 48-bit timestamp keeps the top bit clear for ~4,000
   years), or delete `SideId` outright and edit the ~20 construction sites in
   `crpg-godot`, `crpg-server`, `crpg-testkit` and `crpg-ai` (clean, but that
   is a second cross-crate sweep, and the server's operator AI file has no
   faction ids to give — it must be redesigned first (A3.6)).
9. **`opposed` outside an encounter (my pick: today's rule).** With no
   `CombatState` there is no carried predicate, so `opposed` between records
   stays `side_a != side_b` (pick; no signature change, no third-crate edit).
   Alternative: thread `&Hostility` through `opposed` as a parameter — that
   changes `crpg-server/src/host/resolve.rs:174` and every test that calls
   `opposed`, in crates F0r does not own.
10. **Start-time validation (my pick: none).** A `Hostility` is canonical by
    construction, so no `CombatError` and no new start check (pick; a new
    check would have to slot after every existing check,
    `crates/crpg-sim/AGENTS.md:689`). Alternative: check that every peace
    pair names a faction present among the participants — rejected: records
    and later joiners carry sides too, and the sim holds no campaign
    (`crates/crpg-sim/AGENTS.md:765`).
11. **Type name (my pick: `Hostility`).** `crpg_game::Relations` already
    owns the name `Relations`; a sim type called `Relations` would confuse
    the two. Alternatives: `SidePredicate` (A3.6's word), `HostilityTable`.
12. **The decide-level AT14 proof location.** `crpg-ai` cannot build an
    `EncounterSpec` (no `crpg-data` edge, `tools/lint/deps.py:56`), so the
    "stops opposing in the AI" clause is proven at `Sides::hostile`
    (`mvp.rs:74`'s only input) inside `crpg-ai`, and end to end through
    `decide` in `crpg-testkit` (manager edits). If the architect wants the
    decide-level proof inside F0r, T183b needs a `crpg-data` dev edge and a
    `deps.py` row — a dependency change this draft does not make.

## Agent log
- 2026-12-24 (UTC) · opencode-go/mimo-v2.6-pro + T183-draft-b · Blind draft of the F0r (T183) contract: one `crpg_sim::Hostility` carrier keyed by `Side`, carried by the encounter spec into `CombatDefinition` with skip-when-default bytes (AT14 clause 1), read by `opposed` and by `Sides::hostile`, with the T183a/T183b split, the 64-site mechanical sweep table, and twelve open questions for the architect.
