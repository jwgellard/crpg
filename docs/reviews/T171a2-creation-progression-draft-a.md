# T171a2 creation and progression — contract draft A

Draft for T171a2 (creation and progression, `crpg-data` only; ADR-0039 row F2
`docs/adr/0039-crpg-range-and-scope.md:1824`, D106). Blind draft: no other
`T171a*-draft-*` file was read. Base `c88399bc` per the fact pack.

## Readings

1. **Scope.** Data only. No F3 run time, no `crpg-rules` concept (L5). F3 reads
   these shapes; page actions and operations apply grants later (GD3).
2. **Placement: optional fields on `Ruleset`, not a new document family.**
   `Ruleset` (`crates/crpg-data/src/combat.rs:370-420`) already owns stats,
   pools and abilities; a ruleset is the unit F6 swaps (`doc:1830`). Adding
   `creation` and `progression` as optional-missing fields at `crpg.ruleset/2`
   under D32c (`crates/crpg-data/AGENTS.md:45-53`) costs: no tag change, no
   migration edge, no loader/index/digest arm, no schema count pin (`versions`
   and `schemas` unchanged; `tasks/T189.md:329-354` pins stay 23/25), existing
   rulesets decode `None`/`None` and re-encode byte for byte. Cost: four
   test-list lines per field (`tasks/T143a` note in `crates/crpg-data/AGENTS.md`:
   `round_trip.rs`, `support/migration_gate.rs`, `schema_drift.rs`,
   `rt_fields_contract.rs`) plus `schema_annotations.rs::EXPECTED` rows for
   every int/string/id field. Rejected: a new family (`crpg.creation/1` etc.)
   would cost 23→24 families and 25→26 schemas across ~20 pins and worse: two
   documents per ruleset with no identity/reference need (pre-mades are
   creatures, `document.rs:139-170`, and are referenced *from* creation).
3. **Pre-mades are authored creatures (1.4)** referenced by ULID from the
   creation block; no pre-made type is invented.
4. **Grant vocabulary is closed and shared**: creation package options,
   progression levels and (later) a page action produce the same `GrantWire`.
   `Effect.grants` (`combat.rs:364`) stays as it is: it grants tags on an
   attached effect, not a progression grant.
5. **Race, class, background are not engine words (1.3, 1.6).** A package
   step has an author-chosen `axis` label and options; empty options validate
   (classless start). Progression tracks are likewise named data strings.
6. **Choice naming.** A choice has an `id` (slug, unique in its ruleset).
   A player's answer names `(choice id, option id)`; an operation carries the
   answers as typed arguments and the server re-checks them (L4). Choice ids
   are stable author facts reused by `create.commit` and `level.up`.
7. **`choose` is defined, `roll` is reserved.** GD1 (`doc:435-440`) names both
   as reserved names. This draft defines `choose` (the 1.5 lifepath and 2.5
   perk shape uses it) and keeps `roll` a known-but-refused kind (server-drawn
   value is F3/F1 dice work; 1.1 stays open).
8. **Conditions are T171a1's.** Prerequisites reuse an assumed `ConditionWire`
   whose kernel model is `ConditionExpr` (`crates/crpg-rules/src/modifier.rs:97-106`:
   `HasTag/Not/All/Any` only). Because that shape is tag-only, a prerequisite
   that reads a stat, an ability or a prior choice is a separate closed
   `PrerequisiteWire` variant; see "Assumed of the other part".
9. **Engine operation signatures live in code, not in `crpg.actions/1`.**
   `create` and `level` are engine namespaces (`crates/crpg-data/src/ir.rs:312-314`),
   a game registration in an engine namespace is an A1.2 fault (`doc:598`), and
   `crpg.actions/1` refuses an engine namespace at read time
   (`crates/crpg-data/src/actions.rs:105-109`). So `create.commit` and
   `level.up` are rows of `builtin_table` (`crates/crpg-sim/src/operation/builtins.rs:193-240`),
   as `rest.take` is today (`:223-238`). F3 owns the handlers; F2 only fixes
   their ids and argument shapes here.
10. **XP lives in ordinary ruleset stats.** `progression.xp_stat` names a
    declared `Int` stat; an action (`var.set`/custom) changes it, F3 reads it
    through the rules view (A1.8, `doc:722-730`). Nothing is built in for kill
    XP (2.2) or a second stat (2.8: a track may override `xp_stat`).
11. **Every step kind and grant kind is an additive closed vocabulary at the
    current tag (D32c, GD1).** Unknown kinds fail at read time naming the kind,
    using a hand-written `Deserialize` with exact key sets (the crate's
    tagged-enum trap, `crates/crpg-data/AGENTS.md:62-67`).

## Interface

