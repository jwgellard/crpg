# T103 — the `intent` command layer, the `crpg.plan/1` codec, and `RecordAsset` (`crpg-edit`)

**Status: draft A, 2026-12-01 (UTC). Not approved.** Blind draft; a Claude
architect writes the final contract and the user approves it. Nothing here is
approved. Branch `task/T103-draft-a-d1`, attempt 1. Drafted from ADR-0038
(accepted, D83; `docs/adr/0038-authoring-ux.md:223–307` C, `:443–447` A6,
`:360–371` K2–K3, `:580–591` M3, `:628–635` U-T103, `:687–818` §R),
`tasks/DECISIONS-D83.md`, `tasks/T058.md` (the command API this layer sits on)
and the merged `crates/crpg-edit`; every fact was re-checked against the cited
source on this branch. T167 (`tasks/T167.md`, data prerequisites) runs before
T103; this contract states what it borrows from it.

Notation: `id(n)` is `Ulid::from_u128(n)`; its text is 26 Crockford characters.
"The valid fixture" is `crates/crpg-data/tests/fixtures/one_area_one_creature/`
embedded by `crates/crpg-edit/tests/support/mod.rs:11–97`: campaign `id(1)`,
world `id(2)`, area `id(3)`, creature `id(4)`, spawn placement `id(5)`, locale
keys `fixture.campaign|creature|on-enter|spawn|start|world`.

## Task

Add to `crpg-edit` (and nothing else) the author-facing command layer of
ADR-0038 §C: a module `intent` that compiles an ordered list of thirteen
authoring operations (`Op`) into `EditCommand`s and applies them with one
`apply_batch` (C1–C2), the `crpg.plan/1` codec that turns a plan document into
that list and back (W1–W2), and the one `EditCommand` addition, `RecordAsset`
(A6). `EditCommand`, its invariants, caps, receipts and undo stay unchanged
except for `RecordAsset`. No new crate and no new external dependency
(`docs/adr/0038-authoring-ux.md:841–844`).

## Parts

All three parts are in `crpg-edit`; none is S-set. `crpg-edit` is not in the
serialized set (`docs/IMPLEMENTATION_PLAN.md:86–98`: only `crpg-contracts`, the
`crpg-sim` `World`/tick order, `crpg-data` schema versions and migrations, the
`crpg-godot` boundary and the workspace manifest/deny/workflows are). No part
changes a schema version, a migration, or any golden.

| Part | Crate | Scope | S-set | Goldens |
|---|---|---|---|---|
| T103a | `crpg-edit` | `RecordAsset` command and its lock-writing apply path | no | none |
| T103b | `crpg-edit` | the `intent` module (ops, compile, apply, references, recipes, errors, hint table) | no | none |
| T103c | `crpg-edit` | the `plan` codec (W1/W2) and the U-T103-1 plan half | no | none |

