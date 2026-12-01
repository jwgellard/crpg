# T103 — the `intent` command layer in `crpg-edit` (ADR-0038 §C, A6)

Status: **Contract draft — awaiting user approval (H-contract).** Nothing
here is approved until the user says so. Written blind from
`tasks/T103-facts.md`; every fact relied on was re-checked against the cited
line. `tasks/T167.md:3–5` is itself a draft awaiting approval; T103 is
**blocked on T167 merged** (§Dependency edges), the way T058 was blocked on
T058a (`tasks/T058.md:981`).

## Task

Build the `intent` module in `crpg-edit`: an ordered list of authoring
operations (`Op`, thirteen per `docs/adr/0038-authoring-ux.md:240–257`)
compiles to `EditCommand`s and applies with one `apply_batch`
(`docs/adr/0038-authoring-ux.md:225–228`), plus the one `EditCommand`
addition `RecordAsset` (`docs/adr/0038-authoring-ux.md:443–447`). `compile`
is pure (`docs/adr/0038-authoring-ux.md:230–238`); `apply_ops` is compile
plus `apply_batch`. References (`@name`, `<kind>:<slug>`, ULID),
recipes, author units, pointers, blocked-while-used delete, the closed
error set and its hints follow §C item by item. This task pins exact Rust
names, per-operation fields and command shapes, the fresh-id draw order,
the closed `OpCode` set with pointers and fix hints, and which gaps belong
to other tasks.

## Parts

One crate (`crpg-edit`), three sequential parts. None is S-set
(`docs/IMPLEMENTATION_PLAN.md:86–98` serializes schema/migration touches;
no part here changes a schema, a migration, or `schemas/`): `RecordAsset`
is an `EditCommand` variant in `crpg-edit`, not a document shape.

| Part | Scope | Owns (full paths) | Goldens | S-set |
|---|---|---|---|---|
| T103a | Types, refs, units, errors, compile core | `crates/crpg-edit/src/intent.rs` (`Op`, `Ref`, `OpCode`, `OpError`, `Compiled`, `OpReceipt`, `compile`, C4 resolution, C6/C7 checks, hint table); `crates/crpg-edit/src/lib.rs` (`pub mod intent`, re-exports); `crates/crpg-edit/tests/intent_errors.rs` (new) | none | no |
| T103b | Seven object ops + recipes + delete rule | `crates/crpg-edit/src/intent.rs` (`create`, `delete`, `rename`, `set`, `add`, `remove`, `text`, C5 recipes, C8 detach); `crates/crpg-edit/tests/intent_recipes.rs` (new) | none | no |
| T103c | Six world ops + `RecordAsset` + apply + parity | `crates/crpg-edit/src/intent.rs` (`place`, `move`, `start`, `connect`, `on`, `import`, `apply_ops`, op-name table); `crates/crpg-edit/src/command.rs` (`RecordAsset` variant only); `crates/crpg-edit/tests/intent_ops.rs`, `crates/crpg-edit/tests/intent_parity.rs`, `crates/crpg-edit/tests/intent_templates.rs` (new); `crates/crpg-edit/AGENTS.md` + `docs/architecture/crpg-edit.md` (one section each: the ten-variant command, the module, the traps) | none | no |

Order: a → b → c. Part a is implementable before T167 merges (pure
resolution, units, errors against T058-era shapes); parts b and c need
T167 merged (post-T167 `crpg-data`: `Prop`, `crpg.quest/2` without
`condition`, typed overrides, D1 keywords). Each part carries its tests;
the branch is green only after c.

## Readings

1. **Three parts, not one.** A single part would land ~1,400 lines of
   semantics plus tests at once. Rejected: one part (unreviewable) and
   thirteen per-op parts (each is 30–80 lines; the overhead exceeds the
   content). The split follows the dependency seam: resolution/units/errors
   underpin everything, object ops need recipes, world ops need the
   aggregate/IR shapes.
2. **`Op` is a Rust enum, not a stringly map.** Rejected: `Op { op: String,
   fields: Map }` (defers every typo to runtime, makes U-T103-4 uncountable,
   and leaks the wire format into the crate T058 kept out per
   `tasks/T058.md:983`). The enum makes the thirteen operations exhaustive
   at compile time; W1 field names are pinned by a `pub OP_NAMES` table and
   a `check_op_name` entry the T059 codec reuses (Reading 6).
3. **`Ref` is a three-variant enum.** `Ref::Handle(String)` (`@name`),
   `Ref::KindSlug { kind: String, slug: String }` (`<kind>:<slug>`),
   `Ref::Id(Ulid)` (26-char ULID text parsed at construction;
   `crates/crpg-edit/src/command.rs:3–11` addressing stays ULID-based).
   Rejected: raw strings resolved ad hoc per op (duplicates C4's
   `unknown_ref`/`ambiguous_ref`/`handle_reused` logic thirteen times).