All in `crates/crpg-data/src/combat.rs` (beside `Ruleset`) or a new private
module re-exported at the root as T189 did (`actions.rs`, `lib.rs:9,29`). All
structs `#[serde(deny_unknown_fields)]`; tagged enums use `tag = "kind",
rename_all = "snake_case"` with hand-written `Deserialize` (exact keys).

```rust
// Ruleset: two last fields, optional-missing (D32c).
pub struct Ruleset {
    // ... existing fields combat.rs:370-420 ...
    /// Creation rules; absent means no creation data (today's behaviour).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creation: Option<CreationWire>,
    /// Progression rules; absent means no progression (GD3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progression: Option<ProgressionWire>,
}

pub struct CreationWire {
    /// Ordered steps; may be empty.
    pub steps: Vec<CreationStepWire>,
    /// Optional identity fields asked for at creation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<IdentityWire>,
}
pub struct IdentityWire {
    /// Whether a name is asked (text, 1..=64 UTF-8 bytes).
    pub name: bool,
    /// Whether a model asset key is asked (`x-asset`, like `Creature.model`).
    pub model: bool,
}
pub enum CreationStepWire {
    Choose { id: StepId, choice: ChoiceDefWire },
    Allocate { id: StepId, allocate: AllocateWire },
    Package { id: StepId, package: PackageStepWire },
    Premade { id: StepId, premade: PremadeStepWire },
    // "roll" is reserved: decodes to Malformed naming it as reserved.
}
pub struct PackageStepWire {
    /// Author label (e.g. "ancestry", "class"), never engine-interpreted.
    pub axis: String,
    /// Options; empty is valid (classless start, 1.6).
    pub options: Vec<PackageOptionWire>,
    /// How many options are picked; 0 means none (classless).
    pub count: u32,
}
pub struct PackageOptionWire {
    pub id: ChoiceOptionId,
    /// Locale key for the display name (`x-locale-key`).
    pub label: String,
    /// Tags added to the chosen option (for prerequisites).
    pub tags: Vec<String>,
    /// Prerequisites; empty means always offered.
    pub prerequisites: Vec<PrerequisiteWire>,
    /// Grants applied when picked, in authored order.
    pub grants: Vec<GrantWire>,
}
pub struct PremadeStepWire {
    /// Authored creature ids offered (1.4); may be empty with allow_custom.
    pub creatures: Vec<Ulid>,        // x-ref-kinds = ALLOWED_CREATURE
    /// Whether a custom (stepped) character is also offered.
    pub allow_custom: bool,
}
pub struct AllocateWire {
    /// Per-stat rules; unique per stat, all declared ruleset stats.
    pub stats: Vec<AllocateStatWire>,
    /// Remaining-points expression over allocated stats; absent means no cap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<ExprWire>,
}
pub struct AllocateStatWire {
    pub stat: String,
    pub min: u32,
    pub max: u32,
    /// Cost of the 1st, 2nd, ... point; the last entry repeats.
    pub costs: Vec<u32>,
}
pub struct ChoiceDefWire {
    /// Choice name (slug, 1..=64 bytes), unique in the ruleset.
    pub id: ChoiceId,
    /// Pick exactly this many options.
    pub count: u32,
    /// Where options come from.
    pub from: ChoiceSourceWire,
    /// Whether an option may be picked again at a later level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeatable: Option<bool>,
    /// Prerequisites to open the choice at all.
    pub prerequisites: Vec<PrerequisiteWire>,
    /// Per-choice timeout/UI hint? none: no runtime here.
}
pub enum ChoiceSourceWire {
    /// Authored options, each with its own grants/prerequisites.
    List { options: Vec<ChoiceOptionWire> },
    /// Every object of one kind carrying `tag`; picking it grants that object.
    Tagged { kind: OptionKindWire, tag: String },
}
pub struct ChoiceOptionWire {
    pub id: ChoiceOptionId,
    pub label: String,
    pub tags: Vec<String>,
    pub prerequisites: Vec<PrerequisiteWire>,
    pub grants: Vec<GrantWire>,
}
pub enum OptionKindWire { Ability, Item, Effect }
pub enum PrerequisiteWire {
    /// T171a1 tag condition (assumed `ConditionWire`).
    Condition(ConditionWire),
    /// Stat comparison under the rules view.
    Stat { stat: String, op: CompareOpWire, value: i32 },
    /// The creature holds (or has an attached permanent effect granting) `ability`.
    HasAbility { ability: Ulid },
    /// A prior choice took `option` (any option when absent).
    HasChoice { choice: ChoiceId, option: Option<ChoiceOptionId> },
    /// Character level (or track `track` level) at least `min`.
    Level { track: Option<TrackId>, min: u32 },
}
pub enum CompareOpWire { AtLeast, AtMost, Equal, NotEqual }
// Grants (closed vocabulary, shared by packages, levels, page actions later):
pub enum GrantWire {
    /// Change a stat of the created/bumped creature.
    Stat { stat: String, op: GrantStatOpWire, value: StatValueWire },
    /// Add tags (never removes).
    Tag { tag: String },
    /// Grant an ability identity.
    Ability { ability: Ulid },      // x-ref ALLOWED_ABILITY
    /// Attach an effect; lifetime is T171a1's permanent shape (assumed).
    Effect { effect: Ulid, lifetime: EffectLifetimeWire }, // ref ALLOWED_EFFECT
    /// Place item instances in the creature's inventory (starting equipment).
    Item { item: Ulid, count: u32 }, // ref ALLOWED_ITEM; count >= 1
    /// Set a pool's maximum size for the creature (`ActionPoolTemplate` id).
    Pool { pool: Ulid, max: u32 },
    /// Present a choice (see ChoiceDefWire).
    Choice(ChoiceDefWire),
    /// Enter another progression track (multiclass, 2.6) at its first level.
    Progression { track: TrackId },
}
pub enum GrantStatOpWire { Add, Set }
pub struct ProgressionWire {
    /// Stat holding XP; declared `Int` stat of this ruleset (default source).
    pub xp_stat: String,
    /// Tracks (option sets); empty means no progression (GD3).
    pub tracks: Vec<ProgressionTrackWire>,
    /// How character level combines track levels; absent means Sum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_level: Option<CharacterLevelWire>,
}
pub enum CharacterLevelWire { Sum, Max }
pub struct ProgressionTrackWire {
    /// Track name (slug, 1..=64 bytes), unique in the ruleset.
    pub id: TrackId,
    pub label: String,
    /// XP stat overriding `ProgressionWire.xp_stat` (2.8); absent = default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp_stat: Option<String>,
    /// Levels in ascending threshold order; the nth entry is level n+1.
    pub levels: Vec<LevelEntryWire>,
}
pub struct LevelEntryWire {
    /// XP needed for this level; strictly increasing, first may be 0.
    pub threshold: i64,
    /// Prerequisites to take this level (e.g. multiclass gate).
    pub prerequisites: Vec<PrerequisiteWire>,
    /// Grants applied at this level, in authored order; may hold Choice grants.
    pub grants: Vec<GrantWire>,
    /// Whether one choice-grant at most may be taken per level (perk rule).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_of: Option<bool>,
}
```
`StepId`, `ChoiceId`, `ChoiceOptionId`, `TrackId` are validated string
newtypes (slug `[a-z0-9]+(-[a-z0-9]+)*`, 1..=64 UTF-8 bytes, like a slot name).
`EffectLifetimeWire` and `ConditionWire` are T171a1's (see Last sections).

