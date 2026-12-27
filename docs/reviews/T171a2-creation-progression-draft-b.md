# T171a2 creation and progression — contract draft (blind draft b)

> **Status: DRAFT, not a contract.** Blind draft of T171a (ADR-0039 follow-on row F2, `docs/adr/0039-crpg-range-and-scope.md:1824`), the creation and progression part only (T171a2). Data only, `crpg-data` only. A Claude architect merges this with the parallel draft a. Every claim about current code cites file:line at base commit `c88399bcf45152ecb5f7f452a1a107bd76dc7f86`; where something is absent, the search run is named.

## Readings

- Read in BRIEF's order: `docs/reviews/F2-creation-progression-facts.md` (all); ADR-0039 L4–L5 (`:285–299`), GD1/GD3 (`:435–451`), GD12 (`:487–493`), A1.1/A1.2 (`:573–604`), A1.8 (`:722–730`), UA5 (`:430–431`) and U8 (`docs/adr/0029-kernel-range-and-time-model.md:393–395`), rows 1.1–1.9 (`:1358–1370`) and 2.1–2.8 (`:1372–1383`); `tasks/DECISIONS-D86.md:40–65`.
- Code relied on: `crates/crpg-data/src/combat.rs:59–175` (`StatKindWire`, `StatDecl`, `StatValueWire`, `ExprWire`), `:190–228` (`RefreshWire`, pools), `:297–305` (`EffectOpWire`), `:340–365` (`Effect`, `grants`), `:367–420` (`Ruleset`); `document.rs:139–197` (`Creature`, `Item`), `:527–599` (`Document`); `actions.rs:23–183` (whole file); `runnable.rs:74–352` (`NOT_EXECUTED`); `ui.rs:340–341,439–444`; `crates/crpg-rules/src/modifier.rs:97–131` (`ConditionExpr`); `action_signatures.rs:35–49,594–664` (limits, `validate_call`); `types.rs:163–228` (`DataValue`, `ValueType`); `ir.rs:231–258,303–321`; `error.rs:26–31`; `validation.rs:38–157` (`DiagnosticCode`); `inventory.rs:38–59` (`ALLOWED_*`); `crates/crpg-sim/src/operation/builtins.rs:141–239` (`rest.take` and `builtin_table`).
- Form copied: `tasks/T186.md:47–80` (optional fields at the current tag), `tasks/T189.md:290–360` (what a new family costs), `crates/crpg-data/AGENTS.md:45–60` (the D32c rule) and its T167a schema-keyword rule.
- Searches run for absent things: `grep -rni portrait crates/crpg-data/src schemas` — **not found** (no portrait field exists; only `model`, `document.rs:169,196`); `grep -n ALLOWED crates/crpg-data/src/inventory.rs` — **no creature-only kind list** (only `ALLOWED_PREFAB` `:45` and `ALLOWED_CREATURE_PLACEMENT` `:47`); `grep -rn "Ruleset {" crates` — struct literals at `crates/crpg-edit/src/intent/recipes.rs:1851`, `tests/round_trip.rs:248`, `tests/support/migration_gate.rs:400`; the fact pack's family search (`docs/reviews/F2-creation-progression-facts.md:113–118`) — no creation, progression, XP, choice or prerequisite shape exists today.
- Not read: any other `docs/reviews/T171a*-draft-*` file (blind draft).

## Interface

### Where the data lives (picked: optional fields on `crpg.ruleset/2`)

| Choice | Cost |
|---|---|
| **(a) three optional fields on `Ruleset`** (picked) | joins `crpg.ruleset/2` at the current tag with no migration edge (D32c); the schema file regenerates; five test lists, two `NOT_EXECUTED` pins and one `crpg-edit` literal move (named in "What must not change"); **no count pin moves** (23 families / 25 schemas, `src/schema.rs:90`, `src/migrations/mod.rs:76–78`) |
| (b) new family `crpg.creation/1` + `crpg.progression/1` | `tasks/T189.md:304–352`: ~10 `versions.len()` and ~9 `schemas.len()` pins, a migration-registry row and count comment, `schema_drift.rs` `NAMES`, `schema_annotations.rs`, a `migration_gate.rs` representative, a loader `family` arm (`loader.rs:246`), `inventory.rs:1351` and `validation.rs:2189` arms, a `crpg-game` digest arm (`crates/crpg-game/src/digest.rs:39`), `crpg-edit` `schema_file_for` + recipe, `crpg-cli` `is_schema_stem` + `NEW_STEMS`, and ULID identity for progressions/choices/options |

