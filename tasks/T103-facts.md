# T103 fact sheet — the `intent` command layer in `crpg-edit`

Facts only, each with a `path:line` citation. No design, no contract text.
T103 implements ADR-0038 §C (`docs/adr/0038-authoring-ux.md:223–307`) as
revised by §R (D83, `:687–818`). "The valid fixture" is
`crates/crpg-data/tests/fixtures/one_area_one_creature/` (ten files,
`crates/crpg-edit/tests/support/mod.rs:11–64`); `id(n)` is `Ulid::from_u128(n)`
(`crates/crpg-edit/tests/support/mod.rs:95–97`).

## 1. Requirements

- C1: a module `intent` in `crpg-edit` compiles an ordered op list into `EditCommand`s and applies it with one `apply_batch`; `EditCommand`, caps, receipts and undo are unchanged except A6. `docs/adr/0038-authoring-ux.md:225–228`
- C2: `compile(doc, ops, fresh) -> Result<Compiled, OpError>` reads only `doc` and `ops`, pulls ids from `fresh` in operation order then authored field order, never generates one; `Compiled` holds commands and the handle map. `docs/adr/0038-authoring-ux.md:230–238`
- C2: `apply_ops(doc, ops, fresh) -> Result<OpReceipt, OpError>` is compile plus `apply_batch`; `OpReceipt = { receipt: CommandReceipt, handles: BTreeMap<String, Ulid> }`. `docs/adr/0038-authoring-ux.md:235–238`
- C3: exactly thirteen operations: `create`, `delete`, `rename`, `set`, `add`, `remove`, `text`, `place`, `move`, `start`, `connect`, `on`, `import`. `docs/adr/0038-authoring-ux.md:240–257`
- C3: each op's compile target is tabled (`create` → `CreateDocument`/`InsertValue` plus locale/parent edits; `place` → `PlaceInstance`; `move` → `MovePlacement`; `start` → `SetValue` of all three `entry` members; `import` → `RecordAsset`). `docs/adr/0038-authoring-ux.md:243–257`
- C4: a reference is `@name` (created earlier with `as`), `<kind>:<slug>` (exactly one match), or a 26-character ULID; stored data always holds the ULID; `unknown_ref`/`ambiguous_ref`/`handle_reused`; the receipt returns every handle. `docs/adr/0038-authoring-ux.md:259–264`
- C5: `create` scaffolds, never blank; kinds listed are `world`, `area` (with `placements.json` and the parent world's `areas`), `creature` (every declared stat, whole-number placeholder), `item`, `faction`, `dialogue` (NPC line and end), `dialogue-line`/`dialogue-choice`/`dialogue-end`, `quest` (Started/Completed), `quest-state`, `encounter`, `ability`, `outcome-table`, `effect`, `ruleset`. `docs/adr/0038-authoring-ux.md:266–278`
- C5: a `name` on `create` becomes the default-locale display text under a generated key that never changes. `docs/adr/0038-authoring-ux.md:277–278`
- C6: a fixed-point field value is decimal text parsed by `Fx16_16::from_str`, exact, never through a float; an inexact value is `bad_unit` with the two nearest exact values as the hint; positions are metres. `docs/adr/0038-authoring-ux.md:280–284`
- C7: a field is an object-relative JSON Pointer; an unknown field is `unknown_field` with the closest schema field names as the hint. `docs/adr/0038-authoring-ux.md:286–288`
- C8: `delete` fails `referenced` and lists users unless `detach: true`, which removes referring list members and nulls nullable references in the same batch; a required single reference still fails. `docs/adr/0038-authoring-ux.md:290–294`
- C9: `OpError = { op: usize, code, pointer, message, hint: Option<String> }`; `pointer` points into the op list; codes are closed and at least `unknown_op`, `unknown_kind`, `unknown_field`, `unknown_ref`, `ambiguous_ref`, `wrong_ref_kind`, `bad_value`, `bad_unit`, `handle_reused`, `ids_exhausted`, `too_large`, `referenced`, `protected`, `edit`. `docs/adr/0038-authoring-ux.md:296–304`
- C9: `EditError` and `crpg_data::Diagnostic` are unchanged; diagnostic hints come from a code-to-hint table in `intent`, shown by I6 and W4. `docs/adr/0038-authoring-ux.md:303–304`
- C10: `validate`, `explain` and `schema` are not operations. `docs/adr/0038-authoring-ux.md:306–307`
- P4: every authoring capability exists first as a C operation and a W form; P1 and P2 differ only in presentation, and U-T103-1 proves it. `docs/adr/0038-authoring-ux.md:138–142`
- V2: the data-to-author term table binds every M6 contract, including T103's operation names and receipts. `docs/adr/0038-authoring-ux.md:155–171`
- Authority: T103 is the authoritative contract for C, W1–W2 and A6; each contract pins names and bytes. `docs/adr/0038-authoring-ux.md:823–826`
- Compatibility: `EditCommand` gains `RecordAsset` under the T103 contract and `crpg.plan/1` is new; nothing else in the persisted shapes changes for T103. `docs/adr/0038-authoring-ux.md:833–840`
- Dependencies: no new crate and no new external dependency is decided; `crpg-cli → crpg-edit` is a new edge for T059. `docs/adr/0038-authoring-ux.md:841–844`
- M1: the measurement runs `authorbench.py run --design intent-v1` with `tools-intent.txt` listing `new campaign`, `apply`, `help`, `validate`, `explain`, `schema`, `play` and the thirteen operations. `docs/adr/0038-authoring-ux.md:568–572`
- M4: a sixth held-out brief `campaign-story` must also pass and is never used to write `help` text or examples. `docs/adr/0038-authoring-ux.md:593–597`
- M6: every later candidate re-runs M1 with its own design label against the same baseline. `docs/adr/0038-authoring-ux.md:602–603`
- The consequences table lists "T103 intent layer (may split: ops, codec)" with crate `crpg-edit`, must pin C1–C10, W1–W2, A6 and U-T103, and depends on D1. `docs/adr/0038-authoring-ux.md:899`
- W1: a plan is one JSON document `{"schema": "crpg.plan/1", "ops": [...]}`; each op is an object whose `op` member names a C3 operation. `docs/adr/0038-authoring-ux.md:311–325`
- W2: the codec lives in `crpg-edit` beside `intent` and reads JSON only through `crpg-data`'s reader; if no public reader exists T103 stops and a `crpg-data` task adds it; fixed-point number literals are handed to C6 as text. `docs/adr/0038-authoring-ux.md:327–330`
- A1: the plan operation `import {"file", "as", "class"}` has classes `model`, `texture`, `portrait`, `audio`, `font`; MVP is `model` and `texture`. `docs/adr/0038-authoring-ux.md:415–417`
- A3: a passing import is one `RecordAsset` command writing the `assets.lock` entry and the matching `campaign.lock` digest in the same step, one undo step. `docs/adr/0038-authoring-ux.md:430–433`
- A4: the host copies the source into `assets/<class-dir>/<as>.<ext>` in the same all-or-nothing write as the documents. `docs/adr/0038-authoring-ux.md:435–437`
- A5: an asset is referenced from content through `set`/`place`; removing one is `delete` under C8. `docs/adr/0038-authoring-ux.md:439–441`
- A6: `RecordAsset { path: SourcePath, record: Option<AssetRecord> }` (`None` forgets) is the one `EditCommand` addition, made by T103; the generic commands cannot express it because lock documents are protected. `docs/adr/0038-authoring-ux.md:443–447`
- K2: templates `starter-d6` (rules `minimal-d6`) and `starter-srd` (rules `srd-lite`) ship with the engine, are listed by `crpgc help new`, and are validated and played by a test. `docs/adr/0038-authoring-ux.md:360–363`
- K3: `create` with `kind: "ruleset"` and `from: "<template-ruleset>"` copies the template's ruleset, abilities, roll tables and effects with fresh ids, remapped internal references, a new package name from the slug, and the template's package and version recorded as origin. `docs/adr/0038-authoring-ux.md:365–371`
- M3: pass rule for T103 + T059: no `compare` cell `worse`; valid and playable ≥ 48/50 and ≥ 9/10 per brief; ≤ 1 timeout; mean steps ≤ 70% of baseline for four briefs and ≤ 17.4 for campaign-extend; failed `crpgc` calls ≤ 50%; no final `dangling_reference`, `missing_locale_key`, `layout`, `invalid_lock`, `assets_lock_mismatch` or `malformed`. `docs/adr/0038-authoring-ux.md:580–591`
- M5: a failed M3/M4 is a finding for T103, not a reason to relax a number. `docs/adr/0038-authoring-ux.md:599–600`
- U-T103-1: for each C3 operation, a test runs it as the GUI's typed call and as a `crpg.plan/1` op and gets equal `OpReceipt`s and equal canonical files. `docs/adr/0038-authoring-ux.md:628–630`
- U-T103-2: every C5 recipe applied to each K2 template adds no new diagnostic. `docs/adr/0038-authoring-ux.md:631`
- U-T103-3: compile is deterministic for a fixed `fresh` sequence and pulls ids in C2's order. `docs/adr/0038-authoring-ux.md:632`
- U-T103-4: every C9 code has a test that produces it, and every hint names an operation that fixes it. `docs/adr/0038-authoring-ux.md:633–634`
- U-T103-5: an F3–F6 plan for `starter-d6` yields a campaign that validates clean and plays. `docs/adr/0038-authoring-ux.md:635`
- R1: the GUI is one client of C and C10; no authoring capability, check or rule exists only in the GUI; no contract may couple a data shape to a panel layout. `docs/adr/0038-authoring-ux.md:694–700`
- R2: a custom panel writes only C operations, so U-T103-1 holds for it; the first is the area placements outliner. `docs/adr/0038-authoring-ux.md:702–711`
- R3: `connect`, `create` and `delete` are the dialogue graph's gestures; the data does not change. `docs/adr/0038-authoring-ux.md:713–722`
- R4(a): a quest move carries no condition; `QuestTransition.condition` is removed by data item D5. `docs/adr/0038-authoring-ux.md:724–728`
- R4(b): only an event page's action or a dialogue node's `on_enter`/`on_select` action changes a quest's state; a fixed disallowed move is a validation problem. `docs/adr/0038-authoring-ux.md:729–733`
- R4(f): quest styles are C5 recipes; Simple is Started → Completed, Offered has five states. `docs/adr/0038-authoring-ux.md:745–750`
- R4(g): F6's "Completes when…" becomes "Move to Completed when…", still writing an E1 page. `docs/adr/0038-authoring-ux.md:752–756`
- R5: typed per-placement overrides replace the untyped map; `set` on a placement accepts the prefab's fields and writes an override, `remove` reverts it. `docs/adr/0038-authoring-ux.md:759–771`
- R6: a trigger subject is a placement, a creature/item/prop, or a tag; tags are author words on creatures, items, props and placements; a placement carries its own plus its prefab's. `docs/adr/0038-authoring-ux.md:773–783`
- R7: node positions, panel layout and test setups live in `.editor/` sidecars; writing one is not a C operation. `docs/adr/0038-authoring-ux.md:785–794`
- R8: every object and quest tab lists event pages and dialogue actions that name the object, from the read side via `explain_object`. `docs/adr/0038-authoring-ux.md:796–801`
- R10: a Variables group lists named variables and "New variable" runs `create`. `docs/adr/0038-authoring-ux.md:816–818`

## 2. `crpg-edit` today

- Public modules are `command`, `document`, `error` and private `history`; every public item is re-exported by name at the root. `crates/crpg-edit/src/lib.rs:8–18`
- `EditTarget` is `Document(SourcePath)` or `Object(Ulid)`; the object pointer is relative and may be empty. `crates/crpg-edit/src/command.rs:3–11`
- `EditCommand` is a closed enum of nine variants (`CreateDocument`, `DeleteDocument`, `RenameDocument`, `SetValue`, `InsertValue`, `RemoveValue`, `DeleteObject`, `PlaceInstance`, `MovePlacement`). `crates/crpg-edit/src/command.rs:14–82`
- `CreateDocument { path, document }`; `DeleteDocument { path }`; `RenameDocument { from, to }`. `crates/crpg-edit/src/command.rs:17–34`
- `SetValue`/`InsertValue` carry `{ target, pointer, value: Vec<u8> }` (UTF-8 JSON text); `RemoveValue` carries `{ target, pointer }`. `crates/crpg-edit/src/command.rs:37–60`
- `DeleteObject { id }`; `PlaceInstance { area, placement: crpg_data::Placement }`; `MovePlacement { placement, transform: crpg_data::Transform }`. `crates/crpg-edit/src/command.rs:63–81`
- `apply(&mut self, EditCommand) -> Result<CommandReceipt, EditError>` equals `apply_batch(vec![command])`. `crates/crpg-edit/src/document.rs:262–265`
- `apply_batch(&mut self, Vec<EditCommand>) -> Result<CommandReceipt, EditError>` applies 1..=`MAX_BATCH_COMMANDS` atomically as one undo entry. `crates/crpg-edit/src/document.rs:267`
- `CommandReceipt { revision: u64, changes: Vec<PathChange>, diagnostics: Vec<Diagnostic> }`; `PathChange { path: SourcePath, kind: ChangeKind }` with `Created`/`Modified`/`Deleted`. `crates/crpg-edit/src/document.rs:53–83`
- `CampaignDocument` holds the loaded campaign, the canonical map, the saved baseline, a revision and the private history; it is plain owned data and `Send + Sync` (tested). `crates/crpg-edit/src/document.rs:42–50`
- `open(LoadedCampaign) -> Result<Self, EditError>` ignores the supplied index and derives its own. `crates/crpg-edit/src/document.rs:229–231`
- `revision()` counts committed applies, undos and redos only. `crates/crpg-edit/src/document.rs:257–259`
- Caps: `MAX_BATCH_COMMANDS` 1,024; `MAX_POINTER_BYTES` 4,096; `MAX_VALUE_BYTES` 1 MiB; `MAX_DOCUMENT_BYTES` 4 MiB; `MAX_UNDO_ENTRIES` 256; `MAX_HISTORY_BYTES` 32 MiB. `crates/crpg-edit/src/document.rs:23–33`
- Invariant 1 (atomic) and invariant 2 (precedence: caps, resolution, protection, mutation, document cap, structure, identity; first failure wins and reports its index). `crates/crpg-edit/AGENTS.md:32–39`
- Invariant 3 (exact undo bytes), 4 (redo invalidation), 5 (bounds: evict oldest, newest always undoable once). `crates/crpg-edit/AGENTS.md:40–51`
- Invariant 6 (every structural decision is `crpg-data`'s), 7 (structural blocks, semantic reports), 8 (caller-supplied ids, `IdentityChanged`). `crates/crpg-edit/AGENTS.md:52–61`
- Invariant 9 (no migration; documents carry their current tag) and 10 (no I/O, clock, entropy, hash collections, floats or OS branches). `crates/crpg-edit/AGENTS.md:62–68`
- `undo`/`redo` return `CommandReceipt` and `NothingToUndo`/`NothingToRedo`; `undo_depth`/`redo_depth`/`history_bytes` are the history accessors. `crates/crpg-edit/src/document.rs:312–342`
- Validation entry points are `CampaignDocument::validate()` (only `crpg_data::validate`) and the receipt's `diagnostics`. `crates/crpg-edit/src/document.rs:345–347`
- `save_plan()` and `mark_saved(&SavePlan)` are the only persistence surface; the library does no I/O. `crates/crpg-edit/src/document.rs:350–380`
- `EditLimit` has three variants; `EditError` has sixteen variants with pinned lowercase `Display` text. `crates/crpg-edit/src/error.rs:7–14`, `crates/crpg-edit/src/error.rs:28–125`
- Lock documents and the manifest members `package`, `engine`, `requires` are read-only to commands. `crates/crpg-edit/src/document.rs:35–40`
- There is no `intent` module, no `RecordAsset`, no parser, no id generator and no plan codec. `crates/crpg-edit/src/lib.rs:8–11`
- Architecture: position above `crpg-data`, below CLI and bridge; structural-blocks/semantic-reports split; no migration; pure save plan. `docs/architecture/crpg-edit.md:33–48`, `docs/architecture/crpg-edit.md:79–106`
- The agent contract records the surface, invariants, approved dependencies and traps (never trust the opened index, never bypass `edit_document`, never generate ids). `crates/crpg-edit/AGENTS.md:11–28`, `crates/crpg-edit/AGENTS.md:79–104`
- Planned work named in the architecture doc: T059's apply wrapper and wire format, T060–T068 views, D03/T085 live edits, and measured optimisation; none exists. `docs/architecture/crpg-edit.md:117–128`

## 3. `crpg-data` shapes the ops touch

- `Document` is a schema-tagged closed enum of 21 roots; current tags are `crpg.item/2`, `crpg.ruleset/2`, `crpg.ability/2` and `crpg.campaign/1`, `crpg.world/1`, `crpg.area/1`, `crpg.creature/1`, `crpg.dialogue/1`, `crpg.quest/1`, `crpg.faction/1`, `crpg.graph/1`, `crpg.outcome-table/1`, `crpg.encounter/1`, `crpg.effect/1`, `crpg.placements/1`, `crpg.triggers/1`, `crpg.locale/1`, `crpg.variables/1`, `crpg.campaign-lock/1`, `crpg.assets-lock/1`, `crpg.ui/1`. `crates/crpg-data/src/document.rs:403–467`
- The registry lists those 21 families with their current versions and edges (`crpg.item`, `crpg.ruleset`, `crpg.ability` have a `1 → 2` edge). `crates/crpg-data/src/migrations/mod.rs:78–100`
- `Campaign { id, slug, name, _note?, package, version, engine, requires, entry }`; `EntryPoint { world, area, spawn }` is the player start. `crates/crpg-data/src/document.rs:17–54`
- `World { id, slug, name, _note?, areas: Vec<Ulid>, variables }`. `crates/crpg-data/src/document.rs:60–76`
- `Area { id, slug, name, _note?, bounds, neighbours, ambience: Option<String> }`; `ambience` is required-nullable. `crates/crpg-data/src/document.rs:81–101`
- `Creature { id, slug, name, _note?, stats: BTreeMap<String, Fx16_16>, tags, faction: Option<Ulid>, inventory: Vec<Ulid> }`; `faction` is required-nullable. `crates/crpg-data/src/document.rs:106–129`
- `Item { id, slug, name, _note?, stats, tags }`. `crates/crpg-data/src/document.rs:134–150`
- `Dialogue { id, slug, name, _note?, entry, nodes }`; `DialogueNode { id, body }`; `DialogueBody` is `NpcLine { speaker, text_key, conditions, on_enter, next }`, `PlayerChoice { text_key, conditions, on_select, next }`, `Jump { target }`, `Link { target }`, `End`. `crates/crpg-data/src/document.rs:155–234`
- Dialogue `conditions` are opaque strings; `next` and `target` are ULIDs. `crates/crpg-data/src/document.rs:199–233`
- `Quest { id, slug, name, _note?, entry, states }`; `QuestState { id, name, terminal, on_enter, transitions }`; `QuestTransition { condition: String, target: Ulid }`. `crates/crpg-data/src/document.rs:239–283`
- `Faction { id, slug, name, _note?, relations }`; `FactionRelation { faction, disposition: i32 }`. `crates/crpg-data/src/document.rs:288–313`
- `Placement { id, slug, name, _note?, prefab, transform, overrides: BTreeMap<String, DataValue> }`; the map is untyped. `crates/crpg-data/src/document.rs:317–335`
- `PlacementsDocument { area, placements, _note? }`, `TriggersDocument { area, graphs, _note? }`, `LocaleDocument { campaign, locale, strings, _note? }`, `VariablesDocument { campaign, variables, _note? }`. `crates/crpg-data/src/document.rs:340–390`
- `EventGraph { id, slug, name, _note?, entry: Trigger, start, nodes, edges, locals }`. `crates/crpg-data/src/ir.rs:12–32`
- `Trigger` variants are `AreaEnter`, `AreaExit`, `Interact`, `DialogueNode`, `QuestStateChange`, `Timer{ticks}`, `CombatStart`, `CombatEnd`, `Death`, `ItemAcquired`, `Custom{id}`; none carries a subject. `crates/crpg-data/src/ir.rs:46–78`
- `ActionCall { action_id: String, args: BTreeMap<String, DataValue> }`. `crates/crpg-data/src/ir.rs:175–180`
- `DataValue` is tagged `Bool`, `Integer`, `Unsigned`, `Fixed`, `Text`, `ObjectRef`, `List`, `Map`. `crates/crpg-data/src/types.rs:163–180`
- `Ruleset { id, slug, name, _note?, package, version, stats: Vec<StatDecl>, health_stat, attributes, pools, abilities, ... }`. `crates/crpg-data/src/combat.rs:368–394`
- `StatDecl { name, kind: StatKindWire, derived? }`; `StatKindWire` is `Int`, `Fixed`, `Bool`, `Enum{enum_id,variants}`, `Tags`, `Dice`. `crates/crpg-data/src/combat.rs:59–90`
- `Ability { id, slug, name, _note?, dice, attribute, outcome_table, damage, cost, extra_costs, ends_turn, effect?, defense, natural_die?, requires_target, allow_self_target, ... }`. `crates/crpg-data/src/combat.rs:644–684`
- `OutcomeTable { id, slug, name, _note?, bands, natural_rules }`. `crates/crpg-data/src/combat.rs:732–747`
- `Encounter { id, slug, name, _note?, ruleset, participants, respawns?, engage? }`; `EncounterParticipant { placement, initiative }`. `crates/crpg-data/src/combat.rs:749–786`
- `Effect { id, slug, name, _note?, aim, mod_type, policy, modifiers, duration_rounds, ... }`. `crates/crpg-data/src/combat.rs:339–361`
- Layout prefixes: `worlds/`, `creatures/`, `items/`, `dialogue/`, `quests/`, `factions/`, `scripts/graphs/`, `areas/<area>/area.json|placements.json|triggers.json`, `locale/<locale>.json`, `variables/campaign_state.json`, `rulesets/`, `abilities/`, `outcome_tables/`, `encounters/`, `effects/`, `ui/`. `crates/crpg-data/src/loader.rs:112–142`
- `ObjectKind` has 18 variants and no `Prop`. `crates/crpg-data/src/loader.rs:10–47`
- `IndexEntry { kind, path, pointer }`; `LoadedCampaign { documents, index }`. `crates/crpg-data/src/loader.rs:51–67`
- `Fx16_16::from_str` parses exact decimal text and rejects a fraction that is not exact in 16 bits. `crates/crpg-core/src/fixed.rs:295–337`
- `Transform { position: [Fx16_16; 3], rotation: [Fx16_16; 3], scale: [Fx16_16; 3] }`; `Bounds { min, max }`; positions are raw fixed point on the wire. `crates/crpg-data/src/types.rs:235–257`
- `VarDecl { name, value_type: ValueType, default: DataValue, scope }`. `crates/crpg-data/src/types.rs:221–230`
- A locale document's `strings: BTreeMap<String, String>` is the only place display text lives, keyed by the locale-key strings on objects. `crates/crpg-data/src/document.rs:368–377`
- Planned by T167, not merged: `Prop { id, slug, name, _note?, tags, model? }` under `props/`, `crpg.prop/1`, and `model: Option<String>` last on Creature and Item. `tasks/T167.md:214–243`
- Planned by T167, not merged: `QuestTransition` becomes `{ target, _note? }` (condition removed, `crpg.quest/2` with a migration), and `Quest::allows_move(from: Option<Ulid>, to: Ulid) -> bool`. `tasks/T167.md:245–264`
- Planned by T167, not merged: `Placement.overrides: BTreeMap<String, OverrideValue>` keyed by object-relative pointer, plus `Placement.tags` and `effective_tags`, `crpg.placements/2`. `tasks/T167.md:266–311`
- Planned by T167, not merged: D1 schema keywords `x-fixed-point`, `x-locale-key`, `x-asset`, `x-ref-kinds`. `tasks/T167.md:191–211`
- T167 is a draft awaiting approval; it states its status. `tasks/T167.md:3–5`

## 4. Existing tests and fixtures

- `crates/crpg-edit/tests/commands.rs` has 38 tests covering every command, protection, identity, caps and `Display`; helper `obj`/`at`/`set`/`insert`/`remove` at `:21–50`. `crates/crpg-edit/tests/commands.rs:122–1196`
- `tests/commands.rs` name pins: `open_rebuilds_index_and_canonical_bytes` `:123`, `open_rejects_structurally_invalid_campaign` `:154`, `set_value_replaces_existing_member` `:168`, `create_document_rejections` `:539`, `delete_document_reports_dangling_references` `:584`, `place_instance_appends_or_creates_aggregate` `:697`, `batch_is_atomic_and_reports_index` `:851`, `document_size_bound` `:936`, `error_display_strings_are_pinned` `:1001`. `crates/crpg-edit/tests/commands.rs:123`
- The suite also pins every `EditError` `Display` row and the `Send + Sync` assertion. `crates/crpg-edit/tests/commands.rs:993–1128`
- `tests/history.rs` helper entries are built from canonical bytes; `history_bytes_evicts_oldest_exact_survivors` is a second eviction test. `crates/crpg-edit/tests/history.rs:53–64`, `crates/crpg-edit/tests/history.rs:288`
- `crates/crpg-edit/tests/history.rs`: ten tests, `undo_restores_exact_bytes_and_redo_reapplies` `:66`, `undo_depth_evicts_oldest` `:198`, `history_bytes_evicts_oldest` `:217`, `oversized_change_is_refused` `:262`. `crates/crpg-edit/tests/history.rs:66`
- `crates/crpg-edit/tests/save.rs`: seven tests, `save_plan_lists_writes_and_removals` `:86`, `save_plan_round_trips_through_loader` `:109`, `edits_never_migrate_or_retag` `:173`. `crates/crpg-edit/tests/save.rs:86`
- `crates/crpg-edit/tests/command_sequences.rs`: `random_command_sequences_round_trip` `:226` and `undo_redo_interleavings_match_snapshot_model` `:272`, both proptest. `crates/crpg-edit/tests/command_sequences.rs:222–275`
- `crates/crpg-edit/tests/mvp_authoring.rs`: `mvp_campaign_shape_is_authorable_headlessly` `:99` authors a §17.2 shape (two creatures, item, placements, three-node dialogue, two-state quest, locale) through commands only. `crates/crpg-edit/tests/mvp_authoring.rs:99–271`
- `tests/support/mod.rs` embeds the ten fixture files read-only, provides `fixture()`, `open()`, `snapshot()`, `assert_unchanged()`, `diff()` and `apply_plan()`. `crates/crpg-edit/tests/support/mod.rs:66–200`
- The ten embedded files are `campaign.json`, `campaign.lock`, `assets/assets.lock`, `worlds/world.json`, `areas/start/{area,placements,triggers}.json`, `creatures/creature.json`, `locale/en.json`, `variables/campaign_state.json`. `crates/crpg-edit/tests/support/mod.rs:11–64`
- The shared fixture is the valid campaign `one_area_one_creature`: campaign `id(1)`, world `id(2)`, area `id(3)`, creature `id(4)`, spawn placement `id(5)`. `crates/crpg-edit/tests/support/mod.rs:94–97`
- Repo campaigns a T103 test can reuse: `campaigns/fixtures/combat_basic/` (ruleset, ability, outcome table, encounter, two creatures, placements) and `campaigns/fixtures/combat_srd/` (adds `effects/`). `campaigns/fixtures/combat_basic/campaign.json:1–15`
- Demo campaigns: `campaigns/demo/adventure/` (with `factions/`) and `campaigns/demo/walk/`; their ruleset copies are still `crpg.ruleset/1` and load through the in-memory migration. `campaigns/demo/walk/rulesets/minimal-d6.json:36`, `campaigns/demo/adventure/factions/goblins.json:1`
- Rule sources: `rulesets/minimal-d6/ruleset.json` is still `crpg.ruleset/1`; `rulesets/srd-lite/` has `focus.json`, `focus_table.json`, `focusing.json`, `heavy.json`, `heavy_table.json`, `ruleset.json`. `rulesets/minimal-d6/ruleset.json:21`
- `crpg-data` fixtures: `crates/crpg-data/tests/fixtures/{one_area_one_creature,broken_references,migration_v1}` plus `migrations.json` and `expected.json`. `crates/crpg-data/tests/fixtures/expected.json:1`
- `one_area_one_creature` validates to zero diagnostics; `broken_references` is pinned to exactly 15 checked-in findings. `crates/crpg-data/AGENTS.md:95–96`

## 5. Consumers

- No crate depends on `crpg-edit` today: neither `crpg-cli` nor `crpg-godot` declares it. `crates/crpg-cli/Cargo.toml:12–24`, `crates/crpg-godot/Cargo.toml:13–20`
- `crpg-cli`'s dependencies are `crpg-core`, `crpg-data`, `crpg-sim`, `crpg-testkit`, `serde_json` and `same-file`. `crates/crpg-cli/Cargo.toml:12–24`
- `crpg-godot`'s dependencies are `crpg-ai`, `crpg-core`, `crpg-data`, `crpg-net`, `crpg-server`, `crpg-sim` and optional `godot`. `crates/crpg-godot/Cargo.toml:13–20`
- `crpgc` has eleven subcommands (`replay`, `validate`, `migrate`, `new`, `schema`, `explain`, `fmt`, `lock`, `run`, `demo`, `play`); none is `apply` or `help`. `crates/crpg-cli/src/main.rs:110–162`
- `crpgc new` scaffolds four kinds only: `creature`, `item`, `dialogue`, `quest`. `crates/crpg-cli/src/main.rs:166–182`
- `ALLOWED` lets `crpg-cli` reach any crate except `crpg-godot`. `tools/lint/deps.py:70`
- `crpg-server`'s row excludes `crpg-edit`, so the server never links the editor. `tools/lint/deps.py:69`
- The planned consumers are T059 (`crpgc apply`) and T060 onward through the bridge. `docs/architecture/crpg-edit.md:45–48`

## 6. Dependency edges

- `crpg-edit`'s normal dependencies are `crpg-core`, `crpg-data` and `crpg-rules`; the only dev-dependency is workspace `proptest`. `crates/crpg-edit/Cargo.toml:7–13`
- `Cargo.lock` records exactly `crpg-core`, `crpg-data`, `crpg-rules` and `proptest` for the `crpg-edit` package. `Cargo.lock:181–188`
- The `ALLOWED` table is one row per workspace crate and is authoritative over this sheet. `tools/lint/deps.py:46–72`
- Its `ALLOWED` row is exactly `{"crpg-core", "crpg-data", "crpg-rules"}` with no exclusions. `tools/lint/deps.py:61`
- `ALLOWED` is a ceiling, not an approval; a new edge, dev edge or feature needs its own record. `crates/crpg-edit/AGENTS.md:70–77`
- The crate uses no external normal dependency and no JSON, version or error-derive crate. `docs/architecture/crpg-edit.md:35–43`
- The public `crpg-data` primitives the crate builds on are `edit_document`, `pointer_tokens`, `campaign_index`, `write_document`, `read_document` and `validate`. `crates/crpg-edit/AGENTS.md:52–56`
- `pointer_tokens` is the only RFC 6901 decoder and `edit_document` the only pointer editor; both are public. `crates/crpg-data/src/pointer_edit.rs:89`, `crates/crpg-data/src/pointer_edit.rs:172`

## 7. Gaps and contradictions

- W2 requires reading plan JSON through `crpg-data`'s reader; the strict parser is `pub(crate)` and the public surface has no arbitrary-JSON reader (only `read_document`, which requires a `Document` envelope). `crates/crpg-data/src/canonical.rs:63`
- U-T103-1 speaks of "the GUI's typed call", but `crpg-edit` has no consumer and the editor views are planned. `docs/architecture/crpg-edit.md:45–48`
- U-T103-2 and U-T103-5 need K2 templates `starter-d6` and `starter-srd`; only `rulesets/minimal-d6` and `rulesets/srd-lite` exist and no templates directory does. `docs/adr/0038-authoring-ux.md:360–363`
- K3 requires recording the template's package and version as the copy's "origin", but `Ruleset` has no origin field and T167 adds none. `crates/crpg-data/src/combat.rs:368–394`, `tasks/T167.md:245–264`
- C3 names `prop` indirectly through `place` (creature, item or prop) and R6 tags props, but there is no `Prop` document kind or `ObjectKind::Prop` today; T167b adds it. `crates/crpg-data/src/loader.rs:10–47`
- C5's `creature` recipe needs "the campaign's rules"; a campaign can have zero or several rulesets and no field names "the" one. `docs/adr/0038-authoring-ux.md:266–271`
- C9 gives `OpError` one `pointer` that "points into the operation list", while C7's `unknown_field` and `bad_unit` need a field pointer; the two uses are not distinguished. `docs/adr/0038-authoring-ux.md:286–304`
- C6 requires hinting the "two nearest exact values" on `bad_unit`, but `Fx16_16::from_str` returns one opaque `InvalidFixedPoint` and does not report neighbours. `crates/crpg-core/src/fixed.rs:295–337`
- C7/R5 require `set` to write a placement override, but `Placement.overrides` is an untyped `BTreeMap<String, DataValue>` until T167d's `crpg.placements/2` lands. `crates/crpg-data/src/document.rs:334`
- R4(a)/D5 removes `QuestTransition.condition`, but T167c is a draft; today `crpg.quest/1` still has `condition: String`. `crates/crpg-data/src/document.rs:279`
- A6 needs `RecordAsset` to write both locks in one command, yet `EditError::Protected` makes lock documents read-only to every command; no lock-writing path exists in `crpg-edit`. `crates/crpg-edit/src/document.rs:35–40`
- A3/A4 assume the host copies the asset file; `crpg-edit` is I/O-free, so the copy and the source hash are the host's. `crates/crpg-edit/AGENTS.md:65–68`
- A1's `import` op takes a `class`, but `AssetRecord` has only `hash` and `import` settings, and `AssetsLock` keys records by source path; there is no class field. `crates/crpg-data/src/package.rs:82–98`
- `RecordAsset` would make `EditCommand` ten variants, while the crate contract and architecture doc pin nine. `crates/crpg-edit/AGENTS.md:19–20`, `docs/architecture/crpg-edit.md:17–22`
- A3 needs the source file's BLAKE3 digest, but `assets_lock_digest` hashes the complete assets-lock envelope, not the source bytes, and no `crpg-data` function hashes a source asset. `crates/crpg-data/src/package.rs:241`
- The plan's fixed-point values are JSON numbers (W1's example `4`, `6`), while W2 says number literals in fixed-point fields are handed to C6 as text, and `DataValue` has no decimal form. `docs/adr/0038-authoring-ux.md:311–330`
- C3's `create` of `dialogue-line`/`dialogue-choice`/`dialogue-end` targets nested `DialogueNode` objects, which have ids in the index but no `CreateDocument` form; only `InsertValue` at a dialogue's `/nodes/-` expresses them. `crates/crpg-data/src/document.rs:176–182`
- C5's `dialogue` recipe needs an NPC line and an end, but `NpcLine.next` is an explicit-nullable `Option<Ulid>` and `PlayerChoice.next` is a required ULID, so an "end" node shape differs by variant. `crates/crpg-data/src/document.rs:193–233`
- `U-T103-4` requires every C9 code to be producible, but `ids_exhausted` depends on an exhausted caller `Iterator` and `too_large` on more than `MAX_BATCH_COMMANDS` (1,024) compiled commands; no existing test reaches either. `docs/adr/0038-authoring-ux.md:633–634`
- The receipt reports stored fixed-point values "in the same units" (C6), but `CommandReceipt` carries only path changes and diagnostics, no typed values. `crates/crpg-edit/src/document.rs:75–83`
- ADR §C says `EditCommand` invariants are unchanged except A6, while A6's lock write duplicates what `crpg_data::make_campaign_lock` owns; no `crpg-edit` command reaches a lock today. `docs/adr/0038-authoring-ux.md:225–228`, `crates/crpg-data/src/package.rs:248`
- R8 says `explain_object` gains event and dialogue references if it lacks them, and T060/T067 pin how; the query returns canonical report bytes. `docs/adr/0038-authoring-ux.md:796–801`, `crates/crpg-data/src/introspection.rs:133`
- C2's `compile` reads only `doc` and `ops`, but resolve-by-slug (`<kind>:<slug>`) must see objects created earlier in the same list; those exist only in the (not yet applied) command list. `docs/adr/0038-authoring-ux.md:230–264`
- T167 assigns recipes for `prop`, placement `set`/`remove` overrides and C4/`wrong_ref_kind` to T103 as follow-on work, which C3–C5 do not yet mention. `tasks/T167.md:662–664`
- M3's step targets depend on the T100 re-score (M2), which is unbuilt; the current authorbench scorer counts only `bash` tool calls. `docs/adr/0038-authoring-ux.md:574–578`
- C5 has no `locale` recipe, yet `text` and `create`'s `name` write into a `LocaleDocument.strings` table; only a template or an existing campaign supplies one. `docs/adr/0038-authoring-ux.md:250–278`
- C8's "nulls each nullable reference" has two written forms in the data: `Area.ambience` and `Creature.faction` require an explicit `null`, while other optional fields are written as absent. `crates/crpg-data/src/document.rs:97–100`, `crates/crpg-data/src/document.rs:121–126`
- C4's `<kind>:<slug>` uses kind words, but pool templates are `ActionPoolTemplate` values, not indexed objects, and `ObjectKind` has no `pool` variant. `crates/crpg-data/src/combat.rs:220–228`
- C9's `edit` code is "a T058 `EditError`, carried with the failing command's index", which only `apply_batch` knows; `compile` alone cannot produce it. `docs/adr/0038-authoring-ux.md:301–302`
- W1's example writes `"at": [3, 0, 2]` as JSON integers, but C6's author unit is decimal metres and the data parser rejects non-integer numbers, so a fractional metre has no example form. `docs/adr/0038-authoring-ux.md:316–324`
- C5's `encounter` recipe takes "rules from the campaign's one ruleset or `rules`", but nothing in the data names a campaign's ruleset and `Encounter.ruleset` is a required ULID. `crates/crpg-data/src/combat.rs:763–778`

## Agent log

- 2026-12-01 (UTC) · opencode-go/deepseek-v4.1-flash + T103-facts · Wrote the T103 fact sheet: ADR-0038 §C/§A/§K/§M/§U/§R requirements, the current `crpg-edit` surface, the `crpg-data` shapes the thirteen operations touch, test and fixture inventory, consumers, dependency rows and the conflicts found, so a blind contract draft can work from citations rather than memory.
