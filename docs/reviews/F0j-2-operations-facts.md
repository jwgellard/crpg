# F0j-2 facts: operations in the definition

Facts only about the code at the base commit. Every claim cites `file:line`.

## 1. Header

- Base commit: `a0802f2eb963f0594b21b2438df325340936ca2e` (`git rev-parse HEAD`, 2026-12-24).
- Date: 2026-12-24 (UTC).
- `wc -l` of every file under `crates/crpg-game/src/`, `crates/crpg-sim/src/operation/` and `crates/crpg-script/src/` (no non-`.rs` files under these directories):

| file | lines |
|---|---:|
| `crates/crpg-game/src/compile.rs` | 391 |
| `crates/crpg-game/src/definition.rs` | 208 |
| `crates/crpg-game/src/digest.rs` | 233 |
| `crates/crpg-game/src/lib.rs` | 30 |
| `crates/crpg-game/src/placed.rs` | 201 |
| `crates/crpg-game/src/presentation.rs` | 102 |
| `crates/crpg-game/src/relations.rs` | 55 |
| `crates/crpg-game/src/seats.rs` | 110 |
| `crates/crpg-sim/src/operation/builtins.rs` | 183 |
| `crates/crpg-sim/src/operation/context.rs` | 219 |
| `crates/crpg-sim/src/operation/mod.rs` | 187 |
| `crates/crpg-sim/src/operation/registry.rs` | 292 |
| `crates/crpg-sim/src/operation/tests.rs` | 238 |
| `crates/crpg-script/src/bindings.rs` | 451 |
| `crates/crpg-script/src/campaign.rs` | 141 |
| `crates/crpg-script/src/interpreter.rs` | 1311 |
| `crates/crpg-script/src/lib.rs` | 35 |
| `crates/crpg-script/src/pages.rs` | 265 |
| **total** | **4652** |

## 2. `crpg-game` today

### 2.1 `compile` and its result types, verbatim

`crates/crpg-game/src/compile.rs:24-29`:

```rust
/// A compiled campaign and the warnings that did not refuse it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    /// The definition.
    pub definition: GameDefinition,
    /// `validate`'s findings, then `validate_runnable`'s, each in its own order.
    pub findings: Vec<Diagnostic>,
}
```

`crates/crpg-game/src/compile.rs:83-87`:

```rust
/// Compiles one document set; pure, deterministic, no I/O (ADR-0039 A3.1).
pub fn compile(
    files: &BTreeMap<SourcePath, Vec<u8>>,
    engine_version: &str,
) -> Result<Compiled, CompileError> {
```

`CompileError` at `crates/crpg-game/src/compile.rs:31-45` has exactly four variants: `EngineVersion { text: String }` (35-38), `Load(DataError)` (40), `Invalid(Vec<Diagnostic>)` (42), `Pages(CampaignPagesError)` (44). Its `Display` (`compile.rs:47-71`) renders `engine version {text:?} does not parse`; delegates `Load`/`Pages` to the inner error; and renders `Invalid(d)` as `campaign refused: {count} error(s); first: {first Error}` where `count` filters `severity == Severity::Error` (55-66). `source()` returns the wrapped `DataError`/`CampaignPagesError` only (`compile.rs:73-81`).

`GameDefinition` at `crates/crpg-game/src/definition.rs:76-90` is immutable, constructed only by `compile` through `pub(crate) fn new` (`definition.rs:92-122`), with getters only (`definition.rs:124-207`): `identity`, `campaign`, `manifest`, `variables`, `pages`, `entry`, `area_bounds`, `placed_creatures`, `placed_creature`, `creature_spec`, `spec_tables`, `relations`, `seats`, `presentation`. `PageSet` is `pages: Vec<EventGraph>, quests: Vec<Quest>, subjects: SubjectIndex` with crate-private `new` and three getters (`definition.rs:41-74`). `GameIdentity` is `{ campaign: Ulid, version: String, digest: Digest }` (`definition.rs:17-26`); `Entry` is `{ world: Ulid, area: Ulid, spawn: Ulid, transform: Transform }` (`definition.rs:28-39`). `src/lib.rs:16-30` re-exports these items, `CONTENT_DIGEST_TAG`, `CampaignPagesError`, and defines `ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION")` (`lib.rs:30`).

### 2.2 The compile stages, in order

`crates/crpg-game/src/compile.rs:84-184`, verbatim stage comments and behavior:

1. **Stage 1** (`compile.rs:88-93`): parse `engine_version`; parse failure is `CompileError::EngineVersion { text }`.
2. **Stage 2** (`compile.rs:95-96`): `crpg_data::load_campaign(files, &version)`; failure is `CompileError::Load(e)`.
3. **Stage 3** (`compile.rs:98-106`): `crpg_data::validate(&loaded)` then `crpg_data::validate_runnable(&loaded)` appended; if any finding has `Severity::Error`, returns `CompileError::Invalid(findings)` with all findings so far.
4. **Stage 4** (`compile.rs:108-115`): `manifest(&loaded)` (first `Document::Campaign`, `compile.rs:186-196`), then `entry_findings` (`compile.rs:198-250`: `/entry/area` and `/entry/spawn` as `DiagnosticCode::ForeignReference`) and `override_findings` (`compile.rs:265-374`: P-2 `DiagnosticCode::UnknownOverrideField`, P-3 `DiagnosticCode::InvalidStatValue`). If `checks` is non-empty, stage-3 findings plus `checks` are returned as `CompileError::Invalid(findings)`.
5. **Stage 5** (`compile.rs:117-120`): `campaign_interpreter(&loaded, PageVocabulary::builtin()).map_err(CompileError::Pages)?`, then `drop(interpreter)`. No operation table, operation-id check, or `World`/`Graph` check exists in this stage (`compile.rs:117-120`; `docs/architecture/crpg-game.md:94-97`).
6. **Stage 6** (`compile.rs:122-183`): compute `content_digest(files, &loaded.documents)` and `GameIdentity`; build `Entry` with `spawn_transform` (`compile.rs:376-391`); loop over `loaded.documents.values()` collecting `Document::Variables` and `Document::World` variables into `variables`, `Document::Triggers` graphs into `pages`, `Document::Quest` into `quests`, `Document::Area` bounds into `area_bounds`, and skipping every other document kind including `Document::Actions` with `_ => {}` (`compile.rs:135-158`); build `SubjectIndex` (`compile.rs:159-160`), `PageSet`, placed creatures, relations, seats, presentation, `GameDefinition::new`, and return `Ok(Compiled { definition, findings })` (`compile.rs:161-183`).