### Operation signatures (built-in table, F3 handlers)
```rust
// builtins.rs builtin_table(), ascending by id:
// "create.commit": target None; parameters:
//   ruleset  ObjectRef required  (the Ruleset id)
//   answers  List      required  (DataValue::List of Map{step, choice, option, value})
// "level.up": target Optional (the creature entity); parameters:
//   track    ObjectRef required  (the ProgressionTrack? see open Q) -> Text required
//   answers  List      required  (same answer maps)
```
Choice answers do not fit `ActionParameter`'s single-category check as structs;
each answer is `DataValue::Map { "step"->Text, "choice"->Text, "option"->Text,
"stats"->Map<Text, Unsigned> }`, carried in one `ValueType::List` parameter
(`types.rs:211-228`). `validate_call` checks the list category only; F3 checks
each map's keys, so the data contract fixes the map keys as above. `create.commit`
answers name each `choose`/`package`/`allocate` step id and its picks;
`level.up` answers name the choice ids granted by the level just reached.

## Behaviour

- B-1 Ruleset with `creation: None` and `progression: None` behaves as today;
  absence is no creation data / no progression (GD3).
- B-2 `CreationWire.steps` is an ordered list; steps are additive, each step id
  unique in the creation block.
- B-3 Step kind vocabulary is closed: `choose`, `allocate`, `package`,
  `premade`. `roll` is a reserved name refused as reserved; any other kind is
  an unknown kind refused with a positioned error naming the kind (GD1).
- B-4 `choose` presents `count` picks from `List` options or from the `Tagged`
  set (every ability/item/effect carrying `tag`). A `List` option must pass its
  own prerequisites; `Tagged` options have none.
- B-5 `package` offers `count` picks from `options`; race/class/background are
  `axis`/`label` strings, never engine words. `options: []` validates (1.6).
- B-6 `premade` offers existing creature ids (1.4); `allow_custom` says whether
  the stepped path is also offered. An empty list requires `allow_custom`.