Order: a → b → c serially (b's `import` op compiles to a's `RecordAsset`; c's
codec turns plan JSON into b's `Op`). One branch, one PR. A separate
**`crpg-data` prerequisite** (below) lands before T103c: the public strict-JSON
reader W2 needs. It is not a T103 part.

### T103a owns
- `crates/crpg-edit/src/command.rs` (add `RecordAsset`), `crates/crpg-edit/src/document.rs` (apply/apply_batch handling, precedence, the lock-digest recompute), `crates/crpg-edit/src/lib.rs` (re-export, no new module).
- `crates/crpg-edit/tests/record_asset.rs` (new).
- `crates/crpg-edit/AGENTS.md` (one trap), `docs/architecture/crpg-edit.md` (section "RecordAsset (T103a)").

### T103b owns
- `crates/crpg-edit/src/intent.rs` (new), `crates/crpg-edit/src/lib.rs` (`pub mod intent;` + name re-exports), `crates/crpg-edit/tests/intent.rs` (new).
- `crates/crpg-edit/AGENTS.md` (one trap), `docs/architecture/crpg-edit.md` (section "Intent command layer (T103b)").

### T103c owns
- `crates/crpg-edit/src/plan.rs` (new), `crates/crpg-edit/src/lib.rs` (`pub mod plan;` + name re-exports), `crates/crpg-edit/tests/plan.rs` (new).
- `crates/crpg-edit/AGENTS.md` (one trap), `docs/architecture/crpg-edit.md` (section "Plan codec (T103c)").

## Readings

Design decisions this contract makes; each needs approval with it.

1. **Three parts, one crate, none S-set.** The ADR names one crate (`crpg-edit`)
   for "intent, codec, RecordAsset" (`docs/adr/0038-authoring-ux.md:899`) and
   "may split: ops, codec". `RecordAsset` is split out first because it is the
   one change to the frozen `EditCommand`/`apply_batch` surface (A6), and the
   `import` op depends on it; the codec is split last because it reads only
   through the new `crpg-data` reader. Rejected: one monolithic part (a
   several-hundred-line module behind one approval hides the `EditCommand`
   change); a `crpg-data` part for the reader folded into T103 (wrong crate,
   violates one-task-one-crate).
2. **The plan codec hand-writes JSON through `crpg-data`, with no serde edge.**
   `crpg-edit` took no `serde`/`serde_json` edge (T058 Q4; `docs/architecture/crpg-edit.md:35–43`),
   and the ADR decides no new external dependency. So `Op` derives no serde;
   the codec walks `crpg_data::Json` (below) and writes with
   `crpg_data::canonical_json`. This is invariant 6, not a second parser.
   Rejected: `serde` in `crpg-edit` (new dependency the ADR already rules out).
3. **W2's public JSON reader is a `crpg-data` task, not T103.** `canonical::parse`
   is `pub(crate)` (`crates/crpg-data/src/canonical.rs:63`) and the public
   surface has no arbitrary-JSON reader — `read_document` requires a `Document`
   envelope. The ADR says T103 "stops and a `crpg-data` task adds it"
   (`:327–330`). T103c is blocked on that task, contracted separately in the
   T058a style (§ Dependency edges). Rejected: reusing `read_document` (cannot
   parse a plan, which is not a `Document`); exposing `serde_json::Value` (the
   `serde_json` edge moves to `crpg-edit`).
4. **K2 templates are not T103's.** They ship with the engine and belong to the
   "new campaign + templates" task (`crpg-cli`, templates data;
   `docs/adr/0038-authoring-ux.md:831`, `:901`). U-T103-2/-5 must run, so
   T103's tests author template-equivalent campaigns **in memory** from the
   shipped rule sources `rulesets/minimal-d6/` and `rulesets/srd-lite/`
   (`crates/crpg-data/tests/fixtures/…`, `rulesets/minimal-d6/ruleset.json`)
   using only the C5 recipes being tested (K3 for the ruleset, then world/area/
   hero/locale/locks). This keeps T103 self-contained and independent of an
   unrelated CLI task; the shipped `templates/` directory is the templates
   task's deliverable, verified by its own U-K tests. Rejected: T103 owning a
   `templates/` data part (wrong crate); T103 blocking on the templates task
   (stalls an editor-layer contract behind a CLI/data task).
5. **The `Op` value type is `crpg_data::Json`.** Op values (the `set` map,
   `set`/`add` values, `place` coordinates) are a strict integer-only JSON tree
   owned by `crpg-data` (below), so `compile` serializes them with
   `crpg_data::canonical_json` into the `value: Vec<u8>` of a `SetValue`/
   `InsertValue`. `Json` has no `Fixed` variant, so a fixed-point author value
   is either a `Text` decimal or a whole `Integer` (Reading 11). Rejected: a
   `crpg-edit`-local value enum (a second JSON representation, violates
   invariant 6); `DataValue` (no `Null`, and integer/unsigned ambiguity for
   plan integers).
6. **`OpError` gains a sixth field `edit`.** C9's floor is `{op, code, pointer,
   message, hint}` (`:296–304`), but the `edit` code must "carry a T058
   `EditError`" (`:301–302`). `message` alone loses the typed error that
   T059's `--json` output (`:339–342`) must print. The field is present iff
   `code == Edit`. Rejected: formatting the `EditError` into `message` only.
7. **`pointer` is a logical RFC 6901 pointer into the op list.** C9 says
   "points into the operation list" while C6/C7 need a field pointer
   (`:286–304`). One pointer is both: `/<op>` for an op-level failure, or
   `/<op>/<member>` and `/<op>/<member>/<field-pointer>` for a field or value
   failure. This is the same "logical location, not source offset" rule as the
   action signatures (`crates/crpg-data/AGENTS.md`, T029a). It is identical for
   a typed call and a plan op, so U-T103-1 needs no plan text to compare.
8. **A new code `no_ruleset`, and none otherwise beyond C9's floor.** The ADR's
   list is "at least" (`:299`). `create encounter` has a required `ruleset`
   (`crates/crpg-data/src/combat.rs:763–778`) and a campaign with no ruleset
   and no `rules` cannot produce one, so a distinct code is cleaner than
   overloading `unknown_ref`. No other code is added; `unknown_field` and
   `bad_value` cover the rest.
9. **The generated locale key is `<campaign-slug>.<object-slug>`** (slug
   defaulting to the kind word when absent, matching the fixture's
   `fixture.creature`; `crates/crpg-edit/tests/support/mod.rs:11–64`). It is
   written into the object's `name` field and never changes when the slug is
   later renamed (C5, `:277–278`); `rename`/`text` edit the string at that key,
   not the key. Rejected: a ULID-derived key (collides with "never changes" and
   adds no stability).
10. **Recipe placeholders are whole and valid.** `create creature`/`item` fills
    every stat the resolved ruleset declares at a whole-number placeholder per
    `StatKindWire`: `Int` → `1`, `Fixed` → `1` (raw `65536`), `Bool` → `false`,
    `Enum` → its first variant, `Tags` → `[]`, `Dice` → `"1d1"` (pin per
    `crates/crpg-data/src/combat.rs:59–90`). A campaign with no ruleset yields
    empty `stats` (valid); a recipe must add no new diagnostic beyond those its
    own required references imply (`:266–271`).
11. **Fixed-point author values are decimal text; whole integers are accepted.**
    W1's example writes `4`/`6` as JSON integers while W2 hands number literals
    to C6 "as text" and `DataValue` has no decimal form (`:316–330`, fact sheet
    `:189`). `compile` accepts a `Text` decimal or a whole `Integer` for a
    fixed-point field, formats it as decimal text, and runs `Fx16_16::from_str`
    (exact, never a float). A fraction must be `Text` (the strict parser
    rejects non-integers). This is pinned in W1, whose bytes T103 owns.

## Interface

`crates/crpg-edit/src/lib.rs` keeps `#![forbid(unsafe_code)]` and
`#![warn(missing_docs)]`, adds `pub mod intent;` and `pub mod plan;` to the
existing `command`/`document`/`error` modules, and re-exports every new public
item at the root by name (no glob re-export). All `crpg-data`/`crpg-core` types
are named by path; `crpg-edit` re-exports none of them. `CampaignDocument`,
`CommandReceipt`, `EditCommand`, `EditTarget`, `EditError` are the T058 types
(`crates/crpg-edit/src/document.rs`, `:53–83`; `:262–267`).