### 2.3 Diagnostic/error type and codes

- `crpg_data::Diagnostic` (`crates/crpg-data/src/validation.rs:224-243`) has `file: Option<SourcePath>`, `pointer: String`, `severity: Severity`, `code: DiagnosticCode`, `message: String`, `suggested_fix: Option<String>`. `Severity` is `Error | Warning` (`validation.rs:26-33`).
- `DiagnosticCode` (`validation.rs:36-158`) has 58 variants; its snake-case spellings are `as_str` at `validation.rs:160-218`: `io`, `invalid_package_id`, `invalid_path`, `invalid_digest`, `malformed`, `unsupported_schema`, `layout`, `engine_incompatible`, `duplicate_id`, `package_kind_conflict`, `candidate_conflict`, `unresolved_package`, `invalid_lock`, `assets_lock_mismatch`, `duplicate_slug`, `dangling_reference`, `wrong_reference_kind`, `foreign_reference`, `aggregate_owner_mismatch`, `graph_port_mismatch`, `duplicate_graph_port`, `unreachable_node`, `quest_no_completion_path`, `missing_asset`, `missing_locale_key`, `value_type_mismatch`, `unknown_stat`, `missing_stat`, `invalid_stat_value`, `invalid_cost`, `unknown_pool`, `real_time_fields_without_round_ticks`, `unknown_kind`, `reserved_kind`, `duplicate_binding`, `unknown_outcome`, `unknown_tag`, `unknown_group`, `unknown_variant`, `format_mismatch`, `range_without_movement`, `unknown_override_field`, `override_type_mismatch`, `quest_move_not_allowed`, `invalid_action_call`, `seat_not_creature`, `missing_seat_plan`, `implicit_seat_plan`, `unsupported_trigger`, `unsupported_node`, `unknown_action`, `missing_subject`, `mixed_area_encounter`, `not_executed`, `several_start_encounters`, `content_limit`, `duplicate_namespace`, `duplicate_relation`.
- Compile's own stage-4 diagnostics emit only `ForeignReference` (`compile.rs:216`, `241`), `UnknownOverrideField` (`compile.rs:297`), and `InvalidStatValue` (`compile.rs:357`); stage 3 carries every `validate`/`validate_runnable` code unchanged (`compile.rs:99-100`). Compile reuses existing `crpg-data` codes and adds no code (`crates/crpg-game/AGENTS.md` rule at its diagnostic-code bullet; `compile.rs:216,297,357`). No `DiagnosticCode` variant names an operation or a variable scope (`validation.rs:38-158`).

### 2.4 What T193's tests pin (names, files)

All test names below are `#[test]` functions in the cited file at the cited line.