- B-7 `allocate` places points on `stats` within `[min, max]`; the k-th point
  costs `costs[min(k-1, len-1)]`; `budget`, when present, is evaluated with
  `Stat(name)` = points placed in that stat, and its value must be `>= 0` (1.2).
  Every stat named in `budget` must appear in `stats`.
- B-8 Grants are the closed vocabulary above: stat change, tag, ability,
  permanent effect, item, pool size, choice, progression. Applied in authored
  order; `Item.count >= 1`; tags only add; stat `Set` then `Add` follows
  author order at F3.
- B-9 `repeatable: Some(true)` lets a List/Tagged option be picked again at a
  later level; absent or `Some(false)` forbids it; a repeat is tracked per
  creature (F3 state).
- B-10 Prerequisites are checked before a choice/option/level is offered; all
  listed prerequisites must hold (AND). `HasChoice` reads only earlier-taken
  choices of the same ruleset; `Level { track: None }` reads character level.
- B-11 `ProgressionWire.tracks` is several tracks at once (2.6); a track's
  level is the count of its `levels` whose `threshold <=` its XP stat value.
  Character level is `Sum` of track levels (default) or `Max`.
- B-12 A level entry's grants apply when its threshold is first reached, once
  per creature; `one_of: Some(true)` requires exactly one `Choice` grant at
  that level (the perk ruleset, 2.5). `LevelEntry.threshold` is strictly
  increasing; the first entry is level 1.
- B-13 A `GrantWire::Progression { track }` enters that track at level 1
  (multiclass); it does not change other tracks.
- B-14 `xp_stat` (and a track override) is an ordinary `Int` stat; no XP
  source, kill XP or award action is defined here (2.2, 2.8 leave those to
  later tasks). F3 must store on a creature record: XP stat values (already in
  stats), per-track level, taken choices `(choice id, option id, count)`,
  answered step ids and granted effect/ability/item results (state only; see
  open Q).
- B-15 `create.commit` and `level.up` are engine built-ins in the code table,
  not in `crpg.actions/1`; a refusal changes nothing (L4).
- B-16 The reserved UI shells read this data: `character_creation` and
  `choice_steps` read `Ruleset.creation` and its step/choice ids;
  `level_up` and `choice_steps` read `Ruleset.progression` track/level/choice
  ids. No UI change here (`ui.rs:37-46,48-57,340-341,439-444`).
- B-17 Choice ids are unique across all steps, options, grants and tracks of
  one ruleset, so a player answer or command refers to one choice by name.

## Validation

Read-time (`validate_local` -> `DataError::Malformed`, first failure wins;
message names pointer and kind; the loader adds path, `error.rs:26-31`):

- V-1 unknown step kind: "unknown creation step kind \"x\" at /creation/steps/i"
  (GD1); reserved `roll`: "creation step kind \"roll\" is reserved".
- V-2 unique nonempty step ids; slug grammar; unique choice ids (B-17); unique
  option ids per choice/package; unique track ids per ruleset.
- V-3 `count` nonzero for `choose`/`allocate`; `package.count <= options.len()`
  when `options` nonempty; `premade` empty needs `allow_custom`.
- V-4 `allocate`: nonempty `stats`, unique stat names, `costs` nonempty,
  `min <= max`, `budget` expression bounds (reuse `validate_ruleset_kernel`'s
  ExprWire depth/node limits, `combat.rs:128-175`).
- V-5 `ChoiceSourceWire::Tagged`: nonempty `tag` (<=128 bytes); `List` options
  nonempty and `count <= options.len()`.
- V-6 Grant rules: `Item.count >= 1`; `Pool.max` u32; stat/tag names 1..=128
  bytes, nonempty; `Effect`/`Ability`/`Item`/`Pool` are ULIDs as elsewhere.
- V-7 List caps (why: bounded kernel, mirror `MAX_EFFECT_MODIFIERS` 4096):
  `MAX_CREATION_STEPS` 256, `MAX_GRANTS` 256 per list, `MAX_CHOICE_OPTIONS`
  1024, `MAX_PROGRESSION_TRACKS` 32, `MAX_LEVELS` 128 per track,
  `MAX_PREREQUISITES` 64, `MAX_ALLOCATE_STATS` 64, `MAX_NAME_BYTES` 64,
  `MAX_TAG_BYTES` 128. Each gets largest-valid and first-over tests.
- V-8 `LevelEntry.threshold` strictly increasing (i64, may be negative? no:
  first >= 0).
- V-9 `ProgressionWire.tracks` may be empty (no progression), but a nonempty
  `progression` requires nonempty `xp_stat`.