### T103a: `RecordAsset`

```rust
// crates/crpg-edit/src/command.rs — one variant added last to EditCommand:
    /// Record or forget a source asset, updating both locks in one command.
    RecordAsset {
        /// Campaign-relative source path (the `assets.lock` key).
        path: crpg_data::SourcePath,
        /// The record to write under `path`; `None` removes the entry.
        record: Option<crpg_data::AssetRecord>,
    },
```

`AssetRecord { hash, import }` and `AssetsLock { assets, note }` are
`crates/crpg-data/src/package.rs:82–98`; `CampaignLock.assets_lock` is the
BLAKE3 digest of the complete canonical `assets.lock` bytes (`:69–77`), computed
by `crpg_data::assets_lock_digest` (`:241`). No other public item changes.

### T103b: `intent`

```rust
// crates/crpg-edit/src/intent.rs

/// A reference to an object (C4): a handle bound earlier in the same list
/// with `as`, a kind-and-slug lookup, or a literal ULID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ref {
    /// `@name`: an object created earlier in this list with `as: "name"`.
    Handle(String),
    /// `<kind>:<slug>`: exactly one existing object of that kind and slug.
    Slug { kind: String, slug: String },
    /// A 26-character ULID.
    Id(crpg_core::Ulid),
}

/// One authored operation. Id-bearing fields are `Ref`s; `compile` resolves
/// them to ULIDs, which is what stored data always holds (C4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Create(CreateOp),
    Delete(DeleteOp),
    Rename(RenameOp),
    Set(SetOp),
    Add(AddOp),
    Remove(RemoveOp),
    Text(TextOp),
    Place(PlaceOp),
    Move(MoveOp),
    Start(StartOp),
    Connect(ConnectOp),
    On(OnOp),
    Import(ImportOp),
}

/// `create`: a new object from its kind's recipe (C5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateOp {
    /// One of the C5 kinds: `world`, `area`, `creature`, `item`, `prop`,
    /// `faction`, `dialogue`, `dialogue-line`, `dialogue-choice`,
    /// `dialogue-end`, `quest`, `quest-state`, `encounter`, `ability`,
    /// `outcome-table`, `effect`, `ruleset`.
    pub kind: String,
    /// Handle name; binds `@name` for later ops.
    pub as_: Option<String>,
    /// Renameable short name; the locale key and file path derive from it.
    pub slug: Option<String>,
    /// Display text in the default locale, under a generated key (C5).
    pub name: Option<String>,
    /// Parent: the world for an `area`, the dialogue for `dialogue-*`, the
    /// quest for `quest-state`.
    pub parent: Option<Ref>,
    /// Initial field values: object-relative pointer → value.
    pub set: std::collections::BTreeMap<String, crpg_data::Json>,
    /// `ruleset`: template-ruleset to copy (K3); `encounter`/`creature`: the
    /// ruleset whose stats the recipe enumerates (Reading 10).
    pub from: Option<String>,
    /// `encounter`: participant placements/creatures/items in order.
    pub with: Option<Vec<Ref>>,
    /// `encounter`/`creature`: explicit ruleset; omitted = the campaign's
    /// single ruleset.
    pub rules: Option<Ref>,
}

/// `delete`: removes an object; blocked while used unless `detach` (C8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteOp {
    /// The object to delete.
    pub what: Ref,
    /// Also remove referring list members and null nullable references.
    pub detach: bool,
}

/// `rename`: changes short name and/or display text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameOp {
    pub what: Ref,
    /// New slug (and document path).
    pub slug: Option<String>,
    /// New display text at the existing locale key.
    pub name: Option<String>,
}

/// `set`: sets one field. `pointer` is an object-relative JSON Pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetOp {
    pub what: Ref,
    pub pointer: String,
    pub value: crpg_data::Json,
}

/// `add`: inserts one value into a list field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddOp {
    pub what: Ref,
    pub pointer: String,
    pub value: crpg_data::Json,
}

/// `remove`: removes a list member or an optional field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveOp {
    pub what: Ref,
    pub pointer: String,
}

/// `text`: sets display text for one text field in one locale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextOp {
    pub what: Ref,
    /// Locale (`en` default).
    pub locale: Option<String>,
    /// Which key field: `name` (default) or `text_key`.
    pub field: Option<String>,
    pub value: String,
}

/// `place`: places a creature, item or prop in an area. `what` is a creature,
/// item or prop (D2), resolved to its id as `prefab`. `at` is position in
/// metres; three fixed-point author values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceOp {
    pub area: Ref,
    pub what: Ref,
    pub as_: Option<String>,
    pub slug: Option<String>,
    pub name: Option<String>,
    pub at: [crpg_data::Json; 3],
    pub rotate: Option<[crpg_data::Json; 3]>,
    pub scale: Option<[crpg_data::Json; 3]>,
}

/// `move`: moves or turns a placement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveOp {
    pub what: Ref,
    pub position: Option<[crpg_data::Json; 3]>,
    pub rotation: Option<[crpg_data::Json; 3]>,
    pub scale: Option<[crpg_data::Json; 3]>,
}

/// `start`: makes a placement the player start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartOp {
    pub what: Ref,
}

/// `connect`: links two dialogue nodes, or two quest states by a transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectOp {
    /// Source dialogue node or quest state.
    pub what: Ref,
    /// Destination node or state.
    pub to: Ref,
}

/// `on`: creates one event page (E1) as an `EventGraph`. `subject` is the
/// trigger subject (a placement, a creature/item/prop, or a tag — R6); `when`
/// is an E2 trigger name; `if_`/`do_` are conditions then actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnOp {
    pub subject: Ref,
    pub when: String,
    pub if_: Vec<String>,
    pub do_: Vec<String>,
}

/// `import`: records an imported asset (A3). `as_` becomes the `assets.lock`
/// key (`assets/<class-dir>/<as>.<ext>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportOp {
    pub file: String,
    pub as_: String,
    /// `model`, `texture`, `portrait`, `audio` or `font` (MVP: `model`, `texture`).
    pub class: String,
}