- `crates/crpg-game/tests/compile.rs`: `basic_compiles` (94), `digest_matches_the_framing_oracle` (139, pins `CONTENT_DIGEST_TAG == b"crpg.content-digest/1\n"` at 143), `equal_inputs_compile_equal` (148), `one_byte_moves_the_digest` (164), `excluded_kinds_do_not_move_the_digest` (192), `engine_text_must_parse` (215), `load_errors_pass_through` (231), `validation_errors_refuse` (272), `entry_must_hold_together` (385), `page_set_is_the_interpreters_input` (502; rebuilds `Interpreter::new` at 546-552 from the definition's pages/quests/subjects), `pages_stage_refuses_after_compile_checks` (561; edits a page call to `combat.use_ability`, pins `CompileError::Pages(CampaignPagesError::Pages([ProblemCode::Call(SignatureErrorCode::UnknownAction)]))` and pins stage 4 beating stage 5 at 588-617), `variables_in_key_then_authored_order` (621), `every_authoritative_kind_is_hashed` (661).
- `crates/crpg-game/tests/compile_contract.rs`: `c1_basic_compiles` (173), `c2_digest_matches_the_framing_oracle` (226), `c3_equal_inputs_compile_equal` (239), `c4_one_byte_moves_the_digest` (267), `c5_excluded_kinds_do_not_move_the_digest` (296), `c6_engine_text_must_parse` (325), `c7_load_errors_pass_through` (342), `c8_validation_errors_refuse` (370), `c9_entry_must_hold_together` (483), `c10_page_set_is_the_interpreters_input` (591), `c11_pages_stage_refuses_after_compile_checks` (634), `c12_variables_in_key_then_authored_order` (696), `c13_every_authoritative_kind_is_hashed` (729), `b5_entry_transform_is_the_spawn_placement_transform` (758), `b7_digest_hashes_raw_input_bytes` (816; whitespace-only input change moves the digest at 820-832), `b8_area_bounds_maps_every_area` (842), `b5_entry_area_is_checked_against_entry_world` (864).
- `crates/crpg-game/tests/overrides.rs`: `stat_override_fights_with_it` (34), `stat_override_on_a_record` (63), `faction_override_changes_side` (85), `model_override_compiles_with_a_warning` (162), `absent_stat_is_refused` (217), `unusable_stat_is_refused` (272), `spec_matches_todays_assembly` (305).
- `crates/crpg-game/tests/overrides_contract.rs`: `o1_stat_override_fights_with_it` (236), `o2_stat_override_on_a_record` (289), `o3_faction_override_changes_side` (318), `o4_model_override_compiles_with_a_warning` (394), `o5_absent_stat_is_refused` (477), `o5b_absent_stat_wins_over_unusable_value` (488), `o6_unusable_stat_is_refused` (525), `o6_p3_skips_non_base_int_declarations` (573), `o6_p3_names_first_ruleset_in_document_order` (618), `o7_spec_matches_todays_assembly` (666).
- `crates/crpg-game/tests/tables.rs`: `relation_table` (53), `seats` (114), `presentation` (216), `non_creature_placements` (261).
- `crates/crpg-game/tests/tables_contract.rs`: `t1_relation_table` (249), `t2_seats` (356), `t3_presentation` (463), `t4_non_creature_placements` (494).
- `crates/crpg-game/tests/hostility_spec.rs`: `relations_are_the_sim_table` (76), `the_spec_carries_the_definition_table` (88), `relations_stop_opposing_after_start` (119), `same_named_factions_stay_two_sides` (129).
- `crates/crpg-game/tests/hostility_spec_contract.rs`: `relations_are_the_sim_table_contract` (91), `the_spec_carries_the_definition_table_contract` (104), `relations_stop_opposing_after_start_contract` (118), `same_named_factions_stay_two_sides_contract` (144).
- `crates/crpg-game/tests/reexports.rs`: `walker_inputs_are_reexported` (9; pins `CAMPAIGN_LIMITS`, `campaign_document_path`, `DataError`, `ENGINE_VERSION`).
- `crates/crpg-game/tests/source_guard.rs`: `no_io_in_the_crate` (29; forbids `std::fs`, `std::net`, `std::process`, `std::io`, `File::`, `TcpStream`, `env::var` under `src/`, entries at 8-16).
- `crates/crpg-game/src/digest.rs`: `every_authoritative_kind_is_hashed` (109; asserts 23 document kinds and the excluded set `["AssetsLock", "CampaignLock", "Locale", "Ui"]` at 230-232).

## 3. Operations in the sim (T182)

### 3.1 Constants, operation value and refusals

`crates/crpg-sim/src/operation/mod.rs:35-46`:

- `COMBAT_USE_ABILITY: &str = "combat.use_ability"` (36), `COMBAT_END_TURN = "combat.end_turn"` (38), `COMBAT_STOP = "combat.stop"` (40), `REST_TAKE = "rest.take"` (43), `MAX_OPERATION_UNITS: u32 = 100_000` (46).
- `Operation` (`mod.rs:50-59`): `{ id: String, actor: EntityId, target: Option<EntityId>, args: BTreeMap<String, DataValue> }`; `Operation::call(&self) -> ActionCall` clones `id` into `action_id` and `args` (`mod.rs:61-69`).
- `Applied` (`mod.rs:71-78`): `Combat(Option<ActionOutcome>) | Done`.
- `HandlerRefusal` (`mod.rs:80-89`): `Combat(CombatError) | Rule(&'static str) | Budget`.
- `OperationRefusal` (`mod.rs:112-138`): `BadOperationId`, `UnknownOperation`, `Arguments(SignatureError)`, `CallTooLarge`, `Target`, `Precondition(HandlerRefusal)`, `Run(HandlerRefusal)`, `Budget`, `NotAllowedChange { store: Store }`, `Commit(HistoryError)`; `step()` maps them to steps 1,2,4,5,6,7 (`mod.rs:140-151`).
- `Store::ALL` has 15 stores (`context.rs:45-63`); `Scope` is `Campaign | Area | Encounter` (`context.rs:86-95`); `StoreSet` is a `u16` bitset (`context.rs:97-114`); `OperationContext` is `pub` and crate-constructed only (`context.rs:116-141`; `new` is `pub(crate)` at 133).

### 3.2 The built-in table

`crates/crpg-sim/src/operation/builtins.rs:146-183`, verbatim:

```rust
/// The built-in signatures and entries, ascending by id.
pub(super) fn builtin_table() -> Vec<(ActionSignature, Entry)> {
    let bare = |id: &str| ActionSignature {
        action_id: id.to_owned(),
        parameters: Vec::new(),
    };
    vec![
        (bare(COMBAT_END_TURN), Entry::Combat(CombatVerb::EndTurn)),
        (bare(COMBAT_STOP), Entry::Combat(CombatVerb::Stop)),
        (
            ActionSignature {
                action_id: COMBAT_USE_ABILITY.to_owned(),
                parameters: vec![ActionParameter {
                    name: ABILITY.to_owned(),
                    value_type: ValueType::ObjectRef,
                    required: true,
                }],
            },
            Entry::Combat(CombatVerb::UseAbility),
        ),
        (
            ActionSignature {
                action_id: REST_TAKE.to_owned(),
                parameters: vec![ActionParameter {
                    name: REST.to_owned(),
                    value_type: ValueType::ObjectRef,
                    required: true,
                }],
            },
            Entry::Handler(OperationHandler {
                target: TargetRule::Forbidden,
                changes: StoreSet::EMPTY.with(Store::Creatures),
                precondition: rest_precondition,
                run: rest_run,
            }),
        ),
    ]
}
```

So the four built-in ids are `combat.end_turn`, `combat.stop`, `combat.use_ability`, `rest.take`, in ascending order (`builtins.rs:152-182`; pinned by `crates/crpg-sim/src/operation/tests.rs:57-64`). Parameter names are `ABILITY = "ability"` and `REST = "rest"` (`builtins.rs:27,30`).

Target rules: `TargetRule` is `Forbidden | Required | Optional` (`crates/crpg-sim/src/operation/registry.rs:19-28`); `CombatVerb::target_rule` gives `UseAbility => Required`, `EndTurn | Stop => Forbidden` (`builtins.rs:78-84`); `rest.take` declares `Forbidden` (`builtins.rs:176`). `Entry` is `pub(crate)` (`registry.rs:55-60`), `Entry::target_rule` is private (`registry.rs:62-70`), and `CombatVerb` is `pub(crate)` (`builtins.rs:41-50`); `CombatVerb::target_rule` is `pub(crate)` (`builtins.rs:79`). `OperationRegistry` exposes `identity` (`registry.rs:167-169`), `signature(&self, id) -> Option<&ActionSignature>` (`registry.rs:171-174`), `ids()` (`registry.rs:176-179`), and `admit` (`registry.rs:188-190`) but no public per-id target rule.

### 3.3 The registry

`OperationRegistry` (`crates/crpg-sim/src/operation/registry.rs:72-77`):

```rust
#[derive(Debug, Clone)]
pub struct OperationRegistry {
    store: ActionSignatureStore,
    entries: BTreeMap<String, Entry>,
}
```

`OperationRegistry::new(bundle: Ulid, signatures: Vec<ActionSignature>, handlers: Vec<HandlerBinding>) -> Result<Self, RegistryError>` (`registry.rs:94-158`) puts `builtin_table()` first in the store and entries, counts built-ins toward `MAX_ACTION_SIGNATURES` (100-102), checks the id grammar (103-112), refuses engine namespaces via `id_namespace` + `is_engine_namespace` (113-120), refuses duplicate ids (121-130), checks handler/signature bijection (`HandlerWithoutSignature` 131-137, `SignatureWithoutHandler` 138-142), builds `ActionSignatureStore::new(bundle, all_signatures)` (143-151), and extends entries with handlers (152-156). `RegistryError` (`registry.rs:234-266`) variants: `TooManyOperations`, `BadOperationId { id }`, `EngineNamespace { id }`, `DuplicateId { id }`, `HandlerWithoutSignature { id }`, `SignatureWithoutHandler { id }`, `Signature(SignatureError)`. `OperationRegistry::builtins()` is `new(Ulid::from_u128(0), Vec::new(), Vec::new())` (`registry.rs:160-164`). `admit` checks grammar, registered entry, `store.write_call`, `MAX_OPERATION_CALL_BYTES`, and target rule in that order (`registry.rs:181-221`). The registry re-export is `crates/crpg-sim/src/lib.rs:68-72`.

### 3.4 What a signature is (argument kinds, result), verbatim

`crates/crpg-data/src/ir.rs:238-258`:

```rust
/// Schema-able declaration of an action's parameter surface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ActionSignature {
    /// Symbolic action vocabulary key.
    pub action_id: String,
    /// Parameters in declaration order.
    pub parameters: Vec<ActionParameter>,
}

/// Declarative action parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ActionParameter {
    /// Argument name.
    pub name: String,
    /// Accepted category.
    pub value_type: ValueType,
    /// Whether the caller must supply this argument.
    pub required: bool,
}
```

`ValueType` (`crates/crpg-data/src/types.rs:209-228`) is `Bool | Integer | Unsigned | Fixed | Text | ObjectRef | List | Map`. `DataValue` (`types.rs:163-186`) is `Bool(bool) | Integer(i64) | Unsigned(u64) | Fixed(Fx16_16) | Text(String) | ObjectRef(Ulid) | List(Vec<DataValue>) | Map(BTreeMap<String, DataValue>)`. `ActionSignature` carries no result type; a successful run's result is `Applied` (`operation/mod.rs:73-78`), and a failure is `OperationRefusal` (`operation/mod.rs:112-138`) or `RegistryError` for construction. `validate_call` (`crates/crpg-data/src/action_signatures.rs:605`) checks exact categories with no coercion and returns `&ActionSignature` or `SignatureError`; the error type is `SignatureError { code: SignatureErrorCode, pointer: String }` (`action_signatures.rs:158-163`) with codes `malformed`, `unsupported_version`, `invalid_identifier`, `duplicate_action`, `duplicate_parameter`, `revision_mismatch`, `bundle_mismatch`, `unknown_action`, `missing_argument`, `extra_argument`, `type_mismatch`, `limit_exceeded` (`action_signatures.rs:95-150`). Limits: `ACTION_BUNDLE_VERSION = 1`, `MAX_ACTION_SIGNATURES = 1024`, `MAX_ACTION_PARAMETERS = 32`, `MAX_ACTION_ID_BYTES = 128`, `MAX_ACTION_CALL_BYTES = 65_536`, `MAX_ACTION_BUNDLE_BYTES = 33_554_432`, `MAX_ACTION_VALUE_DEPTH = 32`, `MAX_ACTION_VALUE_NODES = 4096`, `MAX_ACTION_VALUE_STRING_BYTES = 4096` (`action_signatures.rs:33-49`). `ActionSignatureStore` is `{ identity: ActionBundleIdentity, signatures: BTreeMap<String, ActionSignature> }` (`action_signatures.rs:67-70`), and `ActionBundleIdentity` is `{ bundle: Ulid, revision: Digest }` (`action_signatures.rs:52-59`).

## 4. `crpg.actions/1`

### 4.1 Document types in `crpg-data` (T189)

`Document::Actions` is the `crpg.actions/1` variant (`crates/crpg-data/src/document.rs:596-598`; the `Document` enum uses `#[serde(tag = "schema", deny_unknown_fields)]` at `document.rs:526-529`). The types are `crates/crpg-data/src/actions.rs:20-69` (fields verbatim; doc comments and derives omitted):

```rust
pub struct ActionsDocument {
    pub note: Option<String>,
    pub namespace: String,
    pub actions: Vec<ActionSignature>,
    pub checks: Vec<ActionSignature>,
    pub operations: Vec<OperationSignature>,
    pub triggers: Vec<TriggerDeclaration>,
}

pub struct OperationSignature {
    pub action_id: String,
    pub target: OperationTarget,
    pub parameters: Vec<ActionParameter>,
}

pub enum OperationTarget {
    None,
    Optional,
    Required,
}

pub struct TriggerDeclaration {
    pub trigger_id: String,
}
```

All four derive `Serialize, Deserialize, JsonSchema` with `#[serde(deny_unknown_fields)]`; `OperationTarget` has `#[serde(rename_all = "snake_case")]`; `ActionsDocument` is at `actions.rs:21-37`, `OperationSignature` at `40-49`, `OperationTarget` at `52-61`, `TriggerDeclaration` at `64-69`. `OperationSignature::action_signature(&self) -> ActionSignature` clones id and parameters and drops `target` (`actions.rs:71-79`). `ActionsDocument::declares(&self, id)` is true for an id in `actions`, `checks`, or `operations` (`actions.rs:81-93`). `OperationTarget` has no conversion to `crpg_sim::TargetRule` anywhere in `crpg-data/src/actions.rs` (`actions.rs:1-183`).

### 4.2 How declared operations and signatures are written

The JSON shape follows from the serde attributes: the document envelope is `{"schema":"crpg.actions/1", ...}` (`document.rs:526-529`, `596-598`); `ActionsDocument` fields are `namespace`, `actions`, `checks`, `operations`, `triggers` (with optional `_note`) at `actions.rs:23-37`; an `actions` or `checks` entry is an `ActionSignature` `{action_id, parameters}` (`ir.rs:238-258`); an `operations` entry is `OperationSignature` `{action_id, target, parameters}` where `target` is `"none"`, `"optional"`, or `"required"` (`actions.rs:42-61`); a parameter is `ActionParameter` `{name, value_type, required}` with `value_type` one of the snake-case `ValueType` words (`ir.rs:248-258`, `types.rs:209-228`); a trigger entry is `{trigger_id}` (`actions.rs:64-69`). Schema mapping: `document_schema!(ActionsDocument, "crpg.actions/1", "actions.schema.json")` at `crates/crpg-data/src/schema.rs:145`.

Single-document rules (`actions.rs:95-183`, called from `validate_local` at `document.rs:643`) are read-time `Malformed` and first-failure-wins: namespace is `is_id_part` (1-32 bytes, lowercase/digit/underscore, first lowercase) and not in `ENGINE_NAMESPACES` (actions.rs:99-109); each of `actions`/`checks`/`operations`/`triggers` is `<= MAX_ACTION_SIGNATURES` (111-122); every callable id (`actions`, `checks`, `operations`) and trigger id is `is_operation_id` and its namespace equals `document.namespace` (124-156); no duplicate id within the callable lists or within triggers (158-165); then each of the `actions`, `checks`, and converted `operations` signature lists is passed to `ActionSignatureStore::new(Ulid::NIL, signatures)` and a refusal becomes `Malformed` (167-181).

### 4.3 Where the document is loaded and validated today

- Loader layout: `Document::Actions(_) => family(p, "actions/")` at `crates/crpg-data/src/loader.rs:246`.
- Read path: `read_document` parses, migrates, and calls `decode_current` (`document.rs:621-625`); `decode_current` calls `validate_local` (`document.rs:607-611`); `validate_local` dispatches `Document::Actions` to `validate_actions_local` (`document.rs:643`).
- Semantic path: `crpg_data::validate` (`validation.rs:1847`) calls `walk_namespaces` at `validation.rs:2263`; `walk_namespaces` reports `DuplicateNamespace` on every actions document after the first for its namespace in key order (`validation.rs:1732-1755`). The generic document loop deliberately does nothing else for `Document::Actions` (`validation.rs:2185-2186`).
- Runnable path: `validate_runnable` (`runnable.rs:450`) builds `packages: BTreeMap<&str, &ActionsDocument>` from the first actions document per namespace in key order (`runnable.rs:479-487`); for `NodeBody::Action` and `NodeBody::Check` it treats an id as known if its namespace has a package that `declares` it, or if no package claims the namespace and the id is in `EXECUTABLE_SET.actions`/`.checks` or its namespace is an engine namespace (`runnable.rs:559-590`); unknown otherwise is `DiagnosticCode::UnknownAction` at `/call/action_id` (`runnable.rs:575-588`).
- `crpg-game::compile` does not read `ActionsDocument` at all today: the stage-6 match skips it via `_ => {}` (`compile.rs:139-158`), and no other function in `crates/crpg-game/src/` names `Actions` or `ActionsDocument`.

## 5. Page calls

### 5.1 `PAGES_CALL_OPERATIONS` (T187b): definition and every use

Definition, `crates/crpg-script/src/pages.rs:30-32`, verbatim:

```rust
/// Whether a page action may call an operation (ADR-0039 A3.8). `false`
/// until F0i; `crpg-game`'s compile reads it (F0j-2).
pub const PAGES_CALL_OPERATIONS: bool = false;
```

Re-exported at the crate root: `crates/crpg-script/src/lib.rs:32-35` (`pub use pages::{... PAGES_CALL_OPERATIONS}` at 33-35). Every occurrence in code outside docs/BRIEF:

- Definition `crates/crpg-script/src/pages.rs:32`.
- Re-export `crates/crpg-script/src/lib.rs:34`.
- Test import and assertion `crates/crpg-script/tests/executable_set.rs:12` and `:163` (`assert!(!std::hint::black_box(PAGES_CALL_OPERATIONS));`).
- No production read anywhere in `crates/` (grep over `crates/` and `apps/` finds only the three lines above and the docs/AGENTS references `crates/crpg-script/AGENTS.md:21,146` and `docs/architecture/crpg-script.md:176`).

### 5.2 How a page names a call today

- A page is a `crpg.triggers/1` graph (`EventGraph`, `crates/crpg-data/src/ir.rs:10-37`); nodes hold `NodeBody` (`ir.rs:139-190`). Two node bodies name a call: `NodeBody::Action { call: ActionCall }` (`ir.rs:146-149`) and `NodeBody::Check { call: ActionCall }` (`ir.rs:186-189`). `ActionCall` is `{ action_id: String, args: BTreeMap<String, DataValue> }` (`ir.rs:228-236`).
- `crpg-script` validates each call against the `PageVocabulary` stores: `check_node` sends `NodeBody::Action` to `check_call(gid, j, call, vocabulary.actions(), quest_rules)` and `NodeBody::Check` to `vocabulary.checks()` (`interpreter.rs:591-612`); `check_call` calls `store.validate_call(store.identity(), call)` and returns `ProblemCode::Call(error)` with pointer `/nodes/{j}/body/call{error.pointer}` on failure (`interpreter.rs:615-634`), then applies the two quest-specific argument rules for `quest.set`/`quest.is` only (`interpreter.rs:634-661`).
- `PageVocabulary` (`pages.rs:110-120`) holds `actions: ActionSignatureStore`, `checks: ActionSignatureStore`, `effect_handlers: BTreeMap<String, EffectHandler>`, `check_handlers: BTreeMap<String, CheckHandler>`. `PageVocabulary::builtin()` is `new(Vec::new(), Vec::new())` (`pages.rs:192-196`); `new` starts from `crpg_data::page_actions()` (`quest.set` only, `ir.rs:277-281`) and `page_checks()` (`quest.is` only, `ir.rs:283-287`), extends with bindings, constructs both `ActionSignatureStore`s, and inserts the built-in handlers plus extra handlers (`pages.rs:207-239`). `effect_handler`/`check_handler` index those maps with `.expect("startup binds every declared action")` / `.expect("startup binds every declared check")` (`pages.rs:250-264`); the only `EffectHandler`/`CheckHandler` types are `fn(&PageContext, &ActionCall) -> Result<Vec<PageEffect>, HandlerError>` and `-> Result<bool, HandlerError>` (`pages.rs:69-74`).
- The only page effect vocabulary is `PageEffect::SetQuestState { quest, state }` (`pages.rs:35-45`); there is no `PageEffect::Operation` at this base. During `advance`, `NodeBody::Check` calls `self.vocabulary.check_handler(&call.action_id)` (`interpreter.rs:1012-1022`) and `NodeBody::Action` calls `self.vocabulary.effect_handler(&call.action_id)` (`interpreter.rs:1038-1045`); effects are applied only by `apply_effect`, which has one arm `PageEffect::SetQuestState` (`interpreter.rs:1135-1174`).

### 5.3 Executable set and `not_executed` rows (T187a)

- `ExecutableSet` is `{ triggers, nodes, actions, checks }` (`crates/crpg-data/src/ir.rs:290-301`); `EXECUTABLE_SET` is `triggers: &["death", "quest_state_change"]`, `nodes: &["action", "check", "wait"]`, `actions: &[QUEST_SET]`, `checks: &[QUEST_IS]` (`ir.rs:303-309`). `ENGINE_NAMESPACES` is `["area", "check", "combat", "create", "dialogue", "item", "level", "party", "quest", "rest", "var"]` (`ir.rs:311-315`). `ENGINE_NAMESPACES`, `EXECUTABLE_SET` and `NOT_EXECUTED` are re-exported at the crate root through the module glob re-exports (`crates/crpg-data/src/lib.rs:22-44`).
- `EXECUTABLE_SET` is enforced by `validate_runnable`: unsupported trigger kind is `UnsupportedTrigger` at `/entry/kind` (`runnable.rs:497-509`), unsupported node kind is `UnsupportedNode` at `/body/kind` (`runnable.rs:543-558`), and action/check ids are judged by `UnknownAction` as quoted in 4.3 (`runnable.rs:559-590`). The script pin test is `crates/crpg-script/tests/executable_set.rs:59-164` (`executable_set_matches_the_interpreter`): it checks every `Trigger` and `NodeBody` variant's kind word against interpreter acceptance (`63-135`), checks `vocabulary.actions()` equals `EXECUTABLE_SET.actions` and `vocabulary.checks()` equals `EXECUTABLE_SET.checks` (`149-160`), and asserts `PAGES_CALL_OPERATIONS` is `false` (`163`).
- `Condition` (`runnable.rs:35-53`) is `Present | NonEmpty | In(&[&str]) | NotIn(&[&str]) | RefersTo(&[ObjectKind]) | AfterFirst | PlacementPrefabIn(&[ObjectKind])`. `NotExecutedRow` (`runnable.rs:56-73`) is `{ family: &'static str, pattern: &'static str, condition: Condition, status: &'static str, owner: &'static str }`. `NOT_EXECUTED` is the 34-row table at `runnable.rs:74-315`. `not_executed_findings(campaign, rows) -> Vec<Diagnostic>` is at `runnable.rs:400-444`; `validate_runnable` appends `not_executed_findings(campaign, NOT_EXECUTED)` at `runnable.rs:656` before sorting (`runnable.rs:657-661`).
- Rows concerning operations: none of the 34 rows names `crpg.actions`, a page action id, or an operation id (`runnable.rs:74-315`). The only row about graph execution is `crpg.graph` at `runnable.rs:270-276` (`pattern: ""`, `status: "a standalone graph never runs; pages run only from an area's triggers"`, owner `F15`). The variable-scope rows affecting page locals are `crpg.triggers` `/graphs/*/locals/*/scope` at `runnable.rs:145-151` (world/graph), `166-172` (campaign), `187-193` (area); the corresponding `crpg.world` and `crpg.variables` rows are `131-137`, `138-144`, `152-158`, `159-165`, `173-179`, `180-186`.

## 6. Variables by scope

### 6.1 Scopes and declarations

`VariableScope` (`crates/crpg-data/src/types.rs:230-242`):

```rust
#[serde(rename_all = "snake_case")]
pub enum VariableScope {
    Campaign,
    World,
    Area,
    Graph,
}
```

(serde derives and `rename_all` at `types.rs:230-233`; variants at 235-241). `VarDecl` (`types.rs:244-260`) is `{ name: String, value_type: ValueType, default: DataValue, scope: VariableScope, replicated: Option<bool> }` with `deny_unknown_fields`; `replicated` is optional-missing (`#[serde(default, skip_serializing_if = "Option::is_none")]`, `types.rs:258-259`), and `is_replicated()` is `self.replicated == Some(true)` (`types.rs:262-266`).

Declaration sites:

- `Document::World(World)` has `variables: Vec<VarDecl>` (`crates/crpg-data/src/document.rs:88-106`, field at 104-105).
- `Document::Variables(VariablesDocument)` is `crpg.variables/1` (`document.rs:584-585`), with `campaign: Ulid` and `variables: Vec<VarDecl>` (`document.rs:506-518`, field at 514-515).
- `EventGraph.locals: Vec<VarDecl>` (`crates/crpg-data/src/ir.rs:35-36`), used by both `Document::Triggers(TriggersDocument)` graphs (`document.rs:477-488`) and `Document::Graph(EventGraph)` standalone graphs (`document.rs:557-559`).

### 6.2 Validation and definition handling today

- Type check: `walk_var` (`crates/crpg-data/src/validation.rs:591-617`) checks only that the default value matches the declared `value_type` and emits `DiagnosticCode::ValueTypeMismatch` at `/default`; it does not inspect `decl.scope`. It is called for `World.variables` (`validation.rs:1981-1983`), `VariablesDocument.variables` (`validation.rs:2179-2183`), and every graph's `locals` (`validation.rs:2370-2372`).
- `not_executed` warnings: `World`, `VariablesDocument` and `triggers` locals with scope `"world"` or `"graph"` get `world and graph variables have no store` (owner `none`) at `runnable.rs:131-151`; campaign-scope rows are `runnable.rs:152-172` (owner `F0c-1`); area-scope rows are `runnable.rs:173-193` (owner `F4`).
- `compile` copies `Document::Variables` and `Document::World` declarations into `GameDefinition.variables` in document key then authored order (`compile.rs:135-146`; getter `definition.rs:139-142`) and collects trigger graphs into `PageSet` (`compile.rs:147-149`) but does not collect `EventGraph.locals` into `variables` and applies no scope refusal (`compile.rs:139-158`). The existing test `variables_in_key_then_authored_order` puts a `VariableScope::Campaign` pair in `variables` and one `VariableScope::World` in the world and asserts the combined order (`compile.rs:621-659`).

### 6.3 Where a page or condition can name a variable today

- `NodeBody::Condition { expr: String }` (`crates/crpg-data/src/ir.rs:140-145`) and `NodeBody::Branch { expr: String, cases: Vec<DataValue> }` (`ir.rs:150-155`) carry expressions only as opaque `String` text; the doc comment at `ir.rs:133` says "Stored operation; expressions remain opaque until later compilation." No lexer, parser, or identifier resolver for `expr` exists in `crpg-data` or `crpg-script` (grep for `VariableScope`/`VarDecl`/`locals` across `crates/crpg-script/src` finds none).
- A call's arguments are `BTreeMap<String, DataValue>` (`ir.rs:228-236`); `DataValue` has no variable-reference variant (`types.rs:163-186`). `CallScript` and `CallGraph` args are likewise `DataValue` maps (`ir.rs:170-184`).
- The interpreter's state is only pages, quests, subjects and `PageVocabulary` (`crates/crpg-script/src/interpreter.rs:283-290`); it reads no variable declaration and no variable store. The only occurrences of variable declarations in `crpg-script` are empty `locals: Vec::new()` literals in tests (`crates/crpg-script/tests/interpreter_contract.rs:602`, `crates/crpg-script/tests/support/mod.rs:169`).
- Thus at this base the only places `VariableScope::World` or `VariableScope::Graph` appear are declarations (`World.variables`, `VariablesDocument.variables`, `EventGraph.locals`); no page node, condition, branch, or call argument syntax references a declared variable name.

## 7. Interpreter build

### 7.1 Constructor and inputs

`crates/crpg-script/src/interpreter.rs:283-290`, verbatim:

```rust
/// The frozen interpreter: compiled pages, quest rules, subject index and
/// vocabulary. Constructed only by [`Interpreter::new`]; there is no mutator.
pub struct Interpreter {
    pages: Vec<Page>,
    quests: BTreeMap<Ulid, Quest>,
    subjects: SubjectIndex,
    vocabulary: PageVocabulary,
}
```

`Interpreter` has no `#[derive(Clone)]` (`interpreter.rs:283-285`) and no other constructor or mutator. `Interpreter::new` (`interpreter.rs:665-761`, signature at 675-680):

```rust
pub fn new(
    pages: Vec<EventGraph>,
    quests: &[Quest],
    subjects: SubjectIndex,
    vocabulary: PageVocabulary,
) -> Result<Self, Vec<PageProblem>> {
```

It validates duplicate graph/quest ids, checks each page's nodes, trigger, edges through `check_page` (`interpreter.rs:1179`), and returns `Vec<PageProblem>` sorted by `(object, pointer)` if non-empty (`interpreter.rs:746-760`). `SubjectIndex::new` takes `Vec<PlacementFacts>` and refuses duplicate placements (`interpreter.rs:125-145`). The only registry-like input is `PageVocabulary` (two `ActionSignatureStore`s plus handler maps, `pages.rs:110-120`); no operation registry or `OperationRegistry` is passed to `Interpreter::new` (`interpreter.rs:675-680`). `PageVocabulary::builtin()` is the built-ins-only constructor (`pages.rs:192-196`); `PageVocabulary::new` is called only in tests (`crates/crpg-script/tests/interpreter.rs:153,168,203,1819,1837,1875`, `interpreter_contract.rs:118,160,176,1417,1431,2041,2050,2165,2181`).

`campaign_interpreter(campaign: &LoadedCampaign, vocabulary: PageVocabulary) -> Result<Interpreter, CampaignPagesError>` (`crates/crpg-script/src/campaign.rs:79-102`) builds `SubjectIndex` from `campaign_placement_facts` (refusing `DuplicatePlacement`), collects every `Document::Triggers` graph and `Document::Quest` in document key order, and calls `Interpreter::new(pages, &quests, subjects, vocabulary)` at `campaign.rs:101`.

### 7.2 Every caller

Production code:

- `crates/crpg-script/src/campaign.rs:101` — `Interpreter::new` inside `campaign_interpreter` (the only production `Interpreter::new` call).
- `crates/crpg-game/src/compile.rs:118-120` — `campaign_interpreter(&loaded, PageVocabulary::builtin())` in compile stage 5.
- `crates/crpg-godot/src/core/mod.rs:932-935` — `crpg_script::campaign_interpreter(&loaded, crpg_script::PageVocabulary::builtin())`; the result is bound by `host.bind_event_pages(prefix.pages, crpg_script::Limits::DEFAULT)` at `crates/crpg-godot/src/core/mod.rs:640` and again at `:752`.
- `crates/crpg-server/src/host.rs:1227-1238` — `Host::bind_event_pages(&mut self, interpreter: crpg_script::Interpreter, limits: crpg_script::Limits) -> Result<(), HostError>` stores the interpreter; no server production file calls `Interpreter::new` or `campaign_interpreter`.
- `crates/crpg-cli/src/` — no occurrence of `Interpreter::new`, `campaign_interpreter`, or `crpg_script::Interpreter` (grep over `crates/crpg-cli/src` and `apps`).

Tests and test support (all `Interpreter::new`/`campaign_interpreter` call sites):

- `crates/crpg-game/tests/compile.rs:546-552` (`Interpreter::new`), `crates/crpg-game/tests/compile_contract.rs:617-624` (`Interpreter::new`).
- `crates/crpg-godot/src/core/tests/pages.rs:142` (`campaign_interpreter`).
- `crates/crpg-script/tests/campaign_pages.rs:104,108,307,318`; `campaign_pages_contract.rs:194,198,352,407,619,631`; `executable_set.rs:49` (helper `start` at 48-50, called at 59); `interpreter.rs:364,447,817,834,864,909,936,963,981,1684,1720,1736,1753,1777,2071,2088,2106,2255`; `interpreter_contract.rs:552,604,611,617,631,783,1461,1482,1509,1586,1609,1623,1633,2201`; `support/mod.rs:242`.
- `crates/crpg-server/src/host/tests/g04_event_pages.rs:66`; `crates/crpg-server/tests/host_pages.rs:137`; `crates/crpg-server/tests/host_pages_contract.rs:133`; `crates/crpg-server/tests/host_script_state.rs:322`.

## 8. Dependency edges

`crates/crpg-game/Cargo.toml:7-18`, verbatim:

```toml
# T193 (ADR-0039 A3.2, row F0j-1; edges approved at H-dep with T193).
# Internal path crates only, default features, no external crate.
[dependencies]
# Ulid and Fx16_16 (the stat override's raw value).
crpg-core = { path = "../crpg-core" }
# Documents, load_campaign, validate, validate_runnable, seat_plan,
# asset_digest, pointer_tokens; the re-exported classifier and limits.
crpg-data = { path = "../crpg-data" }
# EncounterSpec, CreatureSpec, PlacementAndArea, Side: what specs are.
crpg-sim = { path = "../crpg-sim" }
# campaign_interpreter, SubjectIndex, PageVocabulary: judging the pages.
crpg-script = { path = "../crpg-script" }
```

There are no `[dev-dependencies]` or other dependency sections in `crates/crpg-game/Cargo.toml` (`Cargo.toml:1-18`). `tools/lint/deps.py:54-55`, verbatim:

```python
    # ADR-0039 A3.2 (T193): the game definition; I/O-free, below the server.
    "crpg-game":      ({"crpg-core", "crpg-data", "crpg-rules", "crpg-sim", "crpg-script"}, set()),
```

`crpg-game` is in `IO_FREE_CRATES` (`tools/lint/deps.py:83-89`, entry at line 88). The `ALLOWED` row permits `crpg-rules` but the manifest does not list it (`deps.py:55` vs `Cargo.toml:10-18`); `crates/crpg-game/AGENTS.md` names the manifest edges as `crpg-core`, `crpg-data`, `crpg-sim`, `crpg-script` and forbids a `crpg-testkit` dev edge.

Facts about edges F0j-2's items need:

- Built-in signatures: `crpg_sim::OperationRegistry::builtins()` is public and re-exported (`crates/crpg-sim/src/operation/registry.rs:160-164`; `crates/crpg-sim/src/lib.rs:68-72`), with public `signature` and `ids` (`registry.rs:171-179`). `crpg-game` already has the `crpg-sim` edge (`Cargo.toml:16`).
- Declared operation signatures: `ActionsDocument`, `OperationSignature`, `OperationTarget`, `ActionParameter`, `ActionSignature`, `ValueType` are public `crpg-data` exports (`crates/crpg-data/src/actions.rs:20-79`, `crates/crpg-data/src/ir.rs:238-258`, `crates/crpg-data/src/types.rs:209-228`, re-exported via `crates/crpg-data/src/lib.rs:28-44`). `crpg-game` already has the `crpg-data` edge (`Cargo.toml:14`).
- `PAGES_CALL_OPERATIONS`: public from `crpg-script` at `crates/crpg-script/src/lib.rs:34`; `crpg-game` already has the `crpg-script` edge (`Cargo.toml:18`).
- Built-in target rules: no public sim accessor returns a registered entry's `TargetRule` (`Entry` is `pub(crate)` at `registry.rs:55`; `Entry::target_rule` is private at `registry.rs:62-70`; `CombatVerb` and its `target_rule` are `pub(crate)` at `builtins.rs:41-50,79`). The only public per-id view is `ActionSignature`, which has no target field (`ir.rs:241-246`; `registry.rs:171-174`).
- No new edge is needed to read the existing built-ins, declared signatures, or `PAGES_CALL_OPERATIONS` from `crpg-game`; the manifest has `crpg-core`, `crpg-data`, `crpg-sim`, `crpg-script` (`Cargo.toml:10-18`) and `ALLOWED` permits those plus `crpg-rules` with an empty dev set (`deps.py:55`). `crpg-rules` is not in the manifest; any use of `crpg-rules` from `crpg-game` would need that manifest edge (`Cargo.toml:10-18`). `crpg-game` has no manifest edge to `crpg-testkit` and `ALLOWED` excludes it via the empty dev set (`deps.py:55`).

## 9. Risks

- **Built-in table drift:** `crpg-game` would hold its own signature/target table while the sim's built-ins are defined at `crates/crpg-sim/src/operation/builtins.rs:146-183` (ids at `operation/mod.rs:35-43`, table test at `operation/tests.rs:57-64`, registered first in the store/entries at `operation/registry.rs:99-102,143-151`); the two can disagree.
- **Target rules are not publicly readable from the sim:** `Entry`, `Entry::target_rule`, `CombatVerb`, and `CombatVerb::target_rule` are private or `pub(crate)` (`registry.rs:55-70`; `builtins.rs:41-50,78-84`), while `OperationRegistry::signature`/`ids` return only id+parameters (`registry.rs:171-179`; `ir.rs:241-246`); a `crpg-game` table cannot obtain `combat.use_ability`/other target rules through the public `crpg-sim` API without a new public accessor or a duplicated rule.
- **Two target-rule vocabularies:** `OperationTarget` (`actions.rs:51-61`) and `TargetRule` (`registry.rs:19-28`) are distinct enums with no conversion helper in `crpg-data` or `crpg-game` (`actions.rs:1-183`; `crates/crpg-game/src/` has no occurrence of `OperationTarget`).
- **Engine-namespace acceptance gap:** `crpg_data::validate` accepts any page call in an engine namespace (`runnable.rs:564-590`, namespace list `ir.rs:311-315`), while compile stage 5's built-in `PageVocabulary` has only `quest.set`/`quest.is` (`pages.rs:192-239`), so a page call in an engine namespace like `combat.use_ability` is refused today as a stage-5 `SignatureErrorCode::UnknownAction` (`compile.rs:118-120`; pinned by `crates/crpg-game/tests/compile.rs:561-617`); any compile-side operation check changes which stage refuses such ids.
- **Digest bytes:** `content_digest` hashes raw input bytes of every document for which `in_content_digest` is true (`crates/crpg-game/src/digest.rs:17-49,51-71`), including `Document::Actions`, `Document::Triggers`, `Document::Variables` and `Document::World` (digest.rs:19-44); the tag is `b"crpg.content-digest/1\n"` (`digest.rs:11`) and is pinned by `crates/crpg-game/tests/compile.rs:143`; changing the tag/framing or the included document set moves every digest and breaks the framing oracles (`tests/compile.rs:40-52,139-144`; `tests/compile_contract.rs:226-238,816-837`; unit exhaustive test `digest.rs:109-232`).
- **New diagnostic codes:** `DiagnosticCode` is owned by `crpg-data` (`crates/crpg-data/src/validation.rs:38-158`) and has no variant naming an unknown operation id or a `World`/`Graph` variable-scope refusal; compile's own checks currently reuse existing codes only (`compile.rs:216,241,297,357`), so a new refusal needs either reuse of an existing code or a `crpg-data` edit outside `crpg-game`.
- **Stage-order findings:** compile reports stages in fixed order and stage 3 errors preempt stage 4, which preempts stage 5 (`compile.rs:98-120`); `crates/crpg-game/tests/compile.rs:588-617` pins stage 4 beating stage 5, so adding operation/variable checks in the wrong stage changes returned `CompileError` and finding order.
- **Variable declarations not fully collected in the definition:** compile copies `Document::Variables` and `Document::World` variables (`compile.rs:141-146`) but not `EventGraph.locals` (`compile.rs:147-149`; `ir.rs:35-36`), so a compile-side check over `definition.variables()` alone does not see graph-local declarations.
- **No new dependency edge exists today for rules:** `crpg-game`'s manifest lists `crpg-core`, `crpg-data`, `crpg-sim`, `crpg-script` (`Cargo.toml:10-18`) while `tools/lint/deps.py:55` also allows `crpg-rules`; any use of `crpg-rules` from `crpg-game` would need the manifest edge, and no `crpg-game -> crpg-testkit` edge is allowed (`deps.py:55` empty dev set; `crates/crpg-game/AGENTS.md`).
- **`PAGES_CALL_OPERATIONS` has no production reader:** it is `false` at `crates/crpg-script/src/pages.rs:32` and only asserted in a test (`crates/crpg-script/tests/executable_set.rs:163`); compile currently never imports or reads it (`compile.rs:6-13` imports only `campaign_interpreter`, `campaign_placement_facts`, `CampaignPagesError`, `PageVocabulary`, `SubjectIndex`), so the gate is absent until added.

## Agent log

- 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T194-facts · Recorded the F0j-2 fact pack at base a0802f2 so the T194 contract writer has exact file:line facts for the operation table, `PAGES_CALL_OPERATIONS`, variable scopes, interpreter build and dependency edges.