Cross-document (`validate`, new `DiagnosticCode` variants following
`DuplicateRelation` / `UnsupportedVariableScope` at `validation.rs:150-157`):

- V-10 `xp_stat` and track `xp_stat` overrides: `unknown_stat` (existing) at
  the ruleset `/progression/...` naming the stat, unless declared and `Int`.
  Non-`Int` uses the existing `unknown_stat`/`invalid_cost` style; pick
  `unknown_stat` with message "xp_stat must name a declared int stat".
- V-11 Grant `Ability`/`Effect`/`Item`/`Pool` and `Premade.creatures`: generic
  typed references via the one inventory list (`inventory.rs`, `AGENTS.md:96-98`);
  dangling/wrong kind use existing `dangling_reference`/`wrong_reference_kind`.
  Grant `Pool` resolves against its owning ruleset's templates (like
  `PoolTemplate` policy, `AGENTS.md` T017a).
- V-12 `Grant.Stat { stat }`, `AllocateStat.stat`, `Prerequisite.Stat.stat`
  must name declared non-health stats of the owning ruleset: `unknown_stat`.
- V-13 `Grant.Progression { track }`, `Prerequisite.Level { track }`,
  `Prerequisite.HasChoice { choice }` resolve within the owning ruleset:
  new `unknown_track` / `unknown_choice` (Error) at the pointer naming the
  ruleset; `HasChoice` may only name a choice defined in a prefix step or an
  earlier level (new `forward_choice_reference`, Error).
- V-14 `Tagged` choice tag matching zero objects is `Warning`? No: allowed at
  validation (empty set offered later); F3 refuses the pick.
- V-15 `Effect` grant lifetime must be permanent (T171a1 `EffectLifetimeWire`);
  a rounds-only lifetime is `Malformed` at read time (naming the pointer).

Limits summary (all in `crates/crpg-data/src/combat.rs` consts, documented):
see V-7; operation parameters keep `MAX_ACTION_PARAMETERS` 32 and call bytes
65,536 (`action_signatures.rs:35-49`).

## Example documents