/// The compiled result: commands plus the handle map (C4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    pub commands: Vec<EditCommand>,
    pub handles: std::collections::BTreeMap<String, crpg_core::Ulid>,
}

/// The result of `apply_ops` (C2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpReceipt {
    pub receipt: CommandReceipt,
    pub handles: std::collections::BTreeMap<String, crpg_core::Ulid>,
}

/// The closed error-code set (C9). See § Errors for pointers and hints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpErrorCode {
    UnknownOp, UnknownKind, UnknownField, UnknownRef, AmbiguousRef, WrongRefKind,
    BadValue, BadUnit, HandleReused, IdsExhausted, TooLarge, Referenced,
    Protected, Edit, NoRuleset,
}

/// One operation-list failure (C9). `pointer` is a logical RFC 6901 pointer
/// into the op list (Reading 7). `edit` is present iff `code == Edit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpError {
    pub op: usize,
    pub code: OpErrorCode,
    pub pointer: String,
    pub message: String,
    pub hint: Option<String>,
    pub edit: Option<EditError>,
}

impl OpErrorCode {
    pub fn as_str(self) -> &'static str;
}
impl std::fmt::Display for OpErrorCode { /* lowercase, equals as_str */ }
impl std::fmt::Display for OpError { /* `op <n>: <code> at <pointer>: <message>` */ }
impl std::error::Error for OpError {}

/// C9's code-to-hint table: the fix-naming operation for each code (U-T103-4).
pub fn hint_for(code: OpErrorCode) -> &'static str;

/// Compiles `ops` against `doc`, drawing ids from `fresh` (C2). Pure: reads
/// only `doc` and `ops`; never generates an id (invariant 8).
pub fn compile(
    doc: &CampaignDocument,
    ops: &[Op],
    fresh: &mut dyn Iterator<Item = crpg_core::Ulid>,
) -> Result<Compiled, OpError>;

/// `compile` plus one `apply_batch` (C2). One op list is one undo entry (I7).
pub fn apply_ops(
    doc: &mut CampaignDocument,
    ops: &[Op],
    fresh: &mut dyn Iterator<Item = crpg_core::Ulid>,
) -> Result<OpReceipt, OpError>;
```

### T103c: `plan`

```rust
// crates/crpg-edit/src/plan.rs

/// The plan schema tag (W1).
pub const PLAN_SCHEMA: &str = "crpg.plan/1";

/// One `crpg.plan/1` document (W1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub schema: String,          // must equal PLAN_SCHEMA
    pub ops: Vec<Op>,
}

/// Parses plan JSON through `crpg_data::parse_json` (invariant 6, W2).
pub fn parse_plan(bytes: &[u8]) -> Result<Plan, OpError>;

/// Writes canonical plan bytes through `crpg_data::canonical_json`.
pub fn write_plan(plan: &Plan) -> Result<Vec<u8>, OpError>;
```

The `crpg-data` prerequisite (not a T103 part) adds, `T058a`-style:

```rust
// crates/crpg-data/src/canonical.rs; `pub mod canonical;` re-exports it.

/// A strict-parsed JSON value: UTF-8 text, integers only, unique keys, no floats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Json {
    Null, Bool(bool), Integer(i64), Text(String),
    Array(Vec<Json>), Object(std::collections::BTreeMap<String, Json>),
}