4. **Fresh ids draw in operation order, then authored field order
   (C2).** Pinned per op in §Behaviour (e.g. `create quest`: quest id,
   then state ids in authored order). Rejected: drawing all ids up front
   per operation count (breaks C2's "within an operation in authored field
   order", `docs/adr/0038-authoring-ux.md:230–238`, and U-T103-3
   reproducibility).
5. **`start` compiles to three `SetValue`s** on `campaign.json`
   `/entry/world`, `/entry/area`, `/entry/spawn` (field order), not one
   whole-`/entry` write. Rejected: single-object `SetValue` (clobbers a
   sibling member set earlier in the same batch; three members also match
   "SetValue of all three `entry` members",
   `docs/adr/0038-authoring-ux.md:243–257`).
6. **`unknown_op` lives in the closed set but is produced by
   `check_op_name`, not `compile`.** A typed `Op` cannot name an unknown
   operation, so `compile` can never emit it; the W1 decoder (T059) needs
   the code pinned with its pointer and hint. Rejected: dropping it from
   T103's set (then the C9 list,
   `docs/adr/0038-authoring-ux.md:296–304`, is not closed in one place) and
   testing it via JSON (no parser lives in `crpg-edit`:
   `crates/crpg-edit/AGENTS.md:52–56`; the reader gap belongs to
   `crpg-data`, §Open questions Q1).
7. **Placement `set`/`remove` with an override meaning needs T167d.**
   Until `crpg.placements/2` lands, `Placement.overrides` is the untyped
   map (`tasks/T103-facts.md` §7; `crates/crpg-data/src/document.rs:317`
   region) and T103 cannot type-check an override. Rejected: inventing a
   shadow override schema in `crpg-edit` (a second implementation of
   structural truth, against `crates/crpg-edit/AGENTS.md:52–56`). T103
   compiles against post-T167 shapes only; see §Dependency edges.
8. **Quest recipes and `connect` assume R4/D5 (no `condition`).**
   `crates/crpg-data/src/document.rs:277–283` still carries
   `condition: String` until T167c. Rejected: compiling transitions with a
   condition field (writes a shape T167c migrates away; the R4 contract,
   `docs/adr/0038-authoring-ux.md:724–733`, says a move carries none).
9. **`import` records; the host copies.** `RecordAsset` writes both locks in
   one command (A3, `docs/adr/0038-authoring-ux.md:430–433`); the file copy
   into `assets/<class-dir>/` and the source BLAKE3 are the host's
   (A4, `docs/adr/0038-authoring-ux.md:435–437`), because `crpg-edit` is
   I/O-free (`crates/crpg-edit/AGENTS.md:62–68`). Rejected: hashing or
   copying inside `intent` (needs I/O and clock; untestable headlessly).
   `class` is validated against the five A1 words
   (`docs/adr/0038-authoring-ux.md:415–417`) with MVP `model`/`texture`
   noted; unknown class is `bad_value`.
10. **K3 `from` copies by reference to template bytes the host supplies.**
    `intent` takes the template's already-loaded documents as an argument
    (`template: Option<&LoadedCampaign>` on `create ruleset`), remaps every
    id from `fresh`, and records origin package/version into the copy's
    `_note`-adjacent origin field T110/T167 defines. Rejected: `intent`
    loading `rulesets/` itself (I/O below the library line) and recording
    origin nowhere (K3, `docs/adr/0038-authoring-ux.md:365–371`, requires
    package and version recorded).
11. **No locale recipe, but `create` with `name` requires a locale
    document.** C5 has no `locale` recipe
    (`docs/adr/0038-authoring-ux.md:266–278`); the key write targets the
    campaign's existing `locale/<default>.json`. Absent locale document is
    `referenced` with hint naming `create` of the owning kind after adding
    a locale. Rejected: auto-creating a locale document (invents layout
    policy T103 does not own).
12. **Pointers stay object-relative; two pointers in `OpError`.**
    `OpError.pointer` points into the op list per C9
    (`docs/adr/0038-authoring-ux.md:296–304`); a field error additionally
    carries the field pointer in `message` and the hint names the `set`
    field spelling. Rejected: a second structured field (departs from the
    pinned `{ op, code, pointer, message, hint }` shape).

## Interface

`crates/crpg-edit/src/lib.rs` gains `pub mod intent;` beside
`crates/crpg-edit/src/lib.rs:8–11` and re-exports every public item below
by name (no glob), matching `crates/crpg-edit/src/lib.rs:13–18`. The
module keeps `#![forbid(unsafe_code)]` via the crate root. Ordered
collections only (`BTreeMap`, `Vec`); no `HashMap`/`HashSet`, no float,
no I/O, no clock, no entropy. All `crpg-data`/`crpg-core` types are named
by path.