### (i) `srd-lite` extended (levels, classes, spell slots per rest) — excerpt
```json
{
  "creation": {
    "identity": { "name": true, "model": true },
    "steps": [
      { "kind": "package", "id": "ancestry", "axis": "ancestry", "count": 1,
        "options": [
          { "id": "human", "label": "ui.ancestry.human", "tags": ["human"],
            "prerequisites": [],
            "grants": [ { "kind": "stat", "stat": "str", "op": "add", "value": { "type": "int", "value": 1 } } ] }
        ] },
      { "kind": "package", "id": "class", "axis": "class", "count": 1,
        "options": [
          { "id": "fighter", "label": "ui.class.fighter", "tags": ["class.fighter"],
            "prerequisites": [],
            "grants": [ { "kind": "progression", "track": "fighter" },
                        { "kind": "item", "item": "019000000000000000000000A1", "count": 1 } ] },
          { "id": "wizard", "label": "ui.class.wizard", "tags": ["class.wizard"],
            "prerequisites": [],
            "grants": [ { "kind": "progression", "track": "wizard" },
                        { "kind": "ability", "ability": "019000000000000000000000B1" } ] }
        ] },
      { "kind": "choose", "id": "background", "choice": {
        "id": "bg_pick", "count": 1,
        "from": { "kind": "list", "options": [
          { "id": "soldier", "label": "ui.bg.soldier", "tags": ["bg.soldier"],
            "prerequisites": [],
            "grants": [ { "kind": "stat", "stat": "str", "op": "add", "value": { "type": "int", "value": 2 } } ] } ] },
        "repeatable": false, "prerequisites": [] } }
    ]
  },
  "progression": {
    "xp_stat": "xp",
    "tracks": [
      { "id": "fighter", "label": "ui.track.fighter",
        "levels": [
          { "threshold": 0, "prerequisites": [],
            "grants": [ { "kind": "stat", "stat": "hp", "op": "add", "value": { "type": "int", "value": 5 } } ] },
          { "threshold": 300, "prerequisites": [],
            "one_of": true,
            "grants": [ { "kind": "choice", "choice": {
                "id": "fighter_level2", "count": 1,
                "from": { "kind": "list", "options": [
                  { "id": "second_wind", "label": "ui.feat.second_wind", "tags": ["perk"], "prerequisites": [],
                    "grants": [ { "kind": "ability", "ability": "019000000000000000000000C1" } ] } ] },
                "repeatable": false, "prerequisites": [] } } ] }
        ] },
      { "id": "wizard", "label": "ui.track.wizard",
        "levels": [
          { "threshold": 0, "prerequisites": [],
            "grants": [ { "kind": "pool", "pool": "019000000000000000000000D1", "max": 4 },
                        { "kind": "tag", "tag": "spell_slots_rest" } ] }
        ] }
    ]
  }
}
```
### (ii) classless percentile / action-point / point-buy / perk ruleset
```json
{
  "creation": {
    "identity": { "name": true, "model": false },
    "steps": [
      { "kind": "allocate", "id": "attributes", "allocate": {
        "stats": [
          { "stat": "body", "min": 5, "max": 90, "costs": [1] },
          { "stat": "mind", "min": 5, "max": 90, "costs": [1] },
          { "stat": "agility", "min": 5, "max": 90, "costs": [1] }
        ],
        "budget": { "type": "subtract", "value": { "left": { "type": "literal", "value": { "type": "int", "value": 180 } },
          "right": { "type": "add", "value": { "left": { "type": "stat", "value": "body" },
            "right": { "type": "add", "value": { "left": { "type": "stat", "value": "mind" },
              "right": { "type": "stat", "value": "agility" } } } } } } } },
      { "kind": "premade", "id": "origin", "premade": {
        "creatures": [ "019000000000000000000000E1" ], "allow_custom": true } },
      { "kind": "package", "id": "class", "axis": "class", "count": 0, "options": [] }
    ]
  },
  "progression": {
    "xp_stat": "xp",
    "character_level": "max",
    "tracks": [
      { "id": "perks", "label": "ui.track.perks", "xp_stat": "discovery_xp",
        "levels": [
          { "threshold": 100, "prerequisites": [], "one_of": true,
            "grants": [ { "kind": "choice", "choice": {
              "id": "perk_tier1", "count": 1,
              "from": { "kind": "tagged", "kind": "ability", "tag": "perk.tier1" },
              "repeatable": false, "prerequisites": [] } } ] }
        ] }
    ]
  }
}
```
Range-table rows:
- 1.1 Rolled stats: NOT said by this shape; `roll` reserved, left to F3/F1 (dice). [open Q]
- 1.2 Point-buy budget: SAID by `AllocateWire` + budget expression.
- 1.3 Race/class/background packages: SAID by `Package` steps/grants.
- 1.4 Origin/pre-mades: SAID by `Premade` over authored creatures.
- 1.5 Lifepath questionnaire: SAID by `Choose` steps with grants.
- 1.6 Classless start: SAID; empty package options validate.
- 1.7 Aptitude second axis: SAID by derived `Int` stat (`derived`, combat.rs:88-89) + package grants to it; evaluated outside fights by F3 (A.1).
- 1.8 Party member for a fee: SAID by `create.commit` mid-game + a later page action on item/variable (GD3); fee itself is F3/F4.
- 1.9 Face/body from parts: LEFT to X4/UI (not data here; `Identity.model` only).
- 2.1 XP and levels: SAID by `ProgressionWire` tables; award action left to later task.
- 2.2 Quest-only XP: SAID (no built-in kill XP; XP changes only by stat grants/actions).
- 2.3 Skill-by-use: LEFT to F3/F14 hooks (`HookMutation::SetBaseStat` exists; actions grant).
- 2.4 No XP/no levels: SAID by absence of `progression`.
- 2.5 Perks/passive trees: SAID by `one_of` choice grants + prerequisites (tree order via `HasChoice`).
- 2.6 Multiclassing: SAID by several `tracks` + `Grant::Progression`.
- 2.7 Trainers/faction gates: SAID via page action granting; gate is a check (F8/F3).
- 2.8 Separate discovery XP: SAID by track `xp_stat` override.

## Tests

Named functions (in `crates/crpg-data/tests/creation_progression.rs` for the new
suite, with inline JSON built by helper; each Behavior B-n has >=1 test):