/// Parses arbitrary JSON with the strict integer-only parser; `canonical::parse`
/// is made public as this, and `parse` delegates to it.
pub fn parse_json(bytes: &[u8]) -> Result<Json, DataError>;
```

## Behaviour

Numbered; each has a test (§ Tests). The thirteen operations are C3
(`docs/adr/0038-authoring-ux.md:240–257`).

**RecordAsset (T103a).**
- B1. `RecordAsset { path, Some(record) }` sets `assets/assets.lock`'s `assets`
  entry at `path` to `record`, then rewrites `campaign.lock` with
  `assets_lock = crpg_data::assets_lock_digest(&new_assets_lock)`, in one
  command. `None` removes the entry and recomputes the digest. Both locks
  change in the same undo entry (A3, `:430–433`).
- B2. Precedence (T058 §5.3, invariant 2) applies: resolution, protection,
   mutation, document cap, structure, identity. `RecordAsset` is the one
   command that may write the lock documents; the generic commands stay
   `Protected`/`PathExists` on them. An edit that would leave the campaign
   structurally invalid (e.g. a missing lock) is `Rejected`, exactly like other
   commands. `undo`/`redo` restore both locks byte-exactly (invariant 3).

**Compile and apply (C1–C2).**
- B3. `compile` reads only `doc` and `ops` and never mutates `doc`; `apply_ops`
  is `compile` then one `apply_batch` of `Compiled.commands`, and returns the
  `OpReceipt` (the receipt plus every handle, C4). A failed `apply_batch` is
  `OpError { code: Edit, edit: Some(EditError) }` carrying the failing
  command's index (C9); `compile` alone never produces `Edit`.
- B4. Id order is pinned: operation order, then within an operation in authored
  field order (C2). Per op, the ids drawn from `fresh`, in this order:
  `create world` `[world]`; `area` `[area]`; `creature|item|prop|faction`
  `[object]`; `dialogue` `[dialogue, npc-line, end]`; `dialogue-line|choice|end`
  `[node]`; `quest` `[quest, started, completed]`; `quest-state` `[state]`;
  `encounter|ability|outcome-table|effect` `[object]`; `ruleset` (K3)
  `[ruleset, then one id per copied ability in template order, then per roll
  table, then per effect]`; `place` `[placement]`; `on` `[graph, then one id
  per node in authored order (conditions then actions)]`. `delete|rename|set|
  add|remove|text|move|start|connect|import` draw none. `fresh` exhausted while
  ids are still needed → `IdsExhausted`.
- B5. U-T103-3: for a fixed `fresh` sequence and a fixed `doc`, `compile` is a
  pure function (deterministic command list and handle map, in the pinned
  order). `compile` never generates an id (invariant 8).

**References (C4).**
- B6. `Ref::Handle("n")` resolves against handles bound earlier in the same
  list by `as`/`as_`; unbound → `UnknownRef`. `Ref::Slug { kind, slug }`
  resolves against the campaign index for exactly one object of that kind and
  slug; zero → `UnknownRef`, more than one → `AmbiguousRef`. `Ref::Id` is used
  as-is after the index is checked (absent → `UnknownRef`). Stored data always
  holds the ULID.
- B7. A handle may be bound once per list; a second `as` with the same name →
  `HandleReused`. `OpReceipt.handles` returns every handle's ULID.

**Operations (C3).** Every op resolves `Ref`s against `doc` and the handles
bound so far, in authored order, and emits commands into `Compiled.commands`
in the same order.

- B8. `create` (C5): scaffolds the kind's object, draws its ids (B4), applies
  `set` overrides and `name`→locale (Reading 9), and emits `CreateDocument`
  and/or `InsertValue` plus parent-membership edits. `create area` also emits
  `CreateDocument` of an empty `PlacementsDocument` and an `InsertValue` of the
  area id into the parent world's `/areas/-`. `create dialogue-line|choice|end`
  emits `InsertValue` into the dialogue's `/nodes/-`; `quest-state` into
  `/states/-`. `kind` unknown → `UnknownKind`. `ruleset` (K3) copies the
  template's ruleset, abilities, roll tables and effects with fresh ids,
  remapped internal references, a package name from the slug, and the
  template's package/version as origin (Reading 12/§ Open questions).
- B9. `delete`: resolves `what`; if it has inbound references and `detach` is
  false → `Referenced` with the users listed in the message. With `detach`,
  the same batch removes each referring list member and nulls each nullable
  reference; a required single reference (e.g. a creature as the sole
  placement `prefab`) still fails `Referenced` (C8, `:290–294`). Otherwise
  `DeleteObject`/`RemoveValue`.
- B10. `rename`: `SetValue` on `/slug`, `RenameDocument` to the slug's path,
  and a locale `SetValue` of the display text at the existing key when `name`
  is given. The locale key in `name` never changes.
- B11. `set`: resolves `what`, validates `pointer` against the object's schema
  (C7); unknown field → `UnknownField` with the closest schema field names in
  the hint; wrong type or a bad pointer → `BadValue`. On a placement (R5, D6)
  `set` writes an override at the pointer; `remove` reverts it. Emits `SetValue`.
- B12. `add`: `InsertValue` into a list field at `/-`; `remove`: `RemoveValue`
  of a list member or optional field. Both validate the pointer as B11.
- B13. `text`: resolves `what` and its key field (`name` or `text_key`), writes
  `locale/<locale>.json` `/strings/<key>` = value (a `SetValue` or `InsertValue`
  if the key is absent), and sets the object's key field to the generated key if
  unset. A missing key field → `UnknownRef`/`UnknownField`.
- B14. `place`: resolves `area` (an Area) and `what` (creature/item/prop);
  wrong kind → `WrongRefKind`. Draws the placement id, builds the `Placement`
  (slug/name from the op or the prefab, `prefab` = resolved id, transform from
  `at`/`rotate`/`scale`), and emits `PlaceInstance`. Coordinates are metres,
  parsed as fixed-point (C6).
- B15. `move`: resolves `what` (a Placement), reads its current transform from
  `doc`, applies the present `position`/`rotation`/`scale` overrides (fixed-point
  metres), and emits `MovePlacement`. At least one field must be present.
- B16. `start`: resolves `what` (a Placement), finds its owning area (the area
  whose `placements.json` contains it) and that area's world, and emits one
  `SetValue` on `campaign.json` `/entry` with the `EntryPoint` `{world, area,
  spawn}` (C3). A placement in no area, or an area in no world →
  `UnknownRef`/`AmbiguousRef`.
- B17. `connect`: resolves `what`. A `DialogueNode` `NpcLine`/`PlayerChoice`
  emits `SetValue` on `/nodes/<i>/body/next`; `Jump`/`Link` on
  `/nodes/<i>/body/target` (R3). A `QuestState` emits `InsertValue` of
  `QuestTransition { target, note: None }` into `/states/<i>/transitions/-`
  (D5's shape; before T167c it is `{condition: "", target}`). Any other kind →
  `WrongRefKind`.
- B18. `on`: resolves `subject` and emits `CreateDocument`/`InsertValue` of one
  `EventGraph` whose nodes are the conditions then the actions in authored
  order, with the trigger carrying the subject (R6). The exact trigger/subject
  wiring depends on T053 (D7's IR half); the op's fields and the one-page
  shape are pinned here, the node encoding is T053's (§ Open questions).
- B19. `import`: validates `class` (A1; unknown → `UnknownKind`), builds the
  `assets.lock` key `assets/<class-dir>/<as>.<ext>`, and emits
  `RecordAsset { path, record }` (B1). The source hash and file copy are the
  host's (A2/A4), not `crpg-edit`'s.

**Errors (C9).** § Errors pins each code's producer, pointer, message shape and
hint. `OpError` carries the code, the logical pointer (B/Reading 7), and a
hint from `hint_for` (U-T103-4). `EditError` and `crpg_data::Diagnostic` are
unchanged.

**Not operations (C10).** `validate`, `explain` and `schema` are not `Op`
variants and the `intent` module never calls them; `apply_ops` returns the
receipt's diagnostics exactly as `apply_batch` produced them.

**Invariants kept from T058.** `apply_ops` delegates to `apply_batch`, so
atomicity, precedence, exact undo bytes, redo invalidation, bounds,
caller-supplied ids, no migration, and no I/O/clock/entropy all hold
(`crates/crpg-edit/AGENTS.md:32–68`). The `intent` module has no parser, index
builder, validator, float, hash collection, OS branch or id generator of its
own.

## Errors

`OpErrorCode` closed set; `as_str` is lowercase. `<op>` is the zero-based index
`op`; pointers are logical (Reading 7).

| Code | Produced by | Pointer | Message | Hint (names an operation) |
|---|---|---|---|---|
| `unknown_op` | plan decode: `op` member names no C3 op | `/<op>` | `unknown operation "<name>"` | `use one of the thirteen operations, e.g. create` |
| `unknown_kind` | `create.kind`, `import.class` unknown | `/<op>/kind` or `/<op>/class` | `unknown <kind\|class> "<x>"` | `use create with a known kind` |
| `unknown_field` | `set`/`add`/`remove` pointer, `create.set` key, `text.field` | `/<op>/pointer` | `unknown field <pointer>` | `use set with one of: <closest field names>` |
| `unknown_ref` | a `Ref` resolves to nothing | `/<op>/<member>` | `unknown <ref> "<r>"` | `use create to make it first, then reference it` |
| `ambiguous_ref` | `<kind>:<slug>` matches >1; >1 rulesets with no `rules` | `/<op>/<member>` | `ambiguous <ref> "<r>"` | `use an @handle or a ULID` |
| `wrong_ref_kind` | a `Ref` resolves to the wrong kind | `/<op>/<member>` | `<r> is a <found>, expected <expected>` | `use <expected> here` |
| `bad_value` | a value does not fit its field's schema, or a plan field has the wrong JSON type | `/<op>/<member>` or `/<op>/set/<key>` | `bad value for <field>: <detail>` | `use set with a value of the field's type` |
| `bad_unit` | a fixed-point author value is not exactly representable | `/<op>/<member>` | `<text> is not exact in 16 bits` | `use set with <nearest-below> or <nearest-above>` |
| `handle_reused` | a handle is bound twice in one list | `/<op>/as` | `handle "@<name>" is already bound` | `use a different @name` |
| `ids_exhausted` | `fresh` ends while ids are still needed | `/<op>` | `no more caller ids` | `supply more ids to fresh` |
| `too_large` | compiled commands exceed `MAX_BATCH_COMMANDS` (1,024) | `/<op>` | `operation list compiles to <n> commands` | `split the list and apply it in smaller batches` |
| `referenced` | `delete` with inbound references and no `detach`; required single reference | `/<op>` | `still referenced by: <users>` | `use delete with detach: true` |
| `protected` | an op edits a protected member (`campaign.json` `/package`/`/engine`/`/requires`, or a lock via a non-`RecordAsset` path) | `/<op>/pointer` | `protected <pointer>` | `use a different field or record an asset` |
| `edit` | `apply_batch` returned an `EditError` | `/<op>` | `apply failed: <edit error>` | `see the command error` |
| `no_ruleset` | a recipe needs a ruleset and the campaign has none and no `rules` | `/<op>/rules` | `no ruleset in the campaign` | `use create ruleset from a template, or pass rules` |