```rust
/// One authoring operation (C3). Field order below is the fresh-id draw
/// order within the operation (C2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Create { kind: String, slug: String, name: Option<String>, r#as: Option<String>,
             parent: Option<Ref>, from: Option<String>, with: Vec<Ref>,
             set: BTreeMap<String, String> },
    Delete { target: Ref, detach: bool },
    Rename { target: Ref, slug: Option<String>, name: Option<String> },
    Set { target: Ref, field: String, value: String },
    Add { target: Ref, field: String, value: String, index: Option<u64> },
    Remove { target: Ref, field: String, index: Option<u64> },
    Text { target: Ref, key: Option<String>, locale: String, value: String },
    Place { area: Ref, what: Ref, r#as: Option<String>,
            at: [String; 3], facing: Option<[String; 3]> },
    Move { target: Ref, at: Option<[String; 3]>, facing: Option<[String; 3]> },
    Start { placement: Ref },
    Connect { from: Ref, to: Ref },
    On { area: Ref, trigger: String, subject: Option<Ref>, name: Option<String>,
         r#as: Option<String>, when: Vec<String>, then: Vec<String> },
    Import { file: String, r#as: String, class: String },
}

/// A reference to an object (C4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ref {
    /// `@name`: bound earlier in the same list with `as: "name"`.
    Handle(String),
    /// `<kind>:<slug>`: exactly one existing object of that kind.
    KindSlug { kind: String, slug: String },
    /// A 26-character ULID.
    Id(crpg_core::Ulid),
}

/// Closed C9 code set. `Display` is the lowercase code word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpCode {
    UnknownOp, UnknownKind, UnknownField, UnknownRef, AmbiguousRef,
    WrongRefKind, BadValue, BadUnit, HandleReused, IdsExhausted,
    TooLarge, Referenced, Protected, Edit,
}

/// One compile/apply failure (C9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpError {
    /// Zero-based position of the operation in its list.
    pub op: usize,
    /// The closed code.
    pub code: OpCode,
    /// JSON Pointer into the operation list (e.g. `/ops/2/field`).
    pub pointer: String,
    /// Lowercase message; never prints caller value bytes.
    pub message: String,
    /// Always present: names the operation that fixes it.
    pub hint: Option<String>,
}

/// Successful compile: commands plus the handle map (C2, C4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    pub commands: Vec<crate::command::EditCommand>,
    pub handles: BTreeMap<String, Ulid>,
}

/// Successful apply: receipt plus every handle's ULID (C2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpReceipt {
    pub receipt: crate::document::CommandReceipt,
    pub handles: BTreeMap<String, Ulid>,
}

/// Pure compile: reads only `doc` and `ops` (C2).
pub fn compile(doc: &crate::document::CampaignDocument, ops: &[Op],
              fresh: &mut dyn Iterator<Item = crpg_core::Ulid>)
              -> Result<Compiled, OpError>;

/// Compile plus one `apply_batch` (C2).
pub fn apply_ops(doc: &mut crate::document::CampaignDocument, ops: &[Op],
                fresh: &mut dyn Iterator<Item = crpg_core::Ulid>)
                -> Result<OpReceipt, OpError>;

/// The thirteen W1 operation names, in C3 table order.
pub const OP_NAMES: [&str; 13] = ["create", "delete", "rename", "set", "add",
    "remove", "text", "place", "move", "start", "connect", "on", "import"];

/// Name check the T059 codec reuses; unknown name yields `UnknownOp`.
pub fn check_op_name(name: &str, op: usize) -> Result<(), OpError>;
```

`crates/crpg-edit/src/command.rs:14–82` gains exactly one variant (A6,
`docs/adr/0038-authoring-ux.md:443–447`), where `None` forgets:

```rust
/// Record an imported asset in both locks atomically (T103 only).
RecordAsset { path: crpg_data::SourcePath, record: Option<crpg_data::AssetRecord> },
```
(`AssetRecord` is `crates/crpg-data/src/package.rs:82–98`.)

## Behaviour