- `creation_absent_reads_none` (B-1): ruleset without fields -> `creation: None, progression: None`; canonical bytes equal input.
- `existing_rulesets_reencode_byte_for_byte` (B-1, compat): `minimal-d6` and `srd-lite` load/write byte-identical.
- `step_kind_choose_decodes` (B-3): `{"kind":"choose",...}` decodes.
- `step_kind_roll_is_reserved` (B-3): `{"kind":"roll",...}` -> `Malformed` containing `roll` and `reserved`.
- `step_kind_unknown_names_kind_at_pointer` (B-3): `{"kind":"bogus"}` -> `Malformed` naming `bogus` and `/creation/steps/0`.
- `step_ids_unique_and_slug` (V-2/B-2): duplicate step id -> `Malformed`; `"Bad Id"` -> `Malformed`.
- `choice_of_list_count_bounds` (B-4/V-5): count 2 with 1 option -> `Malformed`.
- `tagged_choice_source_kind` (B-4): `kind:"tagged",kind:"ability"` decodes; second `kind` duplicate rejected.
- `package_empty_options_valid` (B-5, 1.6): classless package with `options: []`, `count: 0` validates to zero findings.
- `premade_requires_custom_when_empty` (B-6): empty creatures, allow_custom false -> `Malformed`.
- `premade_dangling_creature_reference` (V-11): creature id missing -> `dangling_reference` at pointer.
- `allocate_rising_costs_and_bounds` (B-7): costs [1,2,3,3...]; min>max -> `Malformed`.
- `allocate_budget_unknown_stat` (B-7): `budget` names stat not in `stats` -> `Malformed`.
- `grant_kinds_all_decode` (B-8): one document with each of the eight grant kinds decodes and round-trips.
- `grant_unknown_kind_refused` (B-8): `{"kind":"xp_mult"} ` -> `Malformed` naming kind.
- `grant_item_count_zero_refused` (V-6): -> `Malformed`.
- `choice_repeatable_round_trips_false` (B-9): authored `false` kept, absent omitted.
- `prerequisite_kinds_decode_and_validate` (B-10): each variant decoded; `unknown_choice` for dangling `HasChoice`.
- `forward_choice_reference_rejected` (V-13): `HasChoice` naming a later choice -> `forward_choice_reference`.
- `xp_stat_must_be_declared_int` (V-10): missing -> `unknown_stat`; `Fixed` stat -> `unknown_stat`.
- `progression_track_xp_override` (B-14/2.8): track `xp_stat: "discovery_xp"` resolves when declared Int.
- `progression_threshold_strictly_increasing` (V-8): non-increasing -> `Malformed`.
- `progression_one_of_requires_choice` (B-12): `one_of:true` with no Choice grant -> `Malformed`? (validate rule; put in V-8).
- `multiclass_grant_track_unknown` (V-13): `Grant::Progression` unknown track -> `unknown_track`.
- `grant_pool_resolves_ruleset_templates` (V-11): unknown pool -> `unknown_pool`.
- `grant_ability_effect_item_refs_typed` (V-11): wrong kind -> `wrong_reference_kind`.
- `effect_grant_rounds_only_refused` (V-15): lifetime rounds -> `Malformed`.
- `operation_ids_are_engine_namespaces` (B-15): `is_operation_id("create.commit")`, `is_operation_id("level.up")`; `level` not in an actions doc namespace.
- `list_caps_largest_valid_and_first_over` (V-7): 256 steps ok, 257 -> `Malformed`; 4096 options ok, 4097 -> `Malformed`.
- `choice_ids_unique_across_blocks` (B-17): duplicate choice id in two grants -> `Malformed`.
- `existing_campaigns_unchanged` (compat): validate/validate_runnable of the four shipped campaigns equal T188-era values.

## Owns

`docs/reviews/T171a2-creation-progression-draft-a.md` only. No code, no
`tasks/`, no ADR (BRIEF out of scope).

## Errors and limits

- Read-time `Malformed` (single document): V-1..V-9, V-15. Each message names
  the pointer and the kind/value.
- `DiagnosticCode` new (cross-document, `validate`): `unknown_track`,
  `unknown_choice`, `forward_choice_reference` (all Error). Reuses:
  `unknown_stat`, `unknown_pool`, `dangling_reference`,
  `wrong_reference_kind`.
- Limits (numbers): `MAX_CREATION_STEPS` 256, `MAX_GRANTS` 256,
  `MAX_CHOICE_OPTIONS` 1024, `MAX_PROGRESSION_TRACKS` 32, `MAX_LEVELS` 128,
  `MAX_PREREQUISITES` 64, `MAX_ALLOCATE_STATS` 64, name 64 bytes, tag 128
  bytes. Why: keep F3 in-memory record and per-level evaluation bounded like
  `MAX_MODIFIERS` 4096 / `MAX_TAGS` 1024 (`crates/crpg-rules/AGENTS.md` Limits);
  no game-value constants.
- `not_executed` rows to add (all owner `F3`, `runnable.rs:74-313` table,
  pattern applies to `crpg.ruleset` serialized shape):
  - `/creation` (Present) — "no run time creates a character from creation data yet" — F3
  - `/progression` (Present) — "no run time reads progression data yet" — F3
  - `/creation/steps/*/allocate` (Present) — "no run time draws or validates a point-buy allocation yet" — F3
  - `/creation/identity/model` (In `["true"]`)? (NotIn `["false"]`) — "no client loads a created character's model yet" — F3 (or `none`; pick F3).
  Condition names: `Condition::Present` and `Condition::NotIn(&["false"])`
  (existing variants, `runnable.rs:110-145`).

## What must not change

- Every existing schema file except `schemas/ruleset.schema.json` (regenerated
  by the generator, S-set human review); every tag and migration edge; all
  goldens, `campaigns/`, `rulesets/`, fixtures and snapshots.