`hint_for` returns the hint column's fixed part; instance hints (closest field
names, nearest fixed values, referrer lists) are built by `compile` from the
schema (D1) and `Fx16_16` integer arithmetic (never a float). `message` never
prints caller value bytes (the T058 convention).

## Tests

Named cases; each has a control and a "fails if". The manager may assign blind
writers for `tests/*_contract.rs` copies from this section.

**T103a — `crates/crpg-edit/tests/record_asset.rs`**
- `record_asset_writes_both_locks`: `RecordAsset { path: assets/models/goblin.glb, record: Some(hash, import) }` → `assets.lock` gains the entry, `campaign.lock.assets_lock` equals `assets_lock_digest` of the new lock, both in one `changes` set and one undo entry. Control: `None` removes it and recomputes. Fails if the digest is stale or the two locks are not one undo entry.
- `record_asset_is_atomic_and_undoable`: a `RecordAsset` that leaves the campaign structurally invalid → `Rejected` and nothing changes; `undo`/`redo` restore both locks byte-exactly (invariants 1, 3).
- `generic_commands_stay_protected`: `SetValue` on `assets/assets.lock` and a `CreateDocument` of a lock kind remain `Protected`/`PathExists` (the T058 test still passes unchanged).

**T103b — `crates/crpg-edit/tests/intent.rs`** (fixture `id(1..=5)`, `fresh` = `id(10..)`).
- `compile_is_pure_and_ordered`: `create` of a creature, an item, then `place`
  with `@` handles; assert the drawn ids are `id(10)`, `id(11)`, `id(12)` in
  exactly that order and the handle map is `{goblin: id(10), sword: id(11), spot: id(12)}`. Fails if order or map differs (B4, U-T103-3).