B1. `apply_ops(doc, ops, fresh)` equals `compile` then one `apply_batch`
of the compiled commands: one undo entry, one receipt, `revision() + 1`
on success. A compile failure applies nothing (T058 atomicity,
`crates/crpg-edit/AGENTS.md:32–39`, holds: no `apply_batch` runs).
B2. `compile` reads only `doc` and `ops`; it never generates an id
(invariant 8, `crates/crpg-edit/AGENTS.md:60–61`). Fresh ids pull in
operation order, then authored field order (§Interface documents each
op's order). An exhausted `fresh` at any draw is `IdsExhausted`.
B3. `create` scaffolds per kind (C5,
`docs/adr/0038-authoring-ux.md:266–278`): `world` (root document);
`area` (`area.json` + `placements.json` + parent world's `areas`
`InsertValue`); `creature` (every stat the campaign's rules declare,
each at its whole-number placeholder per stat kind); `item`; `faction`;
`dialogue` (entry NPC line + end node); `dialogue-line` /
`dialogue-choice` / `dialogue-end` (`InsertValue` at the parent
dialogue's `/nodes/-`); `quest` (states Started non-terminal +
Completed terminal, entry the first); `quest-state` (`InsertValue` at
the quest's `/states/-`); `encounter` (participants from `with`, rules
from the campaign's one ruleset or `UnknownRef` when absent);
`ability`; `outcome-table`; `effect`; `ruleset` (K3 copy with remapped
ids, §Reading 10). Unknown `kind` is `UnknownKind`. Compiles to
`CreateDocument` and/or `InsertValue` plus locale and parent-membership
edits. Draw order: object id, then child ids in recipe order (states,
nodes).
B4. `delete` resolves `target`, then fails `Referenced` listing the
users unless `detach: true` (C8,
`docs/adr/0038-authoring-ux.md:290–294`). With `detach`, the same batch
also removes each referring list member (`RemoveValue`) and nulls each
nullable reference (`Area.ambience`, `Creature.faction`,
`crates/crpg-data/src/document.rs:81–101` and `:106–129`) with
`SetValue` null; a required single reference still fails `Referenced`.
Compiles to `DeleteObject`/`RemoveValue` plus detach edits.
B5. `rename` compiles to `SetValue` on `/slug`, `RenameDocument` to the
slug's path, and locale `SetValue` when `name` is present; absent
`slug` keeps the file where it is. A `name` writes the default-locale
table under the object's existing key, never minting a new key
(`docs/adr/0038-authoring-ux.md:277–278`).
B6. `set` compiles to one `SetValue` at the object-relative pointer
(`EditTarget::Object`, `crates/crpg-edit/src/command.rs:35–44`). On a
placement the pointer must name a prefab field and the value is checked
against that field's schema (R5,
`docs/adr/0038-authoring-ux.md:759–771`); it writes a typed override.
Fixed-point fields take decimal text via `Fx16_16::from_str`
(`crates/crpg-core/src/fixed.rs:295–337`); inexact is `BadUnit` with
the two nearest exact values as hint (C6,
`docs/adr/0038-authoring-ux.md:280–284`).
B7. `add` compiles to `InsertValue` (`-` or `0..=len` from `index`;
absent `index` appends). `remove` compiles to `RemoveValue` (member or
indexed element; on a placement it reverts an override, R5). Unknown
list/member is `UnknownField` with the closest schema names as hint.
B8. `text` sets display text for one locale: locale `SetValue` (key
present) or `InsertValue` (key absent), plus the key-field `SetValue`
when `key` is given and unset. No C5 `locale` recipe exists, so a
missing locale document is `Referenced` (hint names adding the locale
table), per §Reading 11.
B9. `place` compiles to `PlaceInstance` with a fresh placement id drawn
after resolving `area` then `what`. `area` of wrong kind is
`WrongRefKind` (expected `Area`); `what` must be a creature, item or
prop (C3 via `docs/adr/0038-authoring-ux.md:243–257`; `ObjectKind` gains
`Prop` in T167, `crates/crpg-data/src/loader.rs:10–32`). Positions are
decimal metres parsed per B6.
B10. `move` compiles to `MovePlacement` with the new `Transform`; absent
`at` keeps position, absent `facing` keeps rotation. Target of wrong
kind is `WrongRefKind` (expected `Placement`).
B11. `start` resolves `placement`, reads its area, then compiles to three
`SetValue`s on `campaign.json` `/entry/world`, `/entry/area`,
`/entry/spawn` in that order (§Reading 5).
B12. `connect` links dialogue nodes or quest states: node `next`
(`SetValue`), or quest `transitions` (`InsertValue` of a
condition-less `QuestTransition`, R4
`docs/adr/0038-authoring-ux.md:724–733`). A move both endpoints fix
that `Quest::allows_move` (T167c) denies is `BadValue` at compile time;
anything else disallowed is runtime/T053 business.
B13. `on` creates one E1 event page
(`docs/adr/0038-authoring-ux.md:378–396`): `CreateDocument` (new graph
document) or `InsertValue` (into the area's graphs aggregate) of one
`EventGraph` whose nodes are trigger, then `when` checks, then `then`
actions in authored order. Trigger words are the IR variants
(`crates/crpg-data/src/ir.rs:44–65`); unknown trigger is `BadValue`.
Subject follows R6 (`docs/adr/0038-authoring-ux.md:773–783`):
placement, kind member, or tag word. Draw order: graph id, then node
ids in page order.
B14. `import` validates `class` against the five A1 words
(`docs/adr/0038-authoring-ux.md:415–417`) and compiles to exactly one
`RecordAsset { path, record: Some(..) }` writing the `assets.lock`
entry and the matching `campaign.lock` digest in the same step (A3,
`docs/adr/0038-authoring-ux.md:430–433`). Forgetting is `delete` under
C8/A5 (`docs/adr/0038-authoring-ux.md:439–441`).
B15. References (C4, `docs/adr/0038-authoring-ux.md:259–264`): `@name`
binds once per list (`as:` on `create`/`place`/`on`); rebinding is
`HandleReused`. `<kind>:<slug>` with zero matches is `UnknownRef`, with
more than one is `AmbiguousRef` (kind words are `explain_object`'s
spelling). Stored references always hold the ULID. Resolution sees
objects created earlier in the same list (pending command outputs), not
only `doc`. The receipt returns every handle's ULID.
B16. Errors are the closed fourteen-code set (§Interface); `pointer`
points into the op list (`/ops/<i>` plus `/<member>`); `hint` is always
present and names the operation that fixes the failure. `Edit` carries
the failing command's post-compile index and the T058 `Display` text
(`crates/crpg-edit/src/error.rs:28–125`); only `apply_ops` produces it,
never `compile`. Diagnostic hints come from the code-to-hint table in
`intent` (C9, `docs/adr/0038-authoring-ux.md:296–304`).
B17. Protection and caps are unchanged from T058: lock documents and
manifest `package`/`engine`/`requires` refuse as `Protected`
(`crates/crpg-edit/src/document.rs:35–40`); `RecordAsset` is the sole
lock-writing path. Batch/pointer/value/document/history caps are
T058's (`crates/crpg-edit/src/document.rs:23–33`); more than
`MAX_BATCH_COMMANDS` compiled commands is `TooLarge`.
B18. Determinism (U-T103-3,
`docs/adr/0038-authoring-ux.md:631–632`): for a fixed `fresh` sequence,
`compile` output is byte-identical across runs; ids pull in B2's order.
No `HashMap`/`HashSet`, float, clock, entropy, thread, env or OS branch
(`crates/crpg-edit/AGENTS.md:62–68`).
B19. GUI parity (U-T103-1,
`docs/adr/0038-authoring-ux.md:628–630`; R1–R2, `:694–711`): the typed
call and the `crpg.plan/1` op for each C3 operation yield equal
`OpReceipt`s and equal canonical files. Custom panels write only C
operations. No capability exists only in the GUI.
B20. Editor-only data is never written: no op touches `.editor/` sidecars
(R7, `docs/adr/0038-authoring-ux.md:785–794`); node positions and panel
layouts are out of scope.
B21. What `intent` never does: no `validate`/`explain`/`schema` operation
(C10, `docs/adr/0038-authoring-ux.md:306–307`); no migration or retag
(T058 §5.5, `tasks/T058.md:477–484`); semantic findings never block
(`crates/crpg-edit/AGENTS.md:52–58`); no wire format, ID generation,
file writes, or GUI (T059/bridge own them,
`docs/architecture/crpg-edit.md:33–48`).

## Errors

The closed set is `OpCode` (§Interface, fourteen codes; `Display` is the
lowercase word). Every `OpError.hint` is `Some` and names the fixing
operation (U-T103-4, `docs/adr/0038-authoring-ux.md:633–634`).

| Code | Pointer | Message | Hint names |
|---|---|---|---|
| `unknown_op` | `/ops/<i>/op` | names the bad op word | `help` (T059 lists `OP_NAMES`) |
| `unknown_kind` | `/ops/<i>/kind` | names the bad kind | `create` with a C5 kind |
| `unknown_field` | `/ops/<i>` | field pointer + closest schema names | `set` with a listed field |
| `unknown_ref` | `/ops/<i>/<member>` | names the unmatched ref | `create` the object first |
| `ambiguous_ref` | `/ops/<i>/<member>` | names the kind:slug and match count | `rename` one slug, or use `@name`/ULID |
| `wrong_ref_kind` | `/ops/<i>/<member>` | expected vs found kind | `place`/`move` with the right subject |
| `bad_value` | `/ops/<i>/<member>` | field pointer + reason | `set` with a conforming value |
| `bad_unit` | `/ops/<i>/<member>` | field pointer + two nearest exact values | `set` with either exact value |
| `handle_reused` | `/ops/<i>/as` | names the handle | `rename` the second `as` |
| `ids_exhausted` | `/ops/<i>` | draw position | shorter list or longer `fresh` |
| `too_large` | `/ops/<i>` | compiled count vs `MAX_BATCH_COMMANDS` | split with `apply_ops` twice |
| `referenced` | `/ops/<i>` | lists users (C8) | `delete` with `detach: true` |
| `protected` | `/ops/<i>` | names the lock/member | `import` for locks; no op edits them |
| `edit` | `/ops/<i>` | command index + T058 `Display` | the op compiling that command |

`EditError` and `crpg_data::Diagnostic` are unchanged (C9,
`docs/adr/0038-authoring-ux.md:303–304`).

## Tests

Conventions: `id(n) = Ulid::from_u128(n)`
(`crates/crpg-edit/tests/support/mod.rs:95–97`); the fixture is
`one_area_one_creature` (campaign `id(1)`, world `id(2)`, area `id(3)`,
creature `id(4)`, spawn placement `id(5)`,
`crates/crpg-edit/tests/support/mod.rs:11–64`). `fresh(n..)` yields
`id(n)`, `id(n+1)`, … Every failure test also asserts the document is
unchanged (B1 atomicity). "Fails if" names the compiled-without-guard
result the test would wrongly accept.

`tests/intent_errors.rs` (part a):
- T1 `unknown_kind_is_refused`: control `create` kind `creature`
succeeds; `create` kind `dragon` → `Err` `{ op: 0, code: UnknownKind,
pointer: "/ops/0/kind", hint: Some(.."create"..) }`. Fails if the recipe
table defaults instead of refusing.
- T2 `handle_reused_is_refused`: two `create`s with `as: "g"` → second
fails `{ op: 1, code: HandleReused, pointer: "/ops/1/as" }`. Fails if the
map silently overwrites (receipt would return the second ULID).
- T3 `unknown_and_ambiguous_refs`: `set` on `creature:nosuch` →
`UnknownRef`; after creating a second creature with slug `creature`,
`set` on `creature:creature` → `AmbiguousRef` with count 2. Fails if
resolution picks first match.
- T4 `ids_exhausted_points_at_draw`: `create quest` (3 draws: quest +
2 states) with `fresh = [id(100), id(101)].into_iter()` → `Err
{ op: 0, code: IdsExhausted }` and unchanged doc. Fails if ids come from
any other source.
- T5 `too_large_counts_compiled_commands`: 1,025 locale `set`s compile to
1,025 commands → `TooLarge` naming `MAX_BATCH_COMMANDS` (1,024,
`crates/crpg-edit/src/document.rs:23–33`). Fails if the cap is checked
pre-expansion (a 600-op list compiling to 1,200 commands would pass).
- T6 `unknown_op_only_from_names`: `check_op_name("teleport", 3)` →
`{ op: 3, code: UnknownOp, pointer: "/ops/3/op" }`; all thirteen
`OP_NAMES` pass. Fails if the table and the enum diverge.
- T7 `bad_unit_names_nearest_exact`: `set /stats/health "0.1"` on the
fixture creature → `BadUnit`, because 0.1 × 65536 = 6553.6 is not exact
in 16 bits; the hint carries the two neighbouring exact values (raw
6553/65536 and 6554/65536) in the pinned `Fx16_16` rendering. Fails if
the value passes through a float.
- T8 `protected_covers_locks_and_manifest`: `set` on `campaign.json`
`/engine` → `Protected`; `import`-free write of `campaign.lock` is
unconstructible (no op compiles to it). Fails if protection is checked
after mutation.
- T9 `edit_carries_command_index`: `apply_ops` of `[valid set, delete of
id(99)]` → `Edit` naming command index 1 with the `UnknownObject`
`Display`. `compile` of the same list succeeds (B16: only `apply_ops`
produces `Edit`). Fails if indices are op-relative.

`tests/intent_recipes.rs` (part b):
- T10 `create_creature_recipe`: `create` kind `creature`, slug `goblin`,
`name "Goblin"`, `as "g"` with `fresh(100..)` → commands
`[CreateDocument creatures/goblin.json (id(100)),
locale InsertValue /strings/<key> "Goblin"]`, handles `{"g": id(100)}`;
receipt changes `[creatures/goblin.json Created,
locale/en.json Modified]`; `validate() == []`. Fails if any stat is
missing (diagnostic appears).
- T11 `create_area_links_parent`: `create` kind `area` under world
`id(2)` → three commands touching `areas/<slug>/area.json` (Created),
`areas/<slug>/placements.json` (Created), `worlds/world.json`
(Modified, `/areas/-`); world `areas` contains the new id. Fails if the
parent link is forgotten (dangling area).
- T12 `rename_moves_file_and_keeps_key`: `rename` creature `id(4)` to
slug `goblin`, name `Goblin` → `[SetValue /slug, RenameDocument
creatures/creature.json → creatures/goblin.json, locale SetValue under
the EXISTING key]`; locale key set is unchanged. Fails if a new key is
minted (old key orphaned).
- T13 `delete_detach_nulls_nullable`: `delete` creature `id(4)` →
`Referenced` naming the spawn placement; with `detach: true` →
`[DeleteObject(4), RemoveValue /placements/0]` and receipt diagnostics
list no user of `id(4)`; creature file Deleted. Fails if detach drops
the placement instead of removing the element.
- T14 `quest_recipe_has_no_condition`: `create` kind `quest` →
`Quest.states` is `[Started non-terminal id(101), Completed terminal
id(102)]` with no `condition` member on any transition, entry
`id(101)`. Fails if a `condition` is written (R4/D5 shape).

`tests/intent_ops.rs` (part c):
- T15 `place_move_start_round_trip`: `place` `@g` (from T10-style
create) at `["3","0","2"]` with `fresh(200..)` → `[PlaceInstance area
id(3) placement id(200)]`; `move` placement `@p` to `["4","0","2"]` →
`[MovePlacement]`; `start` `@p` → three `SetValue`s in world/area/spawn
order. `revision()` advances exactly 3; `undo()` three times restores
the opening bytes. Fails if `start` writes one whole-`/entry` value
(sibling member lost).
- T16 `connect_and_on_page`: `connect` node `@a` → `@b` →
`[SetValue .../next]`; `on` area `id(3)` trigger `Death` subject `@p`
`when ["quest Main is Started"]` `then ["set quest Main to Completed"]`
→ one `EventGraph` with nodes in trigger/check/action order (E1).
Unknown trigger `Explode` → `BadValue`. Fails if page order is shuffled.
- T17 `import_records_both_locks`: `import` file `models/goblin.glb`
`as goblin` class `model` → exactly one command `RecordAsset
{ path: assets.lock, record: Some(..) }`; receipt changes are
`[assets/assets.lock Modified, campaign.lock Modified]`; one `undo`
restores both lock bytes. Class `song` → `bad_value`. Fails if two
commands are emitted (two undo steps, breaking A3).
- T18 `compile_is_pure_and_ordered`: same `(doc, ops, fresh(100..))`
compiled twice → identical `Compiled`; `create quest` + `create item`
draw `id(100..104)` with quest states `id(101), id(102)` and item
`id(103)`. Fails if draws are alphabetical-by-field or hashed.
- T19 `hint_table_names_fixing_ops`: for each of the thirteen
compile-producible codes, the produced `OpError.hint` contains one of
`OP_NAMES`; `UnknownOp` via T6 likewise. Fails if any hint is `None` or
names no operation (U-T103-4).

`tests/intent_parity.rs` (part c, U-T103-1):
- T20 `every_op_matches_its_typed_call`: for each of the thirteen C3
operations, run the op list through `apply_ops` and the equivalent
hand-built `EditCommand`s through `apply_batch` on two copies of the
fixture → equal `OpReceipt.handles`-stripped receipts and byte-equal
canonical maps. Fails if any op compiles to a different mutation than
its row claims.

`tests/intent_templates.rs` (part c, U-T103-2/U-T103-5; needs the K2
templates task merged, §Open questions Q2):- T21 `every_recipe_adds_no_diagnostic`: each C5 recipe applied to each
of `starter-d6` and `starter-srd` → `validate()` delta is empty beyond
the recipe's own required references. Fails if a scaffold is blank.
- T22 `starter_d6_f3_to_f6_plays`: the F3–F6 plan for `starter-d6`
applies clean, `validate() == []`, and loads for `crpgc play` scripted.
Fails if any step needs hand-editing.

## What must not change

- `EditCommand`'s nine existing variants, their shapes, and the §5.3
precedence (`tasks/T058.md:401–463`); only `RecordAsset` is added.
- Caps (`crates/crpg-edit/src/document.rs:23–33`), undo/history rules
(`tasks/T058.md:487–523`), the save plan (`tasks/T058.md:524–538`),
`EditError`'s sixteen variants and pinned `Display`
(`crates/crpg-edit/src/error.rs:28–125`), receipts carrying only
`crpg_data::validate` (`crates/crpg-edit/AGENTS.md:52–58`).
- No new dependency of any kind; no `serde`/`serde_json` in `crpg-edit`
(T058 Q4, `tasks/T058.md:983`); JSON stays `crpg-data`'s strict reader
(`crates/crpg-data/src/canonical.rs:63` is `pub(crate)` — the gap in
§Open questions Q1).
- Pinned T058 test expectations and the `rg` hygiene row
(`tasks/T058.md:864–877`); the `#![forbid(unsafe_code)]` root
(`crates/crpg-edit/src/lib.rs:1` implied by `:8–18`).
- Nothing outside `crpg-edit` except the two doc sections part c owns;
`crpg-data` shapes change only via T167.

## Dependency edges

No new crate and no new external dependency
(`docs/adr/0038-authoring-ux.md:841–844`). `intent` uses only the
approved row `crpg-edit → {crpg-core, crpg-data, crpg-rules}`
(`tools/lint/deps.py:61`); `crpg-rules` is already taken
(`tasks/T058.md:997–999`) and covers stat-kind placeholders. `crpg-cli →
crpg-edit` remains T059's edge to request
(`docs/adr/0038-authoring-ux.md:841–844`); `crpg-server` still excludes
`crpg-edit` (`tools/lint/deps.py:69`). What needs T167 merged first:
prop recipes/refs (D2), `model` (D3), condition-less transitions +
`allows_move` (D5/R4), typed overrides + placement tags (D6/D7, R5–R6),
D1 keywords driving C4/C6/C7 checks, and every goldened fixture the
tests open. Part a precedes it; parts b–c follow it.

## Out of scope

- T059's wire format and `crpgc apply`/`help`/`validate`/`schema`/`play`
CLI (W3–W6, `docs/adr/0038-authoring-ux.md:332–349`); T103 only pins the
W1 names/bytes and the `check_op_name` helper the codec calls.
- The GUI and every T060–T068 view; the bridge; Godot (`apps/editor`).
- Asset checks over bytes (A2, a `crpg-data`/asset-task owns them),
host file copies and hashing (A4), lock refresh/packaging (`crpgc
lock`).
- Templates themselves (K2) and `crpgc new` (K1); rules editors (T110);
trigger subjects' IR half and the R4(b) problem (T053,
`tasks/T167.md:622–623`); dialogue `conditions` as typed calls (T054).
- M3/M4 measurement runs, authorbench, `tools-intent.txt`.
- Migrations, new document families, terrain, navmesh, live-session
edits, undo coalescing.

## Open questions

1. **Who adds the public JSON reader W2 needs?** `canonical::parse` is
`pub(crate)` (`crates/crpg-data/src/canonical.rs:63`) and the public
surface has no arbitrary-JSON reader. *Recommendation:* a small
`crpg-data` task adds a public strict reader (T058a precedent); T103
stops short of parsing and the codec reads through it. T103 owns no
reader and takes no `serde` edge.
2. **Who ships `starter-d6`/`starter-srd`?** Only `rulesets/minimal-d6`
and `rulesets/srd-lite` exist; no templates directory does
(`docs/adr/0038-authoring-ux.md:360–363`). *Recommendation:* the new
campaign/template task (K1–K2 authority,
`docs/adr/0038-authoring-ux.md:823–826`) ships them; T103's T21/T22 run
against it and are the last tests to go green. T103 owns no templates.
3. **Where does the K3 `origin` field live?** K3 requires the template's
package and version recorded as origin
(`docs/adr/0038-authoring-ux.md:365–371`), but `Ruleset` has no origin
field and T167 adds none (`tasks/T103-facts.md` §7). *Recommendation:*
T110 (rules editor) or a `crpg-data` follow-on adds the field; T103
writes it through the normal `set` path once it exists and blocks its
own `from` tests on it.
4. **Whole-number placeholders per stat kind (C5 `creature`).**
*Recommendation:* `Int` → `1`, `Fixed` → `1.0` (`65536` raw), `Bool` →
`false`, `Enum` → first variant, `Tags`/`Dice` → empty; the contract
pins this table and the recipe test pins the bytes.
5. **`encounter` with zero or several rulesets.** *Recommendation:*
exactly one ruleset in the campaign → use it; otherwise `rules:` (a
ruleset `Ref`) is required, else `UnknownRef` naming the missing rules.

## Agent log

- 2026-12-01 (UTC) · opencode-go/muse-spark-1.3-contributor + T103-draft-b · Drafted the blind T103 intent-layer contract (three non-S-set parts, closed fourteen-code error set, per-op fields/command shapes/id order, T167/K2/reader gaps assigned outward) from the fact sheet with every citation re-checked, so the approving architect can compare it against draft A without either draft leaking into the other.
    `OpError.pointer` points into the op list per C9
    (`docs/adr/0038-authoring-ux.md:296–304`); a field error additionally
    carries the field pointer in `message` and the hint names the `set`
    field spelling. Rejected: a second structured field (departs from the
    pinned `{ op, code, pointer, message, hint }` shape).