Picked (a): nothing outside a ruleset needs to reference a progression, choice or option by ULID (F3's record stores text ids; page calls carry text arguments; the UI binds screen kinds, not ids), and every named value is ruleset-scoped (stat names, pool ids). The shapes are ruleset-local by nature: creation allocates the ruleset's stats (`StatDecl`, `combat.rs:82–90`) and a progression table runs over an XP stat **named by the ruleset** (BRIEF; D86 slice item 1: "a ruleset's creation steps"). Size is bounded by the limits below.

### Wire types (all beside `Ruleset` in `crates/crpg-data/src/combat.rs`)

```rust
// Ruleset gains three optional-missing fields (D32c), last in declaration order:
pub creation: Option<CreationWire>,           // absent = no creation data (GD1)
pub options: Option<Vec<OptionWire>>,         // absent = no authored options
pub progression: Option<Vec<ProgressionWire>>,// absent = no progression (GD3)

/// Creation data (GD1; rows 1.1–1.8).
pub struct CreationWire {
    pub pre_mades: Vec<PremadeWire>,   // 1.4 offering; `[]` = none offered
    pub steps: Vec<StepWire>,          // GD1 vocabulary, authored order
}
/// One pre-made character offering (1.4): the creature prefab is the pre-made.
pub struct PremadeWire {
    pub id: String,       // `is_id_part`, unique in the offering
    pub name: String,     // `x-locale-key` display name of the offering
    pub creature: Ulid,   // `x-ref-kinds` creature-only (new `ALLOWED_CREATURE`)
}
/// Creation step vocabulary, closed: `roll`, `choose`, `point_buy`, `grant`.
pub enum StepWire {
    Roll(RollStep),          // "roll": server-drawn values (row 1.1)
    Choose(ChoiceWire),      // "choose": a choice, options carry grants (GD1, 1.5)
    PointBuy(PointBuyStep),  // "point_buy": allocation under a budget (1.2)
    Grant(Vec<GrantWire>),   // "grant": unconditional grants (starting kit)
}
/// `roll`: the server draws `dice` and writes the total into `stat` (F3 draws).
pub struct RollStep { pub stat: String, pub dice: String }
/// `point_buy` (1.2): allocate the listed stats under `limit`.
pub struct PointBuyStep {
    pub stats: Vec<PointBuyStatWire>,  // distinct names, per-stat bounds
    pub cost: ExprWire,  // spent points over the allocation (B-8)
    pub limit: i32,      // the budget; read-time `limit >= 0`
    pub spend: Option<SpendWire>,      // absent = `at_most`
}
pub struct PointBuyStatWire { pub name: String, pub min: i32, pub max: i32 }
pub enum SpendWire { AtMost, Exact }   // wire words "at_most" / "exact"

/// The one grant vocabulary (B-4): creation packages, progression levels,
/// `grant` steps and (later) page actions use it alike (GD3).
pub enum GrantWire {
    Stat { name: String, op: EffectOpWire, value: StatValueWire }, // "stat"
    Tag { tag: String },                 // "tag"
    Ability { ability: Ulid },           // "ability"
    Effect { effect: Ulid },             // "effect": a permanent effect (2.5)
    Item { item: Ulid },                 // "item": one instance into the record
    Pool { pool: Ulid, amount: u32 },    // "pool": raise a pool max (`>= 1`)
    Choice(ChoiceWire),                  // "choice"
    Progression { progression: String }, // "progression": entry into another table
}
/// A named choice (L4): the answer pair is (choice id, option id).
pub struct ChoiceWire {
    pub id: String,       // `is_id_part`, unique ruleset-wide
    pub name: String,     // `x-locale-key`
    pub min: u32,
    pub max: u32,         // `min <= max`, `max >= 1`; "choose N" is both N
    pub source: OptionSourceWire,
    pub prerequisites: Vec<PrerequisiteWire>, // implicit AND
}
pub enum OptionSourceWire {
    List(Vec<String>),        // "list": option ids, authored order, distinct
    Tagged { tag: String },   // "tagged": every option holding the tag
}
/// One authored option (package, perk, spell, lifepath answer).
pub struct OptionWire {
    pub id: String,        // `is_id_part`, unique in `Ruleset.options`
    pub name: String,      // `x-locale-key`
    pub tags: Vec<String>, // distinct, 1..=128 bytes each
    pub grants: Vec<GrantWire>,
    pub prerequisites: Vec<PrerequisiteWire>,
    pub repeatable: bool,  // may this option be taken again (B-7)
}
/// What a prerequisite may read (B-7): tags, stats, taken options, levels.
pub enum PrerequisiteWire {
    Tag { tag: String },                     // "tag": recipient holds the tag
    Stat { name: String, cmp: CompareWire, value: StatValueWire }, // "stat"
    Has { option: String },                  // "has": option already taken
    Level { progression: String, min: u32 }, // "level": levels taken >= min
    Not(Box<PrerequisiteWire>),
    All(Vec<PrerequisiteWire>),
    Any(Vec<PrerequisiteWire>),
}
pub enum CompareWire { Eq, Gte, Lte }        // "eq"/"gte"/"lte"; strictness via `Not`

/// One progression table (spec §3.4's `(level, grants[])`).
pub struct ProgressionWire {
    pub id: String,       // `is_id_part`, unique in the ruleset
    pub name: String,     // `x-locale-key`
    pub xp_stat: String,  // a declared `Int` stat of this ruleset (2.8: several)
    pub levels: Vec<LevelWire>,
}
pub struct LevelWire {
    pub threshold: i32,          // strictly increasing across `levels`
    pub grants: Vec<GrantWire>,  // may include `choice` grants (perk ruleset)
}
```

**Serde rules.** Every struct derives `Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema` with `deny_unknown_fields`; nested shapes take no `_note`. The six kind enums (`StepWire`, `GrantWire`, `PrerequisiteWire`, `OptionSourceWire`, `SpendWire`, `CompareWire`) are adjacent `type`/`value` snake_case with **hand-written `Deserialize`** implementations enforcing exact key sets per variant (the unit-variant trap; `StatKindWire`'s note at `combat.rs:59–77`), `Serialize`/`JsonSchema` derived. An unknown `type` word is `DataError::Malformed` (`error.rs:26–31`) at the step's pointer, naming the word (GD1's test). ULID fields carry `#[schemars(with = "crate::schema::UlidText")]` and `x-ref-kinds` from the one inventory table (T167a): `ALLOWED_ABILITY` (`inventory.rs:55`), `ALLOWED_ITEM` (`:44`), `ALLOWED_EFFECT` (`:58`), and a new `ALLOWED_CREATURE: &[ObjectKind] = &[ObjectKind::Creature]` beside `:45` for `PremadeWire.creature`. `name` fields carry `x-locale-key` (as `Ruleset.name`, `combat.rs:377–378`). Ids use `is_id_part` (1..=32 bytes `a-z0-9_`, `ir.rs:317–321`); other new strings are 1..=128 UTF-8 bytes (`MAX_ACTION_ID_BYTES` 128, `action_signatures.rs:39`). `StatValueWire` and `ExprWire` are reused unchanged (`combat.rs:100–175`). The three `Ruleset` fields are `#[serde(default, skip_serializing_if = "Option::is_none")]` and join the optional-missing list (`crates/crpg-data/AGENTS.md:45–53`) in the implementing task. `EffectOpWire` (`combat.rs:297–305`, `Add`/`Set`) is reused as a grant's stat operation: `Add` accumulates, `Set` replaces.

### Operation signatures (A1.1); specified here, implemented in F3

Engine namespaces `create` and `level` already exist (`ir.rs:312–315`), so a `crpg.actions/1` document can never declare them: `validate_actions_local` rejects an engine namespace (`actions.rs:105–109`). The signatures therefore belong in the code's built-in table, as `rest.take` is today (`crates/crpg-sim/src/operation/builtins.rs:193,223–238`), at F3 (T171b). This part writes no sim code; it fixes the signatures so F3 adds them verbatim.

| id | target | parameters (in order) |
|---|---|---|
| `create.commit` | none (`TargetRule::Forbidden`, as `rest.take`, `builtins.rs:233`) | `ruleset` ObjectRef req, `placement` ObjectRef req, `choices` List opt, `allocations` List opt, `premade` ObjectRef opt, `name` Text opt, `model` Text opt |
| `level.up` | none | `progression` Text req, `choices` List opt |
| `level.award` | none | `stat` Text req, `amount` Unsigned req (`>= 1`) |
| `level.grant` | none | `option` Text req |

Actor rules (F3): `level.*` take the character's creature record as actor (as `rest.take` checks, `builtins.rs:141–148`); `create.commit`'s actor is the requesting entity (open question 10). A call example (`create.commit`):

```json
{ "action_id": "create.commit",
  "args": {
    "ruleset":   { "type": "object_ref", "value": "00000000000000000000000016" },
    "placement": { "type": "object_ref", "value": "00000000000000000000000030" },
    "choices":   { "type": "list", "value": [
      { "type": "map", "value": { "choice": { "type": "text", "value": "ancestry" },
                                  "option": { "type": "text", "value": "dwarf" } } },
      { "type": "map", "value": { "choice": { "type": "text", "value": "class" },
                                  "option": { "type": "text", "value": "fighter" } } } ] },
    "allocations": { "type": "list", "value": [
      { "type": "map", "value": { "stat":  { "type": "text", "value": "might" },
                                  "value": { "type": "integer", "value": 14 } } } ] },
    "name": { "type": "text", "value": "Brega" } } }
```

A list of choices fits `action_signatures.rs` as one `List` parameter: `validate_call` checks exact categories and "containers constrain only their root category" (`action_signatures.rs:603–604`), so the element shape (`Map` with `choice`/`option` `Text` values) is validated by the handler (F3), not the store. Call budgets are the existing ones (`action_signatures.rs:35–49`): 32 parameters, depth 32, 4096 value nodes, 4096 bytes per text, 65536 canonical call bytes. `level.up` takes one progression and one threshold per call (B-13).

### The reserved UI shells (U8, `docs/adr/0029-kernel-range-and-time-model.md:393–395`)

No UI change in this part. When a later task binds them (UA5, `docs/adr/0039-crpg-range-and-scope.md:430–431`; the client work is F9, `:1833`): `character_creation` (`ui.rs:444`) reads `Ruleset.creation` in step order plus `Ruleset.options` and the ruleset's stats for `point_buy`/`roll`; `level_up` (`ui.rs:440`) reads `Ruleset.progression` (next threshold per progression) and the `choice` grants of the level being taken; `choice_steps` (`ui.rs:341`) renders one `ChoiceWire` (id, `min`/`max`, resolved option list, names, unmet prerequisites). The `reserved_kind` findings (`validation.rs:1222–1230,1386–1388,1679–1682`) stay until that task.

## Behaviour

- **B-1 (absence).** With `creation`, `options` and `progression` all absent, the ruleset behaves exactly as today (GD1, GD3): no creation steps run and no level is ever taken; `create.commit` and `level.*` refuse (Errors below).
- **B-2 (closed vocabulary).** A step whose `type` is not one of `roll`, `choose`, `point_buy`, `grant` fails at read time with a positioned `Malformed` naming the kind (GD1's test). The vocabulary grows only at the current tag (D32c).
- **B-3 (`roll` and `choose` are defined, not merely reserved).** `roll` names a stat and dice; the server draws one total per roll step at commit and writes it into the stat (row 1.1). `choose` is the choice shape of B-6 with grants on its options (GD1's "choose with grants"; row 1.5).
- **B-4 (one grant vocabulary).** Exactly the eight `GrantWire` kinds exist and are used alike by options (packages, perks, spells), `grant` steps, progression levels and — later — page actions (GD3). Grants apply in authored order, one at a time, at commit time.
- **B-5 (repetition and limits).** Repeating a grant is data-legal and applies in order: `stat` `Add` accumulates and the last `Set` wins, `tag`, `item`, `pool` accumulate, `ability`, `effect`, `progression` re-apply idempotently at run time (F3's rule), and a repeated `choice` grant is another answer. Grant lists respect `MAX_GRANTS` (Validation).
- **B-6 (choice naming, counts; L4).** A player's answer is the pair (choice id, option id), carried in `create.commit`/`level.up`'s `choices` list. The server checks: the choice exists in the answered context, the answer count is within the choice's `min`/`max`, no option is answered twice unless repeatable, and every answered option's prerequisites hold. A breaking call is refused with a typed error and changes nothing (L4).
- **B-7 (take-again and prerequisites).** `OptionWire.repeatable: false` means the option may be taken at most once per character, across creation answers, level choices and `level.grant` (B-17); the server checks it against the record's answer history. Prerequisites read exactly: the character's tags (`PrerequisiteWire::Tag`), the current values of `Int`/`Fixed` stats (`stat`), options already taken (`has`), and levels already taken in a named progression (`level`). They never read dice, the clock, item state or another character (GD12).
- **B-8 (point-buy; row 1.2).** The budget is an expression over allocated stats: `cost` is an `ExprWire` in which every `Stat(name)` node reads the step's allocation for a stat listed in `stats` (the documented reading of `Stat` inside `point_buy.cost`; `ExprWire`'s ruleset meaning is "the fully modified value of another stat", `combat.rs:131–132`), and the allocation is valid when `cost <= limit` (`spend: exact` requires equality). Per-stat bounds `min`/`max` are checked first. Rising costs are the piecewise-linear expression `c_i * min(max(v - i, 0), 1)` summed per stat (example (ii)); the editor compiles a step-cost form into it (open question 1). Server-validated (L4).
- **B-9 (packages are option sets).** Race, class and background are authored option tags and choice ids, never engine words: the shape has no such field, and a ruleset with no class-like choice must validate (row 1.6), proved by example (ii).
- **B-10 (pre-mades; row 1.4).** `CreationWire.pre_mades` offers authored creatures. `create.commit` with `premade` registers that creature prefab's record and skips every step; `name`/`model` may still override identity. A call that gives both `premade` and step answers is refused.
- **B-11 (starting equipment).** Starting equipment is `item` grants in a `grant` step (or on an option); no separate shape exists.
- **B-12 (identity).** Identity is `create.commit`'s optional `name` (a runtime display name, 1..=128 bytes) and `model` (an `assets.lock` key, as `Creature.model`, `document.rs:169`). No portrait field exists (search in Readings) and none is added; face/body from parts is row 1.9, out of scope.
- **B-13 (progression table).** Each `ProgressionWire` is `(threshold, grants)` over its `xp_stat`, thresholds strictly increasing. One `level.up` call takes exactly one level of one progression: the first not-yet-taken level whose threshold is `<=` the record's current `xp_stat` value, applying its grants in order and answering its `choice` grants from `choices`. Multiclassing is several progressions on one ruleset (2.6); a `progression` grant adds entry to another table (B-16).
- **B-14 (where XP lives).** XP is an ordinary `Int` stat of the ruleset, named by `xp_stat`; it lives on the creature record like any stat. Awards are `level.award` calls from pages or later hooks (rows 2.2, 2.8); kill XP is a ruleset option, not built in. A second XP stat is a second progression over a second stat (2.8).
- **B-15 (character level vs class level).** There is no engine character-level concept. A class level is "levels taken in one progression" (runtime state, B-21); a ruleset that wants a readable character level grants `GrantWire::Stat { name: "level", op: Add, value: Int(1) }` in every level of every progression it counts, exactly as example (i) does.
- **B-16 (multiclassing).** A character holds entries in several progressions at once; `level.up` names the progression to advance; a `progression` grant (from a choice, a level or `level.grant`) adds entry at zero levels taken. Re-entry is idempotent.
- **B-17 (`level.grant`; GD3).** A grant applied by an action is `level.grant { option }`: the server applies that option's `grants` to the actor's record after checking its prerequisites and its `repeatable` rule exactly as a choice answer is checked. This is the path for trainers and faction-gated teaching (row 2.7) and hook-driven skill-by-use (row 2.3).
- **B-18 (operation signatures).** The four ids of the table above exist in the built-in table at F3, never in `crpg.actions/1` (engine namespace, `actions.rs:105`); their arguments are typed per the table, with a choice list as one `List` parameter whose elements the handler checks (Interface).
- **B-19 (UI shells).** The mapping in Interface stands; no UI code or schema changes here (U8/UA5).
- **B-20 (`not_executed` rows).** Four rows join `NOT_EXECUTED` (`runnable.rs:74–352`), all family `crpg.ruleset`, all owner `F3`: `/creation` (Present) `no run time runs a ruleset's creation steps`; `/creation/pre_mades` (NonEmpty) `no run time offers a ruleset's pre-made characters`; `/progression` (NonEmpty) `no run time advances a ruleset's progressions`; `/options` (NonEmpty) `no run time applies an authored option's grants`.
- **B-21 (what F3 stores).** To know which levels and choices were taken, F3 stores on the creature record (`crates/crpg-sim/src/creature.rs:49–66`): a progression list of (progression id, levels taken) in entry order, and the answer history of (choice id, option id) pairs in application order; XP stays in the record's stat vectors. Ids are stable `is_id_part` text, so records key by text; no authored id is a ULID.
- **B-22 (GD12).** Of the three, this part changes only the **action economy's pool sizes** (`GrantWire::Pool` raises a pool template's max at run time). It reads and writes neither the campaign clock nor the encounter timeline, and no rule here reads two of the three.
- **B-23 (determinism).** Every order is authored order (steps, options, grant lists, level tables) or application order (answers, levels taken); no runtime id is generated anywhere in these shapes.

## Validation

Read-time, in `validate_local`'s `Ruleset` arm (`DataError::Malformed`, `error.rs:26–31`; single-document invariants are read-time per `crates/crpg-data/AGENTS.md`), **first failure wins** in this order, each message naming the offending id/kind at its JSON pointer:

1. Ids: `is_id_part` grammar and uniqueness — option ids across `options`, choice ids across every nested `ChoiceWire`, progression ids, pre-made ids; strings (names, tags, dice) 1..=128 bytes; tags distinct within a list.
2. Caps: every limit in the table below.
3. `roll`: `stat` declared and `Int`; `dice` 1..=128 bytes.
4. `point_buy`: `stats` distinct, each declared and `Int`; `min <= max` per stat; `limit >= 0`; `cost` expression holds `Int` literals and `Stat` nodes naming listed stats only, within `MAX_EXPR_DEPTH` 32 and `MAX_EXPR_NODES` 4096 (the T136b expression rules, `validate_ruleset_kernel`).
5. `choice`: `min <= max`, `max >= 1`; `source` list distinct option ids that resolve in `options`, or a nonempty `tag` matching at least one option (a choice that can never be answered is refused at read time); prerequisites resolve (`stat` declared and `Int`/`Fixed`; `has` an option id; `level` a progression id).
6. Grants (recursing into `choice` grants under the caps): `stat` name declared and its `StatDecl.kind` matching the `StatValueWire` variant; `pool` resolves to `pools[*].id` with `amount >= 1`; `progression` names a progression id; `tag` nonempty.
7. `progression`: `xp_stat` declared and `Int`; thresholds strictly increasing; per-level grants as 6.

Cross-document, in `validate` (collected and positioned as today):

- The new ULID fields join the private inventory's **one** reference list (`inventory.rs`; no second list, `crates/crpg-data/AGENTS.md`): `grant ability` (`ALLOWED_ABILITY`), `grant item` (`ALLOWED_ITEM`), `grant effect` (`ALLOWED_EFFECT`), `pre-made creature` (new `ALLOWED_CREATURE`). Dangling, wrong-kind and foreign findings reuse `DanglingReference`, `WrongReferenceKind` and `ForeignReference` (`validation.rs:70–74`).
- Each `name` is checked as a locale key: existing `MissingLocaleKey` (`validation.rs:88`).
- One new code: `GrantNotPermanent` (word `grant_not_permanent`, `Error`) at a `GrantWire::Effect`'s `effect` reference whose effect is not permanent (T171a1's permanence flag; assumed below). A timed effect cannot be a permanent grant. No other new `DiagnosticCode`.

Limits, with the reason:

| Constant | Value | Why |
|---|---|---|
| `MAX_CREATION_STEPS` | 64 | a creation wizard is short; mirrors the UI's 64 screens/sections bound (T142, `crates/crpg-data/AGENTS.md`) |
| `MAX_PREMADES` | 64 | same 64 family (DOS2 ships six, `docs/reviews/F2-creation-progression-facts.md:80`) |
| `MAX_OPTIONS` | 1024 | mirrors `MAX_STATS`/`MAX_TAGS` 1024 (`crates/crpg-rules/src/lib.rs:42–47`) |
| `MAX_GRANTS` per grant list | 256 | mirrors the 256 band/natural caps (T015); 16 such lists stay under kernel `MAX_MODIFIERS` 4096 |
| `MAX_LEVELS` per progression | 256 | same 256 family; no named ruleset is near it |
| `MAX_PROGRESSIONS` | 64 | mirrors `MAX_PLAYER_SLOTS` 64 (T186) |
| `MAX_POINT_BUY_STATS` per step | 64 | same 64 family; more rows is a table, not a point-buy |
| strings | ids `is_id_part` 1..=32 bytes; other new strings 1..=128 bytes | matches `MAX_ID_PART_BYTES` 32 (`ir.rs:318`) and `MAX_ACTION_ID_BYTES` 128 (`action_signatures.rs:39`) |

Call-time answers are bounded by `MAX_ACTION_*` (Interface) and by each choice's `min`/`max`.

## Example documents

Both are the three new fields inside a `crpg.ruleset/2` document (envelope and every other field exactly as `rulesets/srd-lite/ruleset.json` today). Example (i) `srd-lite` with levels, classes and spell slots per rest; example (ii) a classless percentile/point-buy/perk ruleset.

**(i) `srd-lite` extended** (stats `might`, `guile`, `resolve`, `ward`, `health`; pools `…1E` action and `…1F` spell slots with `on_rest` refresh):

```json
"options": [
  { "id": "dwarf", "name": "fixture.opt.dwarf", "tags": ["ancestry"], "repeatable": false,
    "grants": [ { "type": "stat", "value": { "name": "health", "op": { "type": "add" }, "value": { "type": "int", "value": 2 } } },
                { "type": "tag", "value": { "tag": "dwarf" } } ], "prerequisites": [] },
  { "id": "fighter", "name": "fixture.opt.fighter", "tags": ["class"], "repeatable": false,
    "grants": [ { "type": "ability", "value": { "ability": "00000000000000000000000017" } } ], "prerequisites": [] },
  { "id": "wizard", "name": "fixture.opt.wizard", "tags": ["class"], "repeatable": false,
    "grants": [ { "type": "pool", "value": { "pool": "0000000000000000000000001F", "amount": 1 } },
                { "type": "choice", "value": { "id": "spell", "name": "fixture.choice.spell", "min": 1, "max": 1,
                    "source": { "type": "tagged", "value": { "tag": "spell-1" } }, "prerequisites": [] } } ],
    "prerequisites": [] },
  { "id": "magic-missile", "name": "fixture.opt.magic-missile", "tags": ["spell-1"], "repeatable": true,
    "grants": [ { "type": "ability", "value": { "ability": "00000000000000000000000018" } } ], "prerequisites": [] } ],
"creation": {
  "pre_mades": [],
  "steps": [
    { "type": "choose", "value": { "id": "ancestry", "name": "fixture.choice.ancestry", "min": 1, "max": 1,
        "source": { "type": "tagged", "value": { "tag": "ancestry" } }, "prerequisites": [] } },
    { "type": "choose", "value": { "id": "class", "name": "fixture.choice.class", "min": 1, "max": 1,
        "source": { "type": "tagged", "value": { "tag": "class" } }, "prerequisites": [] } },
    { "type": "point_buy", "value": {
        "stats": [ { "name": "might", "min": 8, "max": 15 }, { "name": "guile", "min": 8, "max": 15 },
                   { "name": "resolve", "min": 8, "max": 15 } ],
        "limit": 27, "spend": { "type": "exact" },
        "cost": { "type": "add", "value": {
          "left":  { "type": "add", "value": { "left": { "type": "stat", "value": "might" },
                                               "right": { "type": "stat", "value": "guile" } } },
          "right": { "type": "stat", "value": "resolve" } } } } },
    { "type": "grant", "value": [
        { "type": "item", "value": { "item": "00000000000000000000000021" } },
        { "type": "item", "value": { "item": "00000000000000000000000022" } } ] } ] },
"progression": [
  { "id": "fighter", "name": "fixture.prog.fighter", "xp_stat": "xp",
    "levels": [
      { "threshold": 0,   "grants": [ { "type": "stat", "value": { "name": "level", "op": { "type": "add" }, "value": { "type": "int", "value": 1 } } },
                                      { "type": "stat", "value": { "name": "health", "op": { "type": "add" }, "value": { "type": "int", "value": 5 } } } ] },
      { "threshold": 300, "grants": [ { "type": "stat", "value": { "name": "level", "op": { "type": "add" }, "value": { "type": "int", "value": 1 } } },
                                      { "type": "pool", "value": { "pool": "0000000000000000000000001E", "amount": 1 } } ] } ] },
  { "id": "wizard", "name": "fixture.prog.wizard", "xp_stat": "xp",
    "levels": [
      { "threshold": 0,   "grants": [ { "type": "stat", "value": { "name": "level", "op": { "type": "add" }, "value": { "type": "int", "value": 1 } } },
                                      { "type": "pool", "value": { "pool": "0000000000000000000000001F", "amount": 1 } } ] },
      { "threshold": 300, "grants": [ { "type": "pool", "value": { "pool": "0000000000000000000000001F", "amount": 1 } },
                                      { "type": "choice", "value": { "id": "spell", "name": "fixture.choice.spell", "min": 1, "max": 1,
                                          "source": { "type": "tagged", "value": { "tag": "spell-1" } }, "prerequisites": [] } } ] } ] } ]
```

Spell slots per rest are `GrantWire::Pool` on the `on_rest` pool `…1F` (`RefreshWire::OnRest`, `combat.rs:196`); multiclassing is one creature holding `fighter` and `wizard` entries (2.6).

**(ii) classless percentile / action point / point-buy / perks** (skills are `Int` stats; action points are pool `…2A`):

```json
"options": [
  { "id": "toughness", "name": "fixture.opt.toughness", "tags": ["perk"], "repeatable": false,
    "grants": [ { "type": "stat", "value": { "name": "health", "op": { "type": "add" }, "value": { "type": "int", "value": 10 } } } ],
    "prerequisites": [ { "type": "stat", "value": { "name": "athletics", "cmp": "gte", "value": { "type": "int", "value": 50 } } } ] },
  { "id": "marathon", "name": "fixture.opt.marathon", "tags": ["perk"], "repeatable": true,
    "grants": [ { "type": "pool", "value": { "pool": "0000000000000000000000002A", "amount": 1 } } ],
    "prerequisites": [ { "type": "all", "value": [
        { "type": "has", "value": { "option": "toughness" } },
        { "type": "stat", "value": { "name": "athletics", "cmp": "gte", "value": { "type": "int", "value": 70 } } } ] } ] } ],
"creation": {
  "pre_mades": [ { "id": "veteran", "name": "fixture.pre.veteran", "creature": "00000000000000000000000040" } ],
  "steps": [
    { "type": "point_buy", "value": {
        "stats": [ { "name": "athletics", "min": 0, "max": 4 }, { "name": "stealth", "min": 0, "max": 4 } ],
        "limit": 12,
        "cost": {
          "type": "add",
          "value": {
            "left": {
              "type": "add",
              "value": {
                "left": {
                  "type": "add",
                  "value": {
                    "left": {
                      "type": "min",
                      "value": {
                        "left": {
                          "type": "stat",
                          "value": "athletics"
                        },
                        "right": {
                          "type": "literal",
                          "value": {
                            "type": "int",
                            "value": 1
                          }
                        }
                      }
                    },
                    "right": {
                      "type": "min",
                      "value": {
                        "left": {
                          "type": "max",
                          "value": {
                            "left": {
                              "type": "subtract",
                              "value": {
                                "left": {
                                  "type": "stat",
                                  "value": "athletics"
                                },
                                "right": {
                                  "type": "literal",
                                  "value": {
                                    "type": "int",
                                    "value": 1
                                  }
                                }
                              }
                            },
                            "right": {
                              "type": "literal",
                              "value": {
                                "type": "int",
                                "value": 0
                              }
                            }
                          }
                        },
                        "right": {
                          "type": "literal",
                          "value": {
                            "type": "int",
                            "value": 1
                          }
                        }
                      }
                    }
                  }
                },
                "right": {
                  "type": "multiply",
                  "value": {
                    "left": {
                      "type": "max",
                      "value": {
                        "left": {
                          "type": "subtract",
                          "value": {
                            "left": {
                              "type": "stat",
                              "value": "athletics"
                            },
                            "right": {
                              "type": "literal",
                              "value": {
                                "type": "int",
                                "value": 2
                              }
                            }
                          }
                        },
                        "right": {
                          "type": "literal",
                          "value": {
                            "type": "int",
                            "value": 0
                          }
                        }
                      }
                    },
                    "right": {
                      "type": "literal",
                      "value": {
                        "type": "int",
                        "value": 2
                      }
                    }
                  }
                }
              }
            },
            "right": {
              "type": "multiply",
              "value": {
                "left": {
                  "type": "stat",
                  "value": "stealth"
                },
                "right": {
                  "type": "literal",
                  "value": {
                    "type": "int",
                    "value": 2
                  }
                }
              }
            }
          }
        } } },
    { "type": "grant", "value": [ { "type": "item", "value": { "item": "00000000000000000000000021" } } ] } ] },
"progression": [
  { "id": "career", "name": "fixture.prog.career", "xp_stat": "xp",
    "levels": [
      { "threshold": 100, "grants": [ { "type": "choice", "value": { "id": "perk", "name": "fixture.choice.perk", "min": 1, "max": 1,
          "source": { "type": "tagged", "value": { "tag": "perk" } }, "prerequisites": [] } } ] },
      { "threshold": 250, "grants": [ { "type": "choice", "value": { "id": "perk", "name": "fixture.choice.perk", "min": 1, "max": 1,
          "source": { "type": "tagged", "value": { "tag": "perk" } }, "prerequisites": [] } } ] } ] },
  { "id": "discovery", "name": "fixture.prog.discovery", "xp_stat": "discovery_xp",
    "levels": [ { "threshold": 50, "grants": [ { "type": "stat", "value": { "name": "resolve", "op": { "type": "add" }, "value": { "type": "int", "value": 1 } } } ] } ] } ]
```

The `cost` expression is `min(v_a,1) + min(max(v_a-1,0),1) + 2*max(v_a-2,0) + 2*v_s`: `athletics`' first two points cost 1 each and points 3–4 cost 2 each (rising costs, B-8), `stealth` is 2 per point; the example allocation (2 in each) spends 6 of 12, and 3 points of `athletics` alone cost 4. A longer step-cost table is the same shape one `min` term wider. The classless ruleset has no class option and validates (row 1.6); `discovery` is the second XP stat (row 2.8).

**Range-table coverage (one line each).** 1.1 rolled stats: said (`roll` step). 1.2 point-buy: said (`point_buy`, examples). 1.3 race/class/background packages: said (options with grants; the words are authored ids). 1.4 pre-mades: said (`pre_mades`, example (ii)). 1.5 lifepath: said (`choose` steps with grants). 1.6 classless start: said (no class field at all; example (ii)). 1.7 aptitude as second build axis: said for the data (grants feed a derived `Int` stat declared as today, `combat.rs:82–90`); its outside-fight evaluation is A.1's later task (F3/F7). 1.8 party member for a fee: said (`create.commit` is a callable operation; the fee is a page action on an item or variable — F0i-1/F5 wire the page). 1.9 face and body from parts: left to X4/spec §22 #4 (tier 3). 2.1 XP and levels: said (progression table). 2.2 quest-only XP: said (`level.award` from pages). 2.3 skill-by-use: said for the data (`level.grant`); the AfterRoll hook dispatch is F14. 2.4 no XP and no levels: said (absence, B-1). 2.5 perks and passive trees: said (options + prerequisites + `choice` grants; permanent effects assumed of T171a1). 2.6 multiclassing: said (several progressions; `progression` grant). 2.7 trainers and faction gates: said (`level.grant` + a page check). 2.8 separate discovery XP: said (second progression, example (ii)).

## Tests

Named functions, each input → expected; every Behaviour item has one that fails if the code is wrong. Suite `crates/crpg-data/tests/creation_progression.rs`, plus the pin edits in "What must not change".

- `fn absence_is_todays_behaviour()` (B-1): ruleset without the three fields decodes `None`×3, re-encodes byte-identically, and adds no `validate_runnable` finding.
- `fn unknown_step_kind_names_the_kind()` (B-2): `creation.steps[1] = {"type":"totem","value":null}` → `Malformed` at `/creation/steps/1`, message contains `totem`.
- `fn roll_and_choose_are_defined()` (B-3): a `roll` and a `choose` step decode; a `roll` value with an unknown key is `Malformed`; the vocabulary constant equals `["choose","grant","point_buy","roll"]`.
- `fn grant_vocabulary_is_eight_kinds()` (B-4): each of the eight kinds decodes; a ninth (`{"type":"feat",...}`) is `Malformed` naming `feat`.
- `fn repetition_applies_in_authored_order()` (B-5): two `stat` `Add` grants plus one `Set` report application order `Add, Add, Set`; `MAX_GRANTS + 1` entries → `Malformed` naming the cap.
- `fn answers_name_choice_and_option()` (B-6): the call example decodes; unknown choice id, count outside `min`/`max`, and duplicate non-repeatable option each give their named refusal id (F3, Errors).
- `fn repeatable_and_prerequisites()` (B-7): a `repeatable:false` option answered twice → `create.option_taken`; each prerequisite leaf evaluates against its documented fact only; a leaf naming an undeclared stat is `Malformed`.
- `fn point_buy_expression_reads_allocations()` (B-8): allocation within bounds with `cost == limit` under `spend: exact` passes; `cost > limit`, an allocation outside `min..=max`, and a `Stat` node naming an unlisted stat each fail at their own message; example (ii)'s cost gives 2 for 2 points of `athletics` and 4 for 3.
- `fn classless_ruleset_has_no_class_word()` (B-9): example (ii) validates with zero findings and its schema has no class/race/background property.
- `fn premade_skips_steps()` (B-10): a commit with `premade` and empty answers is well-formed; one with `premade` and answers is refused `create.both_answers`.
- `fn starting_equipment_is_item_grants()` (B-11): the `grant` step's item grants decode and each ULID is an inventory edge (`explain_object` shows it).
- `fn identity_is_name_and_model()` (B-12): `name`/`model` decode as call args; the generated schema contains no `portrait` property.
- `fn threshold_table_over_xp_stat()` (B-13): thresholds `0,300` decode; `300,300` is `Malformed` "strictly increasing"; `xp_stat` naming a non-`Int` or undeclared stat is `Malformed`.
- `fn xp_is_an_ordinary_stat()` (B-14): `xp_stat: "xp"` names a declared `Int` stat; `level.award`'s signature is exactly `stat` + `amount`.
- `fn no_engine_character_level()` (B-15): no field or variant names a character level; example (i)'s `level` grant decodes as an ordinary `stat` grant.
- `fn several_progressions_at_once()` (B-16): two progressions with distinct ids decode; a duplicate id is `Malformed`; a `progression` grant naming a third table decodes.
- `fn level_grant_applies_an_option()` (B-17): `level.grant`'s signature is `option` only; an already-taken non-repeatable option is refused `level.option_taken`; unmet prerequisites give `level.prerequisite_unmet`.
- `fn engine_signatures_live_in_the_builtin_table()` (B-18): a `crpg.actions/1` document declaring `create.commit` is `Malformed` "is an engine namespace" (existing, `actions.rs:105`); the four ids, targets and parameter lists equal the Interface table (pinned here; a `crpg-sim` test at F3).
- `fn ui_shells_unchanged()` (B-19): `level_up`, `character_creation` and `choice_steps` are still `reserved_kind` findings, byte-equal diagnostics.
- `fn not_executed_rows_added()` (B-20): `not_executed_findings` over a ruleset holding all three fields reports exactly B-20's four warnings.
- `fn f3_record_storage_names()` (B-21): the contract's record shape (progression list, ordered answer history) is asserted against `CreatureState`'s field list at F3 so T171b cannot invent a second history.
- `fn gd12_touches_only_pool_sizes()` (B-22): a grant set raising pool maxima is legal and no shape in the module references `RestId`, ticks or clocks (source grep in the suite).
- `fn order_is_authored_order()` (B-23): identical documents give identical canonical bytes and identical applied-order listings across runs.
- `fn pinned_lists_gain_the_new_names()` (pins): every file in "What must not change" carries exactly the new value named there.

## Owns

- `crates/crpg-data/src/combat.rs` (the three `Ruleset` fields and the wire types), `schemas/ruleset.schema.json` (regenerated only), `crates/crpg-data/src/runnable.rs` (four `NOT_EXECUTED` rows), `crates/crpg-data/src/inventory.rs` (four reference rows + `ALLOWED_CREATURE`), `crates/crpg-data/src/validation.rs` (`GrantNotPermanent` + its emitter), `crates/crpg-data/AGENTS.md` and `docs/architecture/crpg-data.md` (this family, signed), the test files named in "What must not change", and the new suite `tests/creation_progression.rs`.
- Not owned: `crpg-sim` (F3 implements the operation rows and record storage), `crpg.ui` (no UI change), `crpg.actions` documents, `tasks/`, ADRs.

## Errors and limits

Read-time: `DataError::Malformed` with the document path and a message naming the offending kind/id, first failure in Validation's order (as `actions.rs:97–183` does for its family).

F3 refusal ids (`HandlerRefusal::Rule`, in the style of `rest.in_encounter`, `crates/crpg-sim/src/operation/builtins.rs:143–147`), named here so L4's typed refusal text is fixed; exhaustive for this part:

| id | when |
|---|---|
| `create.no_creation` / `create.no_actor` | ruleset has no `creation` / no requesting entity (open question 10) |
| `create.premade_unknown` / `create.premade_kind` | `premade` not offered / not a creature |
| `create.both_answers` / `create.missing_answer` | `premade` with answers / a step answered twice or not at all |
| `create.answer_count` | answers outside a choice's `min`/`max` |
| `create.unknown_choice` / `create.unknown_option` | answer names nothing |
| `create.option_taken` / `create.prerequisite_unmet` | B-7 checks |
| `create.budget` | `point_buy` cost outside `limit` (or `spend: exact` inequality) |
| `create.stat_bounds` / `create.allocation_unknown` | allocation outside `min..=max` / unlisted stat |
| `create.roll_draw` | the roll draw or its stat write failed (F3) |
| `level.no_progression` / `level.unknown_progression` | absent `progression` field / unknown id |
| `level.threshold_unmet` / `level.max_level` | XP below the next threshold / table exhausted |
| `level.unknown_choice` / `level.answer_count` / `level.option_taken` / `level.prerequisite_unmet` | as `create.*`, for a level's `choice` grants |
| `level.award_stat` / `level.amount_range` | `stat` not a declared `Int` stat / amount not 1..=`i32::MAX` |
| `level.unknown_option` / `level.grant_prerequisite` | `level.grant` checks |

Limits are the Validation table; call-time budgets are `MAX_ACTION_*` (`action_signatures.rs:35–49`); whole documents stay under `CAMPAIGN_LIMITS` (F0s).

## What must not change

- Every existing document decodes and re-encodes **byte for byte** (the three fields are optional-missing with `skip_serializing_if`); `crpg.ruleset/2` keeps its tag with no migration edge (D32c); no golden moves (testkit/sim goldens cover no ruleset JSON change); the family/schema counts stay 23/25 (`src/schema.rs:90`, `src/migrations/mod.rs:76–78`).
- Existing test pins that **do** change, each one a listed edit:
  1. `crates/crpg-data/tests/round_trip.rs:248–281` — the `Ruleset` literal gains `creation: None, options: None, progression: None,`.
  2. `crates/crpg-data/tests/support/migration_gate.rs:400–433` — the same three lines in its `Ruleset` literal.
  3. `crates/crpg-data/tests/schema_drift.rs:214–223` — the `"ruleset"` list gains `"creation"`, `"options"`, `"progression"`.
  4. `crates/crpg-data/tests/rt_fields_contract.rs:390–411` — the `keys(&ruleset)` list gains `"creation"` (after `"attributes"`), `"options"` (after `"name"`), `"progression"` (after `"preview"`), all lowercase lexical.
  5. `crates/crpg-data/tests/schema_annotations.rs` `EXPECTED` — one row per new classified field: `PremadeWire.{id,name,creature}`, `RollStep.{stat,dice}`, `PointBuyStep.limit`, `PointBuyStatWire.{name,min,max}`, `ChoiceWire.{id,name}`, `OptionWire.{id,name,tags}`, `GrantWire`'s `stat.name`/`tag`/`ability`/`effect`/`item`/`pool`/`progression`, `PrerequisiteWire`'s `tag`/`stat.name`/`option`/`progression`, `ProgressionWire.{id,name,xp_stat}`, `LevelWire.threshold`.
  6. `crates/crpg-data/tests/runnable.rs:1282ff` and `crates/crpg-data/tests/runnable_contract.rs:1026ff` — the `NOT_EXECUTED` literal lists gain B-20's four rows.
  7. `crates/crpg-edit/src/intent/recipes.rs:1851` — the production `Ruleset` literal gains the three `None`s; `crpg-data` and `crpg-edit` land in one batch, never apart (the T186 ordering rule).
- `schemas/ruleset.schema.json` bytes change, but only as regenerated by `cargo run -p crpg-data --example generate_schemas -- schemas` (S-set human review, as `tasks/T189.md`'s). No other schema file changes.

## Assumed of the other part (T171a1) and of the unwritten F0 contracts (D106)

T171a1 (the least shape this part needs; not designed here):
1. A condition shape usable as a tag test. `PrerequisiteWire::Tag` is exactly `ConditionExpr::HasTag` semantics (`crates/crpg-rules/src/modifier.rs:99`). If T171a1 publishes an authored condition tree (`HasTag`/`Not`/`All`/`Any`), the merge may fold this part's `All`/`Any`/`Not` into it (open question 3).
2. Effect documents carry a permanence flag (permanent vs timed), so `GrantWire::Effect` grants permanent effects (row 2.5) and the `grant_not_permanent` check reads the flag.
3. Item instances (GD9) exist so `GrantWire::Item` gives one instance; equipment slots, while-equipped effects, rest kinds and reactions stay entirely T171a1's.

F0 (D106 lists): F0b's registry/built-in table (`docs/adr/0039-crpg-range-and-scope.md:1797`, landed as T182b–e) takes the four rows of Interface beside `rest.take`; F0q's `ENGINE_NAMESPACES` already lists `create`/`level` (`ir.rs:312–315`) and the `NOT_EXECUTED` row format (`runnable.rs:74`) is fixed; F0s's `CAMPAIGN_LIMITS` bounds these documents; F0i-1's page bridge (`:1806`, rows 1.8 and 2.2) will route page calls to `create.commit`/`level.award`; F0j-2 (`:1810`) sources engine signatures for `compile` from F0b's built-ins; F5 (`:1829`) names `level.award` its award verb; F1's audit (`:1823`) covers the editor questions (open questions 2, 6).

## Out of scope

- Any code, `tasks/` or ADR edit; no cargo (this is a doc slot).
- T171a1's families (conditions as an authored shape, equipment, rests, reactions, damage routing, permanent/while-equipped effect mechanics) and T171a3.
- UI work and un-reserving `level_up`/`character_creation`/`choice_steps` (UA5 binding: F9, `:1833`); protocol offers (F0g/F0h); run time (F3).
- Face/body from parts (row 1.9, X4), portraits (not found), reroll policies on `roll`, kill-XP policy, XP-curve authoring tools, and page vocabulary (F5).

## Open questions for the architect

1. **Rising costs: expression vs step table.** (a) `PointBuyStep.cost` is the one mechanism and the editor compiles a step-cost form into the `Min`/`Max` expression (picked; row 1.2's own words are "the budget is an expression over allocated stats"); (b) add `step_costs: Vec<u32>` per stat summed into `spent`. **(user only)** if hand-written JSON must express rising costs readably.
2. **Where the types live:** `combat.rs` beside `Ruleset` (picked; T186 keeps types by their owner) vs a new `progression.rs` module. Cosmetic.
3. **[cross-part, merge-time] One condition tree or a wrapper:** T171a1's condition type extended with stat/option/level leaves, vs this draft's `PrerequisiteWire` wrapping the tag condition (picked: designs nothing of T171a1).
4. **Pre-made placement:** a top-level `pre_mades` offering whose commit skips the steps (picked; DOS2's "…or a custom one") vs pre-mades as ordinary options.
5. **`grant_not_permanent` severity:** `Error` (picked) vs `Warning` until T171a1's permanence flag exists (the check cannot run before it).
6. **Answer wire:** one `choices` `List` of `{choice, option}` maps plus a separate `allocations` list (picked) vs a single map of choice → answers. **(user only)** if other per-answer payloads are expected (e.g. lifepath free-text).
7. **Engine signatures for `compile`:** F0j-2's row says "built-ins from F0b" (`:1810`); confirm `create.*`/`level.*` reach `crpg-game`'s compile that way, and that `PAGES_CALL_OPERATIONS` (`:2147`) flips `true` (F0i) before pages may call them. **(user only)** if pages must call `create.commit` before F0i.
8. **Choice-id scope:** ruleset-wide uniqueness (picked; one answer namespace) vs per-step/level uniqueness.
9. **`level.award` vs a generic stat verb:** engine `level.award` (picked; row 2.2's award) vs one generic stat-change operation reused for XP (F4's `var.set` pattern). **(user only)**.
10. **`create.commit`'s actor before any entity exists:** `Operation.actor` is required (`crates/crpg-sim/src/operation/mod.rs:58–69`); picked: the host passes an existing entity (a seat's controlled creature) and the data changes nothing; alternatives are a system sentinel or a `create.no_actor` refusal at campaign start. **(user only)**.

## Agent log
- 2026-12-27 (UTC) · opencode-go/mimo-v2.6-pro + T171a2-draft-b · Blind draft of the T171a2 creation/progression contract: shapes as optional `crpg.ruleset/2` fields, one grant vocabulary, named choice answers, the `create.*`/`level.*` signatures and the two-ruleset examples, so the architect can merge it with draft a.