- `references_resolve_handle_slug_and_id`: `@name`, `area:start` (resolves to
  `id(3)`), and a literal ULID each resolve; unbound `@x` → `UnknownRef`;
  a duplicated slug → `AmbiguousRef`; `area:start` in a `what` field →
  `WrongRefKind` (B6).
- `handle_reused_is_refused`: two `create`s with `as: "x"` → `HandleReused` (B7).
- `create_creature_scaffolds_stats`: with a one-ruleset campaign, `create
  creature` produces a `Creature` whose `stats` holds every declared stat at
  Reading 10's placeholder and whose `name` is `<slug>.<creature>` with the
  text in `locale/en.json`; applying it adds no new diagnostic beyond the
  creature's own required references (B8, C5).
- `create_area_makes_placements_and_links_world`: `create area` under `@world`
  emits the area document, an empty `placements.json`, and the area id appended
  to the world's `/areas` (B8).
- `create_dialogue_and_quest_shapes`: `create dialogue` yields entry NPC line +
  `End` (ids `[d, npc, end]`); `create quest` yields `Started` (entry,
  non-terminal) + `Completed` (terminal) (B8).
- `delete_referenced_and_detach`: deleting the creature `id(4)` (referenced by
  placement `id(5)`) without `detach` → `Referenced` listing the placement;
  with `detach: true` → the placement's `prefab` is removed/nullable in the same
  batch; a required single reference still → `Referenced` (B9, C8).
- `set_add_remove_validate_pointers`: `set /stats/might` to a whole integer
  succeeds; `/stats/nosuch` → `UnknownField` with `stats/might`-style hints;
  a wrong-type value → `BadValue`; `add /tags/-`, `remove /tags/0` (B11, B12, C7).
- `placement_set_and_remove_write_overrides`: on placement `id(5)`, `set
  /stats/health` writes a `Placement.overrides` entry and `remove /stats/health`
  reverts it (B11, R5; requires T167d).
- `fixed_point_is_exact`: `set /stats/might` to `"6"` (text) and `6` (integer)
  both store `393216`; `"1.5"` stores exactly; `"0.1"` → `BadUnit` with the two
  nearest exact values in the hint (B11, C6, Reading 11).
- `move_and_start`: `move` with `position` updates only position; `start` emits
  one `SetValue` on `/entry` naming world `id(2)`, area `id(3)`, spawn `id(5)`
  (B15, B16).
- `connect_dialogue_and_quest`: `connect` two dialogue nodes sets `next`;
  `connect` two quest states inserts a `QuestTransition` (B17).
- `import_emits_record_asset`: `import { file, as, class: "model" }` → one
  `RecordAsset` whose path is `assets/models/<as>.<ext>` (B19).
- `apply_ops_is_one_undo_entry`: a multi-op list applies as one `apply_batch`
  and one undo entry; `undo` reverts all of it (B3, I7).
- `every_error_code_is_producible`: a test per code in § Errors (U-T103-4);
  `ids_exhausted` from an exhausted `fresh`, `too_large` from >1,024 compiled
  commands, `edit` from a `RecordAsset`/command that `apply_batch` refuses.
- `hints_name_a_fixing_operation`: for each produced code, the hint names an
  operation (U-T103-4).
- `no_hash_or_float_or_io`: `crates/crpg-edit/src/intent.rs` passes the § What
  must not change grep; `CampaignDocument` stays `Send + Sync`.

**T103c — `crates/crpg-edit/tests/plan.rs`**
- `plan_round_trips`: `write_plan` then `parse_plan` of a plan with every op
  type yields the same `Plan` and equal canonical bytes.
- `unknown_op_and_bad_type`: `{"op":"frobnicate"}` → `UnknownOp` at `/0`;
  `{"op":"set","what":4}` → `BadValue` at `/0/what`.
- `u_t103_1_equality` (U-T103-1): for each C3 operation, build it once as a
  typed `Op` and once as a `crpg.plan/1` JSON string; `parse_plan` the string,
  then `apply_ops` both against equal fresh copies of the fixture and assert
  equal `OpReceipt`s (equal `receipt` and `handles`) and equal `canonical_files()`.