- `read_action_signatures`, `ActionSignature`, `ActionCall`, `EXECUTABLE_SET`,
  `ENGINE_NAMESPACES`; `Effect.grants` meaning; existing diagnostic codes.
- No existing test's pinned value changes. Only additive updates:
  `tests/round_trip.rs` and `tests/support/migration_gate.rs` `Ruleset` literals
  gain `creation: None, progression: None,`; `tests/schema_drift.rs` property
  names and `tests/schema_annotations.rs` `EXPECTED` gain the new properties'
  rows (new rows, no changed value). `versions.len()` stays 23, `schemas.len()`
  stays 25 (`tasks/T189.md:329-354`).
- `not_executed` warnings appear on existing documents only when creation/
  progression is present (none of the shipped rulesets has it).

## Assumed of the other part

From T171a1 (do not design here):
- `ConditionWire` — the authored tag condition, kernel `ConditionExpr`
  (`modifier.rs:97-106`: `HasTag`, `Not`, `All`, `Any`) against the rules view's
  tags; the prerequisite `Condition` variant holds one.
- `EffectLifetimeWire` — at least `Permanent` (and `WhileEquipped` not used
  here); `Grant::Effect` requires `Permanent`.
From F0 contracts not yet written (D106, `tasks/DECISIONS-D106.md:5`):
- F0q: one engine-namespace constant and registry admission (A1.2) that will
  carry `create.commit`/`level.up`.
- F0b/F0s: operation registry/built-in table admission and the `ActionSignature`
  of the two ids; F0i/F4 expose stat-changing actions for awards (2.2/2.8).
- F0j-1: `crpg-game` digest covers the changed ruleset automatically (no new
  family); F0j-2: compile reads the built-ins.
- A3.8 deletion rule: F3 wiring task deletes the four `not_executed` rows.

## Out of scope

Any run time (F3), rolled stats (`roll`, F1 dice), kill/quest XP awards, page
actions (F8), UI rendering changes (F9), equipment/rest shapes (T171a1),
combat extras (T171a3), second ruleset exercise itself (F6).

## Open questions for the architect

1. **`roll` reserved vs defined.** (a) reserved and refused now [pick];
   (b) define a roller step now. Pick (a): 1.1 left open.
2. **Placement: Ruleset fields vs new family.** (a) two optional `Ruleset`
   fields [pick]; (b) a new `crpg.creation/1` family. Pick (a) for zero count
   pins; only the architect/user may decide if creation must be campaign-scoped
   rather than ruleset-scoped. Only the user can decide campaign vs ruleset
   scope.
3. **Choice answer encoding in operations.** (a) one `ValueType::List` of
   `DataValue::Map` with fixed keys [pick]; (b) flat parallel lists. Pick (a);
   F3 pins per-map checks. F0b may prefer a typed alternative (only user/F0
   architect can decide wire shape).
4. **What F3 stores for progression.** (a) `tracks: [(track, level)]` +
   `choices: [(choice, option, count)]` + progression entered; (b) derive
   levels purely from XP + choices log. Pick (a) so a level-up is idempotent
   and a choice cannot be re-spent; F3 record shape is F3's, this ask only
   names the facts (opens record schema at F3).
5. **Character level rule.** (a) `Sum` default with `Max` option [pick];
   (b) author expression. Pick (a); if a ruleset needs a weighted total, add
   an additive variant later.
6. **XP stat type.** (a) `Int` stat only [pick]; (b) also `Fixed`. Pick (a):
   kernel executes `Int` outside fights today (`crpg-sim/AGENTS.md` T137).
7. **Effect grant lifetime shape.** Depends on T171a1's permanent-effect
   field; this draft assumes `EffectLifetimeWire::Permanent` and asks T171a1 to
   confirm the name. Only the user can decide if permanent effects need an
   auto-applied modifier instead.
8. **Work split.** One task or several: recommend two tasks, both `crpg-data`
   in order: **T171a2a** creation (steps, allocate, package, premade, grants,
   choices, prerequisites, operation ids) then **T171a2b** progression (tracks,
   levels, xp_stat, character level, F3-stored facts). Each fits one ~20 min
   worker run; splitting avoids one huge schema diff review and the `Ruleset`
   schema is regenerated once (a and b touch the same schema; if one run, do
   both together). Pick: two tasks, one worker run each, same batch, shared
   schema S-set review.

## Agent log

- 2026-12-27 (UTC) · opencode-go/deepseek-v4.1-flash + T171a2-draft-a · Drafted the data-only creation and progression contract on `Ruleset` optional fields, with closed grant/step vocabularies, choices, prerequisites, operation ids, validation, two example rulesets and tests.