- `u_t103_2_recipes_add_no_diagnostic` (U-T103-2): author two template-equivalent
  campaigns in memory (Reading 4), one from `rulesets/minimal-d6/` and one from
  `rulesets/srd-lite/` via K3 + C5; apply every C5 recipe to each and assert no
  **new** diagnostic appears beyond those the recipe's own required references
  imply (compare against the recipe's expected reference set).
- `u_t103_5_starter_d6_validates_and_plays` (U-T103-5): an F3–F6 plan (two
  creatures, placements, a dialogue with a quest-starting choice, a quest, a
  page completing it) for the `starter-d6`-equivalent campaign `validate()`s to
  `[]` and loads through `crpg_data::load_campaign` with a player start (play
  itself is T053/T059; assert loadable + clean + entry present).

## What must not change

- Every T058 public item, `Display` string, precedence step and history/save
  rule except the `RecordAsset` addition; the existing five suites
  (`commands`, `history`, `save`, `command_sequences`, `mvp_authoring`) pass
  unchanged. `EditCommand` gains exactly one variant; `EditError`/`EditLimit`
  are untouched.
- `crpg-data`, `crpg-core`, `crpg-rules`, `crpg-cli`, `crpg-godot`,
  `crpg-server`, `crpg-sim`, `crpg-ai`, `crpg-net`, `crpg-testkit`,
  `crpg-contracts`, `rust-toolchain.toml`, `schemas/`, fixtures, `rulesets/**`,
  `campaigns/**`, `Cargo.lock`'s dependency rows other than none. If one of
  them fails, stop and report.
- No `HashMap`/`HashSet`, no `f32`/`f64`, no clock/thread/env/randomness, no
  `unsafe` (outside the crate root's `#![forbid(unsafe_code)]` line), no
  `serde`/`serde_json`/`thiserror` edge. `rg -n "HashMap|HashSet|f32|f64|SystemTime|Instant|std::time|std::thread|std::fs|std::env|rand::|thread_rng|serde_json|serde|semver" crates/crpg-edit/src/intent.rs crates/crpg-edit/src/plan.rs` prints nothing.

## Dependency edges

None new, inside the crate or in `Cargo.lock`. `crpg-edit` keeps its approved
normal edges `crpg-core`, `crpg-data`, `crpg-rules` and dev `proptest`
(`crates/crpg-edit/Cargo.toml:7–13`; `tools/lint/deps.py:61`). `Json`/`parse_json`
arrive through the existing `crpg-data` edge, so no `serde`/`serde_json` edge is
taken in `crpg-edit`. The `crpg-data` prerequisite (below) needs its own task
file, H-contract approval and a dependency audit; it changes `crpg-data` only.

## Out of scope

- `crpgc apply`, the `EditCommand` JSON wire format, `help`, `schema` stems and
  all file I/O (T059, W3–W6; T058 Q4).
- The GUI, the bridge, custom panels, sidecars and any editor UI (T060–T068).
- The trigger subject's IR shape, the "set quest state" action and the event
  interpreter (T053); typed overrides' data shape and migration (T167d).
- `crpgc new campaign` and the shipped `templates/` directory (K1–K2, U-K).
- Lock refresh, packaging, hashing or signing beyond the `RecordAsset` digest
  recompute; the asset source read, check and copy (A2/A4, the host).

## Open questions

1. **The `crpg-data` reader task's number and approval.** The `Json`/`parse_json`
   signature above is the floor; it needs its own task file and H-contract like
   T058a. *Recommendation:* file it as a small `crpg-data` task (name T103-data
   or fold into a T167 addendum) and merge before T103c. No schema, fixture or
   golden changes.
2. **How much of `on` T103 pins now.** `Trigger` carries no subject today and
   T053 owns the IR half (R6/D7). *Recommendation:* T103 pins the op fields and
   the one-page-per-op shape (B18), and T053 pins the exact node/subject
   encoding; T103's `on` test asserts the page is one `EventGraph` with the
   authored node order and is gated on T053.
3. **K3's "origin" field.** `Ruleset` has no origin field and T167 adds none
   (`crates/crpg-data/src/combat.rs:368–394`). *Recommendation:* K3 records the
   template package/version in the copied ruleset's `_note` or `package` until
   T110 adds a real field; T103 must not invent a schema field here.
4. **`edit` carrying the `EditError`.** The sixth field extends C9's five-field
   floor. *Recommendation:* approve (Reading 6); a `message` string cannot drive
   T059's typed `--json` output.
5. **The fixed-point plan form.** W1's integers and W2's "as text" conflict.
   *Recommendation:* approve Reading 11 (strings for fractions, integers
   accepted as whole), and pin W1's bytes accordingly.
6. **Recipe placeholder values.** *Recommendation:* approve Reading 10's table;
   it is a stable, valid scaffold with no float and no diagnostic.

## Agent log

- 2026-12-01 (UTC) · opencode-go/deepseek-v4-pro + T103-draft-a · Drafted the blind T103 contract: a three-part non-S-set split of `crpg-edit` (RecordAsset, intent, plan codec) over a `crpg-data` JSON-reader prerequisite, with exact `Op`/`Compiled`/`OpReceipt`/`OpError` signatures, the closed error-code set with pointers and hints, and the two gap decisions (reader is a `crpg-data` task, K2 templates are not T103's), so the architect and the user can adjudicate it against the fact sheet.
