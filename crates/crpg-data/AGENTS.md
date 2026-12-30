# crpg-data — agent contract

Read the root rules and [T010](../../tasks/T010.md), the binding initial API and
acceptance contract. Architecture: [crpg-data](../../docs/architecture/crpg-data.md).
This document describes the verified T010 implementation plus the T011a
semantic-validation layer and the T012a migration framework; results live in
T010, [T011a](../../tasks/T011a.md) and [T012](../../tasks/T012.md).

## Public surface

Public modules `types`, `ir`, `document`, `canonical`, `package`, `loader`,
`schema`, `error`, `validation`, `migrations`, `introspection`,
`action_signatures` (T029a), `pointer_edit` (T058a), `runnable` (T186),
`condition` (T171a1a), `equipment` (T171a1b/c), `rest` (T171a1d), `grant`
(T171a2a/b), `progression` (T171a2c), `creation` (T171a2d), `damage` (T171a3b)
and `reaction` (T171a3c) re-export their public items at the root. T010 lists every required model, field and variant.
Operations are `read_document`, `write_document`, `canonical_json`,
`generated_schemas`, `resolve_packages`, `asset_digest`, `assets_lock_digest`,
`make_campaign_lock`, both lock read/write pairs, `load_campaign`,
`serialize_campaign`, plus T011a's `validate`, `validate_files`,
`diagnostic_for_data_error`, and `campaign_document_path` with the `Diagnostic`,
`DiagnosticCode`, and `Severity` model, plus T012a's `SchemaVersion` with
`schema_versions` and `migrate_document`, plus T013a's `explain_object` returning
canonical report bytes, plus T058a's `PointerEdit`, `PointerEditError`,
`MAX_EDIT_POINTER_BYTES`, `pointer_tokens`, `edit_document` and
`campaign_index`, plus T053a's `Subject`, `NodeBody::Check`, `QUEST_SET`,
`QUEST_IS`, `page_actions` and `page_checks`, plus T103a's `JsonValue`,
`parse_json` (the public strict scanner that keeps a fraction literal as
`JsonValue::Decimal`) and `ObjectKind::word`/`from_word` over the private
inventory's one kind table, plus T188's `CampaignLimits`, `CAMPAIGN_LIMITS`,
`ContentLimit` and `load_campaign_with_limits` from `loader`. Primitive
newtypes expose validated parsing plus their prescribed accessors. Do not
extend the surface casually.

## Wire and validation traps

- One schema-tagged object per document; most families stay at version 1
  while `crpg.item` is at version 2 behind the single `1 -> 2` tag-only edge,
  `crpg.quest` is at version 2 (T167c: transition `condition` becomes a
  `_note`; `Quest::allows_move` is the one move rule) and `crpg.placements` is
  at version 2 (T167d: `overrides` are plain values keyed by an
  object-relative JSON Pointer; `Placement::effective_tags` is the one
  tag rule).
  Placement and ActionSignature are embedded schema roots, not document kinds.
  Per-type steps are private `fn v1_to_v2` mutations; one sorted registry backs
  both dispatch and `schema_versions`, with no caller registration.
- Reject unknown fields. Only `_note` (and the optional-missing `effect`,
  `natural_die`, `round_ticks`, `recovery_ticks`, `repeats_in_real_time`,
  `derived`, `initiative`, `bonus_stats`, `range`, damage `dice` and `route`, `grants`,
  `creature_persistence`, `late_join`, `effects_on_exit`, `movement` and its
  `measure`, encounter `respawns` and `engage`, the prefab `model` of
  creature, item and prop, a placement's `tags`, a `death` trigger's `subject`
  a `quest_state_change` trigger's `quest` and `state`, the campaign's `players`
  and a variable declaration's `replicated`, the effect `lifetime` and modifier
  `condition`, item `equip`, creature `equipped`, ruleset `slots`, `item_totals`,
  `rests`, `options`, `choices`, `progressions`, `creation` and `damage_routes`, ability
  `item_costs`, `target_bonus_stats` and `reaction`, and the optional members of the `condition`, `equipment`, `rest`,
  `grant`, `progression` and `creation` shapes) may
  be missing; other nullable fields
  need a required-nullable serde helper and matching schema required annotation.
- A field may join a family at its current version, with no tag change and no
  migration edge, when (i) it is optional-missing, (ii) absence means exactly
  the behaviour before the field existed, and (iii) every existing document
  decodes to the same value with an unchanged canonical encoding (T136a). An
  additive enum variant is the same rule: no existing document can hold it, so
  it joins at the current tag (T136b, D32c).
- Core ULID aliases and overflow rules govern input; output is uppercase.
  Fixed point is raw signed 32-bit integers. Use data-local schema surrogates
  for core/semver fields, including nested collections; never edit core.
- Tagged values and IR preserve ordered arrays. Do not persist interned handles.
- Canonical JSON sorts keys recursively regardless of feature unification,
  uses two spaces and exactly one LF, and rejects non-integer numeric forms.
  Reject duplicate keys before constructing an ordinary JSON value.
- Read order: syntax/duplicates/numbers; envelope; current tag or complete
  registered chain with per-step tag postconditions; typed fields; lock-local
  invariants. Loader whole-input order: limits; case collisions/required files;
  lexical reads including migrations; layout; engine; duplicate-free index;
  package coverage; digest. Writer shares layout/local/index/lock checks but
  has no engine check. Migration never erases engine requirements and never
  repairs locks; `migrate_document` clones then publishes, validates current
  input without rewriting, and stays idempotent.
- Resolver checks requirement kinds, then all candidate conflicts (including
  unused entries), then resolves package-id order. Semver precedence ties use
  lexically greatest complete version text. Never silently sort lock arrays.
- Object ids, package coordinates, and logical paths are different authorities.
  Caller-mutable index entries must not influence output or bypass validation.
- Never read or parse a document before the limits phase; a caller-built map
  is untrusted. The whole-input limits check runs first in key order, and a
  set past `CAMPAIGN_LIMITS` (or caller limits) is `DataError::Limit` naming
  the limit, its max and the crossing path.
- No filesystem access in the library; generation example owns I/O. No builds
  or tests may rewrite schema/fixture baselines. Drift compares exact bytes.
- Internally `kind`-tagged enums (`Trigger`, `Subject`, `NodeBody`, `Port`, `DialogueBody`)
  use hand-written `Deserialize` impls enforcing exact key sets per variant.
  Derived `deny_unknown_fields` ignores extra fields on unit variants such as
  `{"kind":"end","extra":0}`; keep the manual impls and the unknown-field tests
  that pin them. `Serialize`/`JsonSchema` stay derived so schemas keep
  `additionalProperties: false`.
- Semantic validation is collected and positioned, never fail-fast: rebuild
  occurrence/ownership tables from `documents` in lexical-path, authored order
  and ignore the caller-mutable index entirely. Sort findings by file, pointer,
  code, severity, message, fix; emit at most one diagnostic per reference and
  never judge an edge port or reachability from an unresolved endpoint.
  Aggregate owners get one specialized check, never a generic reference too.
- `campaign_document_path` shares the loader's `family`/`area_file`/
  `locale_shape` predicates; a second path-family list is a drift defect.
  Classifier rejections stay `invalid_path` through `diagnostic_for_data_error`;
  `io` belongs to filesystem-owning callers only.
- Introspection shares one private `inventory` for identity locations, typed
  traversal, and pointer construction with validation and the loader; a second
  reference-field list is a drift defect. `explain_object` reuses the writer's
  structural check with writer precedence, rebuilds locations without trusting
  the index, extracts the current canonical subtree (root keeps its envelope,
  nested keeps its shape), and orders edges by `(file, pointer, target)`
  lexically. Sources are nearest-enclosing ids (null outside identified
  objects); only absent identities have null target locations. Null optionals
  contribute no edge; never scan strings for ULIDs. No CLI semantics here:
  id-text parsing and `None` exit treatment belong to T013.
- Fixture and snapshot bytes are read-only in tests: `one_area_one_creature`
  validates to zero diagnostics, `broken_references` to exactly its 14
  checked-in findings, and `expected.json` lists exactly three roots including
  clean `migration_v1/campaign` for T011b's generic gate. Author
  `migration_v1/expected.json` and `migrations.json` through production writers
  and review the item tag-only diff; verify goldens by exact byte comparison,
  never by computing from actuals. Superseded edges would keep immediate
  oracles under `migration_steps/<type>/<from>-to-<to>.json`, never as new
  campaign roots. Never bless, rewrite, or invent a normal case for the
  snapshot comparison. Introspection expected reports/edges are independently
  authored with the same no-bless rule; missing fixtures fail hard.
  `tests/fixtures/compile_expected.json` and the `*.compile.json` snapshots are
  what `crpgc validate` (compile) prints per root (T199b); `expected.json` stays
  `validate_files`' manifest and the migration gate's.

## Scope and dependencies

One task, this crate only, with T010's explicit schema/lockfile/docs exceptions.
Only internal dependency: core. Approved external dependencies: workspace serde,
serde_json, blake3; schemars 1 with default features off and derive/std; semver 1
with serde; dev-only workspace proptest. Policy remains unchanged.
Keep unsafe forbidden and missing docs warned; document every public item.
Use ordered tree collections and integer/core values throughout source, examples,
tests and doctests. No floating types/literals/conversions, unordered hash
collections, OS branches, clocks, registry queries, or runtime id generation.

## Verification

Use pinned Rust 1.98.0, default features and normal test profile on Windows/MSVC
and genuine Linux/GNU. All focused commands and gates in T010 plus the T012a
migration gate are mandatory:

```text
cargo run -p crpg-data --example generate_schemas -- schemas
cargo test -p crpg-data --lib migrations --locked
cargo test -p crpg-data --test migrations --locked
cargo test -p crpg-data --test migration_coverage --locked
cargo test -p crpg-data --test round_trip --locked
cargo test -p crpg-data --test canonical --locked
cargo test -p crpg-data --test loader --locked
cargo test -p crpg-data --test resolver --locked
cargo test -p crpg-data --test locks --locked
cargo test -p crpg-data --test validation --locked
cargo test -p crpg-data --test introspection --locked
cargo test -p crpg-data --test combat_content --locked
cargo test -p crpg-data --test schema_drift --locked
cargo test -p crpg-data --test pointer_edit --locked
cargo test -p crpg-data --test campaign_index --locked
cargo test -p crpg-cli --test validate --locked
cargo test -p crpg-cli --test migrate --locked
cargo test -p crpg-data --locked
cargo fmt --all
cargo clippy -p crpg-data --all-targets -- -D warnings
cargo test -p crpg-data
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
cargo deny check
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
git diff --check
```

Generation is an authoring step before read-only verification, not a gate that
blesses drift. Retain property regression seeds; never weaken existing tests.

## Combat vocabulary (T016a)

Public module `combat` (re-exported at the root) holds the four generic
authored combat families: `Ruleset`, `Ability`, `OutcomeTable`, and
`Encounter`, plus `StatDecl`/`StatKindWire`, `ActionPoolTemplate`,
`RefreshWire`, `OutcomeWire`, `DamageEntry`, `OutcomeBandWire`,
`NaturalEffectWire`, `NaturalRuleWire`, and `EncounterParticipant`.
`StatKindWire` grew past `Int` in T136b (below). `OutcomeWire`/`RefreshWire`/
`NaturalEffectWire` mirror the T015 adjacent `type`/`value` snake-case
shapes with hand-written `Deserialize` impls enforcing exact key sets per
variant, for the same unit-variant reason as `Trigger`/`NodeBody`/`Port`/
`DialogueBody`; `Serialize`/`JsonSchema` stay derived. Never depend on
`crpg-rules` for these shapes: the adjacency is a copied convention, and
the sim adapter maps values explicitly.

- Nineteen families: the T012a fifteen plus `crpg.ruleset`, `crpg.ability`,
  `crpg.outcome-table`, `crpg.encounter`, all at version 1 with no edges.
  Twenty-one generated schemas. Layout families are `rulesets/`,
  `abilities/`, `outcome_tables/`, `encounters/` via the shared `family`
  helper; `campaign_document_path` shares the same predicates.
- Read-time (`validate_local`, `Malformed`) covers every single-document
  invariant: nonempty names, unique stat names, `health_stat` naming a
  declared stat, `attributes` nonempty/unique/declared and never holding
  health, `abilities`/`participants` nonempty with unique entries, dice
  byte length `1..=128`, `cost >= 1`, bands nonempty/`<=256`/first-`MIN`/
  strictly increasing, naturals `<=256` with faces `1..=1_000_000` unique,
  and nonzero tick periods. The kernel-mirrored bounds (128 dice bytes,
  256 bands/naturals, six-sided-compatible face ceiling) keep authored data
  inside the T015 constructors; lists with no kernel bound stay unbounded
  in data.
- Semantic codes added: `unknown_stat`, `missing_stat`,
  `invalid_stat_value`, `invalid_cost` (all `Error`). Rules: each listed
  ability's `attribute` must be one of its owning ruleset's `attributes`
  and its `cost` within the pool `max` (orphan abilities skip both);
  encounter prefabs must be creatures carrying every ruleset stat name as
  a whole fixed value with positive health. Fixed→Int conversion is
  checked whole-number only (`raw % 65536 == 0`, integer part always fits
  `i32`); fractional combat stats fail here so the adapter never
  truncates. Existing campaigns are never converted.
- `tests/support/migration_gate.rs::representatives` carries one synthetic
  document per new family so the registry/schema/serde agreement gate
  cannot pass vacuously. The reserved `combat_content` suite pins the
  canonical `rulesets/minimal-d6/` source, its byte-identical campaign
  copies, and every boundary above. `combat_basic` lives at repo-root
  `campaigns/fixtures/combat_basic/` and does not join gate 8's
  `tests/fixtures/expected.json` inventory (three roots unchanged).

## Second-ruleset vocabulary (T017a, specified before source)

Public module `combat` gains the data-owned half of the abstraction proof:
`DefenseWire` (`ActorAttribute` / `TargetStat{stat}`), `AbilityCost`,
`EffectAimWire` (`Slf`/`Target`), `EffectTargetWire` (`Roll`/`Dc`),
`EffectOpWire` (`Add`/`Set`), `PolicyWire` (`StackAll` /
`HighestBonusWorstPenalty` / `HighestPriorityPerName`), `EffectModifierWire`,
and `Effect`, plus `Ruleset.pools` (replacing `action_pool`), `Ability`
`extra_costs`/`ends_turn`/`effect`/`defense`/`natural_die` with the retained
primary-pool `cost` convention (`cost` spends from `pools[0]`, `extra_costs`
covers all other pools). New `ObjectKind::Effect` (after `Encounter`).
`Document` gains `Effect` (`crpg.effect/1`); `Ruleset`/`Ability` tags move to
`/2` with exactly one `/1 → /2` edge each (all-local defaults: `pools:
[action_pool]`; `extra_costs: []`, `ends_turn: true`, `effect: None`,
`defense: ActorAttribute`, `natural_die: None`). `crpg.effect` enters at
version 1 with no edges; registry 19 → 20, schemas 21 → 22 via the existing
generator only.

- The five new adjacent `type`/`value` enums keep hand-written `Deserialize`
  impls enforcing exact key sets per variant (the T016a unit-variant trap);
  `Serialize`/`JsonSchema` stay derived. `effect`/`natural_die` and T136a's
  `round_ticks`/`recovery_ticks`/`repeats_in_real_time` are optional-missing;
  other nullable fields stay required-nullable.
- Read-time (`Malformed`) covers the single-document rules: pools nonempty
  with unique ids, every extra amount `>= 1`, `TargetStat` stat nonempty,
  `mod_type` nonempty, modifiers nonempty (`<= MAX_EFFECT_MODIFIERS`, 4096,
  mirroring T014) with unique ids, `duration_rounds >= 1` when `lifetime` is absent, `natural_die`
  well-formed `u32` only. Empty total spend (`cost == 0` with empty
  `extra_costs`) and over-maximum costs are semantic `invalid_cost`, not
  `Malformed`; dice-count validity against `natural_die` is B3's check.
- Semantic codes add only `unknown_pool` (`UnknownPool`); unknown policy
  strings are `Malformed` at read time (closed enum, no `UnknownPolicy`
  code). Over-maximum costs reuse `invalid_cost`; undeclared or
  health-as-defense stats reuse `unknown_stat` (target stats may be any
  non-health declared stat — ward qualifies); missing/fractional creature
  stats reuse `missing_stat`/`invalid_stat_value`. Pools are values, not
  indexed objects: the `unknown_pool` walk resolves each extra entry
  against its owning ruleset's templates (naming ability and pool), never
  the object index. Orphan effects keep only generic table/pool checks;
  minimal content has no orphans (tested).
- `tests/support/migration_gate.rs::representatives` gains one synthetic
  document per new/changed shape; `migrations.json` gains the two dictated
  edge rows sharing the existing `migration_v1/campaign` root (no new
  fixture root, no gate-8 growth); the reserved `srd_content` suite pins
  the canonical `rulesets/srd-lite/` source, its byte-identical
  `combat_srd` copies, and every boundary above. `combat_srd` lives at
  repo-root `campaigns/fixtures/combat_srd/` and does not join gate 8.

### As-built clarifications (T017a implementation)

- Empty total spend is enforced in both layers to preserve intent:
  `read_document` rejects `cost == 0` with empty `extra_costs` as
  `Malformed` (keeping the T016a zero-cost structural test green for file
  loads), while `validate` reports the same in-memory state as
  `invalid_cost` at `/cost` (pinning the positioned code for mutations).
  Zero `extra_costs[*].amount` stays `Malformed` at read time; over-maximum
  primary/extra amounts and unknown extra pools stay semantic
  (`invalid_cost` at `/cost` or `/extra_costs/<i>/amount`, `unknown_pool`
  at `/extra_costs/<i>/pool` naming ability and pool).
- Pool-template references use a dedicated `RefPolicy::PoolTemplate`
  inventory variant: enumerated for introspection outbound edges, skipped by
  the generic `check_ref` loop, and resolved in `walk_combat` against the
  owning ruleset's templates. `Effect` has no references of its own; orphan
  effects are clean, orphan abilities keep only generic table/effect refs.
- Migration fixtures share the existing `migration_v1/campaign` root with
  three new files (`rulesets/migrated.json`, `abilities/migrated.json`,
  `outcome_tables/migrated.json` at v1, ids 60/61/62) and three new golden
  keys (ruleset/ability at /2, table identical); existing keys are
  byte-identical. `srd_content` is 14 tests; `cargo test -p crpg-data
  --locked` is 117 passed on Windows/MSVC. The breaking `pools` replacement
  breaks downstream `crpg-sim` compilation until B3; see `tasks/T017a.md`
  for the recorded blocker with options and recommendation.

### Kernel-range vocabulary (T136b)

- `StatKindWire` is `Int`/`Fixed`/`Bool`/`Enum{enum_id, variants}`/`Tags`/
  `Dice`: strings, except `{"enum":{...}}`. Its `Deserialize` is hand-written
  because the derived one also accepts `{"int": null}`. `ExprWire` and
  `StatValueWire` keep derived adjacent `type`/`value` decoding; their
  rejection tests (extra and missing keys at every level) pin that.
- `DefenseWire` gains `Constant(i32)`, `ActorStat{stat}`, `Opposed{dice,
  bonus_stats}`; `EffectTargetWire` gains `Stat{stat}`. Their hand-written
  impls list every variant in `unknown_variant`, so a new variant is added in
  the enum, the impl and the list together. `DamageEntry`, `StatKindWire` and
  `EffectTargetWire` are no longer `Copy`.
- Derived-stat rules live in `validate_ruleset_kernel` (read time, in the
  contract's order). Depth is bounded before anything recurses; the node count
  is iterative. Full binary trees have an odd node count, so 4096 itself is
  unreachable. "Valid stat" in the semantic rules always means declared,
  non-health and `Int`; `missing_stat` skips derived and non-numeric stats.
- `real_time_fields_without_round_ticks` is a `Warning` via `push_warning`;
  warnings never fail validation. `range_without_movement` is the second:
  an ability with `range` listed by a ruleset with no `movement`.
  Never add a runtime meaning here: T137 owns
  every mapping and `crpg-data` still never depends on `crpg-rules`.

- 2026-10-23 (UTC) · claude-code/sonnet-5.5 + T136b · Recorded the kernel-range wire vocabulary, the additive-variant rule at the current tag (D32c), the odd-node-count reading of the 4096 bound and the first warning diagnostic.

## Agent log

- 2026-09-10 (UTC) · opencode/gpt-6-astra + T010 crate opening · Established the API, validation, dependency and verification working rules before implementation. The task remains subject to all its acceptance gates.
- 2026-09-10 (UTC) · opencode/muse-spark + T010 implementation · Reconciled the contract with the verified tree and recorded the hand-written kind-tag deserializer trap.
- 2026-09-13 (UTC) · opencode/muse-spark + T011a implementation · Extended the surface with the validation API, recorded the collected-diagnostics and classifier-ownership traps, and added the validation focused command.
- 2026-09-17 (UTC) · opencode/muse-spark + T012a implementation · Recorded the single-registry item-only migration surface, the strict read precedence with clone-then-publish rollback, the three-root fixture and golden-authoring rule, and the migration coverage commands.
- 2026-09-18 (UTC) · opencode/muse-spark + T013a implementation · Extended the surface with the introspection report API, recorded the single-inventory ownership/subtree/ordering traps with no CLI semantics here, and added the introspection plus migrate regression commands.
- 2026-09-26 (UTC) · opencode/muse-spark + T016a crate opening · Extended the surface with the four generic combat families, the hand-rolled enum trap, read-time versus semantic rule split, checked Fixed-to-Int conversion, and the combat_content plus gate-representative obligations before source implementation.

- 2026-09-27 (UTC) · opencode/muse-spark + T017a crate opening · Extended the surface with the effect family, primary-pool cost convention with all-local /1→/2 defaults, defense selector, and unknown_pool walk before source implementation; no dependency, ADR, downstream, or re-baseline decision is taken here.
- 2026-09-27 (UTC) · opencode/muse-spark + T017a implementation · Aligned the surface with the as-built dual-layer empty-spend rule, the PoolTemplate inventory variant, the shared-root migration fixtures, and the 14-test srd_content suite; recorded the downstream sim workspace blocker in tasks/T017a.md with no silent workaround.

- 2026-10-23 (UTC) · claude-code/sonnet-5.5 + T136a · Recorded the rule for joining a family at its current version and added the three optional real-time fields to the optional-missing exceptions; zero `round_ticks`/`recovery_ticks` are `Malformed` read-time checks, with no semantic rule.

## T012a review fixes

`tests/support/migration_gate.rs` is a test-only shared checker, included by
the integration coverage suite and private migration unit tests. It snapshots
fixture bytes read-only; mutation tests change only those in-memory snapshots.
Manifest rows deserialize strictly with `u32` versions and unknown-field
rejection. Never cast wider JSON integers into version numbers.

Keep positive gates and negative mutations on the same checker paths. Schema
and serde tag sets must each equal the registry, with one typed read/write
representative per family. Private tests check the actual registry edges,
then invoke each registered single step against its checked-in Value oracle.
The integration suite verifies full campaign byte maps and the exact immediate
oracle inventory: older destinations require their conventional
`migration_steps/<type>/<from>-to-<to>.json`, latest destinations use the
campaign golden. Extra, missing, malformed or wrong-tag oracles fail.
The private two-edge inventory test is synthetic in-memory data only, not a
new production version or permission to regenerate historical fixtures.

- 2026-09-17 (UTC) · opencode/gpt-6-astra + T012a review fixes · Added working rules for checked version parsing, shared negative-test enforcement and actual single-edge oracle coverage. This supersedes the initial gate's weaker checks without changing the migration API or fixture baselines.

## Action-signature declarations (T029a)

Public module `action_signatures` adds `ActionSignatureStore` (`new`,
`identity`, `len`, `is_empty`, `get`, `iter`, `validate_call`, `read_call`,
`write_call`), `ActionBundleIdentity`, `read_action_signatures`,
`write_action_signatures`, `SignatureError` / `SignatureErrorCode` /
`SignatureLimit`, and the `ACTION_BUNDLE_VERSION` / `MAX_ACTION_*`
constants. The existing `ActionCall`, `ActionSignature`, `ActionParameter`,
`ValueType` and `DataValue` shapes and their schemas are unchanged.

- Declarations only: no handler, function pointer, library loading or
  registration API may be added here; trusted execution binds to the
  identity in `crpg-script` (T029b). Action ids are symbolic strings, never
  combat ability ULIDs or paths.
- Identifiers are 1..=128 UTF-8 **bytes**, preserved exactly (no trimming,
  case folding or normalization). Check `len()`, never `chars().count()`.
- First-failure orders are part of the contract (constructor: action count,
  invalid ids lexically, first duplicate id, then per action lexically:
  parameter count, invalid names, duplicate names; calls: identity, action
  id, argument names, argument count, value budgets, canonical size, unknown
  action, extra arguments, then parameters in declaration order). Pointers
  are logical RFC 6901 locations, not source offsets.
- The revision is content-derived and exact. Reordering action input must
  not change it; any change to an id, parameter order/name/type/required
  flag, or bundle id must. Never add a compatibility fallback here.
- Value budgets run iteratively with lazy pointer construction before any
  serde traversal; canonical call and bundle sizes go through a capped
  writer that counts (or hashes) without retaining oversized output. The
  private canonical views serialize keys lexically; `bundle_revision_is_canonical`
  pins equality with `canonical_json` against a hand-written literal oracle.
- Rejections are read-only for the store and the caller's call.

- 2026-09-30 (UTC) · claude-code + T029a implementation · Added the declaration-only surface and its working rules (byte-length identifiers, pinned failure orders, exact content-derived identity, bounded traversal) so later edits cannot quietly add execution authority or loosen compatibility.

## Pointer edits and in-memory index (T058a)

`pointer_edit` holds `PointerEdit` (`Set`, `Insert`, `Remove`),
`PointerEditError` (seven closed variants with pinned lowercase `Display`),
`MAX_EDIT_POINTER_BYTES` (8,192), `pointer_tokens` and `edit_document`.
`loader` adds `campaign_index`. The contract, with its precedence table and
the named tests, is [T058a](../../tasks/T058a.md).

- One implementation each. `pointer_tokens` is the only RFC 6901 decoder;
  `structural_check` is the only structural check and `build_index` the only
  index builder (`campaign_index` just returns what `structural_check`
  already builds). Never add a second decoder, check or index builder, and
  never reorder `structural_check`: `serialize_campaign`, `explain_object`
  and `campaign_index` share its precedence.
- Never migrate or retag in an edit. `edit_document` decodes with
  `decode_current` at the tag the value already carries and refuses a first
  token of `schema`; it must never call `migrate_to_current` or
  `read_document` on the edited value.
- `campaign_index` never takes an engine version and never runs semantic
  validation. Dangling references and other `validate` findings must not
  make it fail. Its precedence is the writer's (layout before local
  invariants), not the loader's; `load_campaign` stays as it is.
- Array tokens are checked only when the traversal reaches an array,
  because `01` is a valid object member name. On an array, `0` or
  `[1-9][0-9]*` is an index; `-` (except as `Insert`'s final token) and
  indices that overflow `usize` are `NotFound`; any other spelling is
  `InvalidPointer`. `Insert` into an object is `NotFound`; `Set` adds
  members.
- Every `Ok` must pass the canonical writer: the last step runs
  `write_document` because a value the strict parser accepts can still
  exceed the 128-level limit once placed. Keep that step.
- Pure and panic-free: no I/O, clock, environment, thread or float; index
  arithmetic is checked and nothing on a caller-controlled path is
  unwrapped. Error messages for `Value` and `Document` are the underlying
  `DataError` text and may quote input; callers truncate when logging.

- 2026-10-04 (UTC) · claude-code + T058a implementation · Added the pointer-edit and in-memory index surface, its single-implementation, no-migration, no-engine and array-token traps, and the two focused commands, so later edits keep one decoder and one structural check.

- 2026-10-30 (UTC) · claude-code/sonnet-5.5 (implementer) + T139d · Added the four optional creature-lifecycle fields (ruleset `creature_persistence`, `late_join`, `effects_on_exit`; encounter `respawns`) to the optional-missing list; they join at the current tags with hand-written enum decoders and no read-time rule (D32c).

## Ruleset UI document (T142)

Public module `ui` (re-exported at the root) holds `UiDocument` (`crpg.ui/1`,
`Document::Ui`), its entry and section types, the constants `UI_SCHEMA`,
`MAX_UI_*` and the six `UI_*` spelling lists, `UiSource`, `ui_outcome`,
`ui_outcome_text`, `generated_ui` and `effective_ui`. Architecture:
[crpg-data](../../docs/architecture/crpg-data.md); contract: [T142](../../tasks/T142.md).

- Layout families gain `ui/` (shared `family` predicate, so
  `campaign_document_path` follows). Twenty-one families, twenty-three schemas.
- Every optional `crpg.ui/1` field is optional-missing (see the optional-missing
  rule above): a missing top-level list means "use the generated default" and
  `[]` is kept as `[]`. The smallest valid document is the tag plus `ruleset`.
- **Trap (D5): never make a tolerant set strict, and never let the schema list
  `Unknown`.** Screen kind, section type, stat format, pool style, target hint
  and sort decode an unknown spelling to `Unknown` and write it back byte for
  byte, so a misspelt kind fails `validate` but not `load_campaign`. Selectors
  and meters are not tolerant. `Unknown` holding a known spelling is
  `Malformed` on write. A new kind needs a new tag (`crpg.ui/2`) and a
  registered `1 -> 2` edge.
- The adjacent-enum unit-variant trap applies here too: `UiFormat`, `UiSection`
  and the four selectors keep hand-written `Deserialize` impls with exact key
  sets per variant; `{"type":"timeline","value":0}` must stay `Malformed`.
- Strings are 1..=128 UTF-8 **bytes** (`len()`, never `chars().count()`); lists
  are bounded at 4096, screens and sections at 64.
- Eight new `DiagnosticCode` variants: `unknown_kind`, `reserved_kind`,
  `duplicate_binding`, `unknown_outcome`, `unknown_tag`, `unknown_group`,
  `unknown_variant`, `format_mismatch`. T142a declared them; `walk_ui`
  (T142b, in `validation.rs`) emits them. Every (R) check needs the document's
  `ruleset` to resolve to a `Ruleset`; pool templates resolve against that
  ruleset, never the object index; one finding per pointer (generic reference,
  then `duplicate_binding`, then resolution).
- `Document` matches outside this crate already have wildcard arms; a new
  family still breaks the count-pinned tests, which T142 edited literally.

- 2026-11-07 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T142a · Recorded the `ui/` layout family, the D5 never-strict trap, the optional-missing rule for `crpg.ui/1` and the eight declared codes.
- 2026-11-08 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T142b · Recorded that `walk_ui` now emits the eight codes and the R / one-finding-per-pointer rules it follows.

## Ruleset movement block (T148)

`Ruleset.movement` (`MovementWire`, `TurnMovementWire`, `LengthWire`,
`MeasureWire`) joins `crpg.ruleset/2` at the current tag (D32c, D47): no
migration edge. `LengthWire` keeps derived adjacent decoding because both
variants carry a payload; `MeasureWire` has a hand-written `Deserialize` in the
`LateJoinWire` style (unit variant, so the derived decoder would accept
`{"type":"euclidean"}`). Read-time rules live in `validate_ruleset_movement`;
the creature-value rule is in `walk_combat`. `MAX_SPEED_PER_TICK_RAW` is the one
speed bound; sim imports it.

- 2026-11-08 (UTC) · claude-code/sonnet-5.5 (implementer) + T148 · Added `movement` and `measure` to the optional-missing list and recorded that `LengthWire` keeps derived decoding while `MeasureWire` is hand-written.

## Ability range (T149a)

`Ability.range: Option<Fx16_16>` is the last field of `crpg.ability/2`, added at
the current tag with no migration edge (D32c, D50). It is optional-missing:
absence means unlimited, so every existing document decodes and re-encodes
byte for byte. The wire is a raw `i32` only (unlike T148's constant-or-stat
`LengthWire`); an explicit `null` reads as absent and is never written back.
Read time rejects a raw below `1` as `malformed("ability range must be
positive")`, as the last check of the `Ability` arm. `walk_combat` warns
`range_without_movement` on an ability that declares a range under a ruleset
with no `movement`; the warning never fails validation and adds no runtime
meaning here.

- 2026-11-09 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T149a · Recorded the optional range field, its raw `i32` wire, the positive read-time rule, the current-tag addition under D32c and the second warning diagnostic.

## Ruleset preview policy (T143a)
- `Ruleset.preview` is optional and last; it joins `crpg.ruleset/2` with no
  version bump (D32c). Absence means `never`: no preview is answered (D3).
- `MAX_PREVIEW_COST` (16,777,216) is the engine ceiling. `crpg-sim` re-exports
  it; do not copy the number elsewhere.
- Do not use `#[schemars(range(..))]` on a `uint64` field: `schema::integer_bounds`
  overwrites it with the full `u64` range. State the bound with `schema_with`
  (see `preview_max_cost_schema`).
- A new optional ruleset field needs four test-list lines: `preview: None,` in
  `round_trip.rs` and `support/migration_gate.rs`, and the property name in
  `schema_drift.rs` and `rt_fields_contract.rs`.

- 2026-11-14 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T143a · Recorded the optional ruleset `preview` field, the engine ceiling, the schema-bound trap and the four test-list lines a new optional ruleset field needs.

- Encounter `engage` (T157b) is an optional list of `EngageTriggerWire`: adjacent
  `type`/`value`, snake case, a hand-written `Deserialize` taking exactly `type`
  and `value` (and `distance` inside `proximity`), at most `MAX_ENGAGE_TRIGGERS`
  (8) entries, a `proximity` distance that is positive raw fixed point. Absent
  means no authored trigger, `[]` means never by itself, several mean any of
  them. A new kind is an additive variant at `crpg.encounter/1`; never change
  `proximity` or the meaning of an absent or empty list. The sim reads it in
  T157c.

- 2026-11-22 (UTC) · claude-code/sonnet-5.5 (implementer) + T157b · Added encounter `engage` to the optional-missing list and recorded the tagged trigger vocabulary (`proximity` only), its exact-key decoder and its two read-time limits.

## Schema authoring keywords (T167a)

- **Trap: a new reference, locale-key, asset or fixed-point field needs its
  `x-` keyword and its row.** The generated schemas carry `x-fixed-point`,
  `x-locale-key`, `x-asset` and `x-ref-kinds` (ADR-0038 D1). Put the keyword on
  the field with `#[schemars(extend(...))]`, take reference kinds from
  `inventory::ref_kinds(inventory::ALLOWED_X)` (or `POOL_REF_KINDS` for a pool
  template), never a literal list, and add the row to `EXPECTED` in
  `tests/schema_annotations.rs`; the closed walk fails for any new int32,
  string or id field until it is classified. Never hand-edit a schema file.

- 2026-12-02 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T167a · Recorded the keyword placement rule, the single reference list and the classification table a new field must join.

- `model` (creature, item, prop; T167b) is an optional `assets.lock` key joining its family at the current tag. `crpg.prop/1` is the only prop tag; a placement's `prefab` is a creature, item or prop (`ALLOWED_PREFAB`).

- 2026-12-02 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T167b · Added `model` to the optional-missing list and recorded the prop kind and the widened prefab set.

- 2026-12-02 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T167c · Updated the version line for `crpg.quest/2` and named `Quest::allows_move` as the single move rule.

- Placement `overrides` are `BTreeMap<String, OverrideValue>` keyed by an object-relative RFC 6901 pointer (T167d). The one table of overridable prefab fields is `inventory::override_field`; a field added to creature, item or prop must join it or be a field the placement has itself (`id`, `slug`, `name`, `_note`, `tags`), or `override_table_covers_prefab_fields` fails. Overrides are judged only when the prefab resolves to a creature, item or prop; the fixture campaigns `combat_basic` and `combat_srd` keep `placements/1` on purpose.

- 2026-12-02 (UTC) · claude-code/claude-sonnet-5-5 (implementer) + T167d · Updated the version line, the optional-missing list and the snapshot count, and recorded where the override field table lives.

- Event pages (T053a): `quest_move_not_allowed` (a `quest.set` the quest can never make, or cannot make from a source the page proved inside one atomic run; the trigger never fixes a source) and `invalid_action_call` (a malformed `quest.set` or `quest.is` call) sit beside the other `DiagnosticCode`s, both in `walk_graph`. Only those two action ids are judged here; any other is the host's. `Subject::Any` is "When anything dies", chosen on purpose, and has no reference. A subject's id is `target`, not `id`, or the schema walk skips it.

- 2026-12-02 (UTC) · claude-code/sonnet-5.5 (implementer) + T053a · Added the event-page surface, the `Subject` hand-written-`Deserialize` trap, the new optional-missing fields and the two page diagnostics.

- 2026-12-02 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T103a · Added `JsonValue`, `parse_json` and `ObjectKind::word`/`from_word` to the surface list, so the one public plan reader and the one kind table are named where agents look for them.

- 2026-12-02 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T059a · Added `asset_digest` to the surface list as the one hash of source asset bytes, beside `assets_lock_digest`, which now calls it; never add a second BLAKE3 hash of bytes.

## Seat plan and replication flag (T186)

`Campaign.players: Option<Vec<PlayerSlot>>` (`PlayerSlot { slot, controls }`,
the constants `MAX_PLAYER_SLOTS` 64, `MAX_SLOT_PLACEMENTS` 1024 and
`MAX_SLOT_ID_BYTES` 32) and `VarDecl.replicated: Option<bool>` (with
`is_replicated`) are optional-missing at the current tags, so no migration edge
and every existing document re-encodes byte for byte. The member is `slot`, not
`id`/`slug`: the closed schema walk skips those two names.

- Read-time (`validate_campaign_local`, `Malformed`), first failure wins, per
  slot in authored order, never rule by rule: list not empty, at most 64 slots,
  then per slot the name grammar `[a-z0-9]+(-[a-z0-9]+)*` in 1..=32 bytes,
  name unique, at most 1024 `controls`, and no placement listed twice anywhere.
  An empty `controls` is allowed (D87: a seat may start with no creature).
- `validate`: each `controls` entry is a generic reference in the private
  inventory's one list (`what` `"player slot placement"`), so dangling and
  wrong-kind use the existing codes; `seat_not_creature` (Error) reports an
  entry whose placement's prefab is an item or a prop, and stays silent for a
  dangling placement or prefab.
- New public module `runnable` (re-exported): `SeatPlan` (`Authored`,
  `Implicit { encounter }`, `Missing`), `placement_area`, `entry_area_encounters`,
  `start_encounter`, `seat_plan` and `validate_runnable`. The seat encounter is
  the first entry-area encounter whose `engage` is `None` (`Some([])` means
  never), else the first entry-area encounter; "first" is document key order
  and an encounter's area is that of its first participant's placement.
  Codes: `seat_not_creature` (`validate`), `missing_seat_plan` (Error) and
  `implicit_seat_plan` (Warning), both from `validate_runnable` at the
  manifest's `/players`.
- Trap: never put a runnable finding in `validate`. The Godot bridge, `crpgc
  play`, `demo` and `combat replay`, and testkit's loaders refuse on any
  `validate` finding, warnings included, and `implicit_seat_plan` fires on every
  shipped campaign. Add new "can the engine run this" findings to
  `validate_runnable`.

- 2026-12-18 (UTC) · claude-code/sonnet-5.5 (implementer) + T186 · Recorded the seat-plan surface, the optional-missing members, the read-time and `validate` rules and the trap that runnable findings never go in `validate`, so the next change to either keeps the callers that refuse on any finding working.

## Executable set and not_executed (T187)

Surface: `ir.rs` adds `ExecutableSet`, `EXECUTABLE_SET`, `ENGINE_NAMESPACES`,
`MAX_ID_PART_BYTES`, `MAX_OPERATION_ID_BYTES`, `Trigger::kind_word`,
`NodeBody::kind_word`, `id_namespace`, `is_engine_namespace`, `is_id_part` and
`is_operation_id`. `runnable` adds `Condition`, `NotExecutedRow`,
`NOT_EXECUTED` (50 rows after T196i) and `not_executed_findings`; `validate_runnable`
emits T186's seat findings plus B-3–B-7 page and encounter findings plus the
table, sorted once. Seven codes join `DiagnosticCode` after T186's three.

- **Trap: a new IR variant needs a `kind_word` and a decision in
  `EXECUTABLE_SET`.** The `kind_word` matches are exhaustive with no wildcard;
  `validation`'s `body_name` delegates to `NodeBody::kind_word`, never a second
  table. Trigger and node kinds are the serde `kind` words.
- **Trap: a wiring task never deletes its `not_executed` row; the manager
  schedules it.** Deleting a row removes only its warning; no row has code of
  its own, so the deletion is one line and leaves no dead code.
- Run `not_executed_findings` over the current serialized shape
  (`serde_json::to_value`): do not match on the on-disk shape. Tokens compare
  escaped object keys (`~1`, `~0`); `*` matches any member/index, a trailing
  `*` prefix-matches escaped keys, and `""` is the document root. `RefersTo`
  resolves through the first-occurrence table from `inventory::object_occurrences`;
  `AfterFirst` uses the first document of its family in key order.
- Pages are `crpg.triggers/1` graphs only; standalone `crpg.graph/1` documents
  get no page error, only row 30's warning. `unknown_action` accepts declared
  ids and any id whose namespace is in `ENGINE_NAMESPACES`; other findings and
  `validate` are unchanged.

- 2026-12-22 (UTC) · opencode/deepseek-v4.1-flash-free (implementer) + T187a · Added the executable-set surface, the `kind_word`/`EXECUTABLE_SET` trap, the row-deletion ownership rule and the matcher-shape traps so later page or wiring work extends the one table rather than adding parallel checks.
- 2026-12-22 (UTC) · opencode/deepseek-v4.1-flash-free + T188 · Added the content limits surface, put limits first in the loader order line and recorded the untrusted-map trap so callers cannot read or parse a document before the whole-input check.

## Package actions document (T189)

Public module `actions` (re-exported at the root) holds `ActionsDocument`
(`crpg.actions/1`, `Document::Actions`, with `declares`), `OperationSignature`
(with `action_signature`), `OperationTarget` and `TriggerDeclaration`.
`DiagnosticCode::DuplicateNamespace` follows `ContentLimit`. Twenty-three
families, 25 schemas. Architecture:
[crpg-data](../../docs/architecture/crpg-data.md); contract:
[T189](../../tasks/T189.md).

- Layout families gain `actions/` (shared `family` predicate, so
  `campaign_document_path` follows). The document has no `id`, `slug`, `name`
  or `ObjectKind`.
- Single-document rules live in `actions::validate_actions_local` and are
  read-time `Malformed`; only rules across documents belong in `validate`.
- **Trap:** declare handlers' change sets and Lua entry points only as
  optional-missing fields (T189 Reading 6), so no tag or migration edge is
  needed.
- `validate_runnable`'s `unknown_action` reads only the first document, in key
  order, of a namespace; do not merge the declarations of several. Trigger ids
  are not callable.

- 2026-12-22 (UTC) · claude-code/sonnet-5.6 (implementer) + T189 · Added the actions document surface, the new family and schema counts and the optional-missing trap for later handler fields.

## Duplicate faction relations (T211a)

`DiagnosticCode::DuplicateRelation` (`duplicate_relation`) follows `DuplicateNamespace`.
`validate`'s `walk_relations` scans each `crpg.faction/1` document in lexical path
order and its `relations` in authored order, emitting one `Error` at the later
duplicate's `/relations/{i}/faction` naming the first index. The duplicate is
judged by target `faction` alone (dispositions ignored) and within one document
only; generic reference findings stay independent.

- 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T211a · Recorded the `duplicate_relation` code and its per-faction duplicate rule so later validation work keeps one walker and scope.

## Placement prefab condition and not_executed follow-ups (T211b)

`Condition::PlacementPrefabIn(&'static [ObjectKind])` is true only when the
matched pointer is under `/placements/<i>` and placement `i`'s serialized
`prefab` resolves by first occurrence to one of the listed kinds. The
`crpg.placements` `/placements/*/overrides/~1faction` row is deleted (T193c
applies creature `/faction` overrides), the `/stats/*` row is narrowed to
`Condition::PlacementPrefabIn(&[ObjectKind::Item])` so item placements keep
the warning, and the `crpg.faction` `/relations` row owner is `F0l` (deleted by T196i).

- 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T211b · Recorded the prefab-kind condition, the deleted placement faction row, the item-only stats row and the faction relations owner `F0l`.

## Variable-scope code (T194a)

`DiagnosticCode::UnsupportedVariableScope` (`unsupported_variable_scope`)
follows `DuplicateRelation`. No `crpg-data` pass emits it; `crpg-game`'s
compile does (ADR-0039 A2.2).

- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T194a · Recorded the `unsupported_variable_scope` code and that only `crpg-game`'s compile emits it, so no `crpg-data` pass gains one.
- 2026-12-26 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T199b · Recorded that `compile_expected.json` and the `*.compile.json` snapshots are what `crpgc validate` (compile) prints per root, while `expected.json` stays `validate_files`' manifest and the migration gate's.

## Equipment and rests (T171a1)

Public modules `condition`, `equipment` and `rest` (re-exported at the root)
carry the F2 data shapes: `ConditionWire`/`CompareWire` and the 256-node,
32-deep condition check; `ItemEquipWire`, `Creature.equipped`, `SlotWire`,
`ItemTotalWire`, `ItemScopeWire`, `ItemSelectWire` and `ItemCostWire`;
`RestKindWire`, `RecoveryWire`, `RecoveryTargetWire` and `RecoveryAmountWire`.
`Effect.lifetime`, `EffectModifierWire.condition`, `Item.equip`,
`Creature.equipped`, `Ruleset.slots`, `Ruleset.item_totals`, `Ruleset.rests` and
`Ability.item_costs` are optional-missing at the current tags (D32c).
`validate`'s `misplaced_effect` (`DiagnosticCode::MisplacedEffect`, Error)
reports an item equip effect whose lifetime is not `while_equipped` and an
ability or rest grant whose lifetime is `while_equipped`; `removes` is never
judged. `NOT_EXECUTED` ends with N1–N13 (owner `F3`; N10–N13 join in T171a2,
47 rows total), and the two example rulesets (T171a1e) live in
`tests/misplaced_effect.rs`.

- **Trap: a modifier's condition is tags only; a stat leaf belongs to
  whole-entity sites.** `check_condition(..., tags_only = true)` on modifier
  conditions refuses `stat` with C4; the false call sites are whole-entity
  requirements (item equip, rest requirement, T171a2 prerequisites).
- **Trap: a prefab property that must not be overridden joins `PREFAB_ONLY`.**
  `override_table_covers_prefab_fields` accepts a closed `PREFAB_ONLY` list;
  each listed name must exist in its schema and be neither own nor overridable
  (`item.schema.json` `equip` is the one entry). A new prefab property still
  fails the test until it is made overridable or listed.
- `src/validation.rs` holds the `misplaced_effect` pass after `walk_combat`;
  the new members are read-time `Malformed` in their owning modules and the
  cross-document references go through the one `inventory` list.

- 2026-12-27 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T171a1e · Recorded the three equipment/rest modules and `misplaced_effect`, the optional-missing members, the N1–N9 count and the two traps (tags-only modifier conditions, `PREFAB_ONLY`) so later parts extend the one rule and closed list.
- 2026-12-27 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T171a1j · Corrected the `duration_rounds` rule to hold only while `lifetime` is absent.

## Creation and progression (T171a2)

Public modules `grant`, `progression` and `creation` (re-exported at the root)
carry the F2 creation and progression shapes: `GrantWire` (eight kinds),
`StatGrantWire`/`GrantOpWire`, `ItemsGrantWire`, `PoolGrantWire`, `OptionWire`,
`ChoiceWire`/`ChoiceKindWire`/`PickWire`/`OptionSourceWire`/`PointsWire`/
`PointStatWire`; `ProgressionWire`/`LevelWire`; `CreationWire` (hand-written
`Deserialize`), `CreationStepWire`, `PremadeWire`, `AnswerWire`,
`CREATION_STEP_KINDS` and `RESERVED_CREATION_STEP_KINDS`. `Ruleset.options`,
`Ruleset.choices`, `Ruleset.progressions` and `Ruleset.creation` are
optional-missing at the current tag after `rests` (D32c), with no tag,
migration edge or family/schema count move (23 families, 25 schemas).
`inventory` gains `ALLOWED_CREATURE` beside `ALLOWED_ITEM` for pre-made
creatures, and `push_grant_refs` is the one reference emitter for all three
grant sites. `NOT_EXECUTED` has 47 rows, ending N10–N13 (`/options`, `/choices`,
`/progressions`, `/creation`). Read-time rules live in `grant.rs`,
`progression.rs` and `creation.rs` as `Malformed`; cross-document effect, item
and pre-made references use the generic inventory check. `misplaced_effect`
also judges every `effect` grant at the option, progression-level and creation
grant-step sites: `while_equipped` is M2 (site `grant of ruleset {id}`) and a
rounds effect is M3; `permanent` and `until_rest` give no finding.

- **Trap: a new creation step kind joins `CREATION_STEP_KINDS` and
  `CreationStepWire` together.** The hand-written `CreationWire::Deserialize`
  reads `type` first and uses those lists plus the `CreationStepWire` variant,
  so adding only one side desynchronizes the decode.
- **Trap: `choice` and `advance` grants name ruleset ids resolved through
  `GrantScope`; an unknown one is read-time.** `GrantScope` also carries the
  progressions' `xp_stat`s, so a `stat` grant or `points` choice targeting an
  `xp_stat` is refused read-time (G13/L9), keeping `level.award` the only XP
  path.

- 2026-12-28 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T171a2e · Recorded the three creation/progression modules, `ALLOWED_CREATURE`, the four optional-missing ruleset members, the 47-row `NOT_EXECUTED` count, the grant-site `misplaced_effect` cases and the step-kind and `GrantScope` traps.

## Combat extras (T171a3)

Public modules `damage` (T171a3b) and `reaction` (T171a3c) are re-exported at
the root. `damage` holds `DamageRouteWire` (`route`, `steps`),
`DamageStepWire` (`target`), `DamageTargetWire` (`pool`, `stat`),
`MAX_DAMAGE_ROUTES` (64) and `MAX_DAMAGE_STEPS` (8), with
`validate_damage_routes_local` for the ruleset's read-time rules; `reaction`
holds `ReactionWire` (`trigger`, `choice`, optional `unanswered` and
`requires`), `ReactionTriggerWire` (`leaves_reach`, `targeted`),
`ReactionChoiceWire` (`ask`, `auto`), `ReactionUnansweredWire` (`pass`,
`use`), `REACTION_TRIGGER_KINDS` and `RESERVED_REACTION_TRIGGER_KINDS`, with
`validate_reaction_local`. `DiagnosticCode::UnknownDamageRoute`
(`unknown_damage_route`) follows `MisplacedEffect`.
`Ability.target_bonus_stats`, `Ability.reaction`, `DamageEntry.route` and
`Ruleset.damage_routes` are optional-missing at the current tags (D32c): no
tag, migration edge, family or schema count move (23 families, 25 schemas).
Cross-document findings are `unknown_stat` at `/target_bonus_stats/<i>`,
`/reaction/requires` and `unknown_damage_route` at `/damage/<i>/route`;
`NOT_EXECUTED` ends with N14–N17 (`/target_bonus_stats`, `/damage_routes`,
`/damage/*/route`, `/reaction`), 50 rows total.

- **Trap: a new reaction trigger kind joins `REACTION_TRIGGER_KINDS` and
  `ReactionTriggerWire` together.** The hand-written `Deserialize` reads
  `type` first and checks those lists before matching the variant, so adding
  only one side desynchronizes the decode; reserved kinds stay in
  `RESERVED_REACTION_TRIGGER_KINDS` for their own message.
- **Trap: a damage route step's floor is 0 and death is the health stat's
  transition alone.** A step absorbs up to the target's current value above
  zero and overflows the rest; the walk always completes and the target dies
  only when health was above zero before and is zero after, wherever the
  health step sits. A route with no health step never kills.

- 2026-12-30 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T171a3d · Recorded the combat-extras modules, the four optional-missing members, the 51-row `NOT_EXECUTED` count and the trigger-kind and damage-floor traps so later changes extend both sides of each list and rule together.
- 2026-12-30 (UTC) · opencode-go/deepseek-v4.1-flash (implementer) + T196i · Deleted the `crpg.faction` `/relations` row and corrected the table count to 50, because the host reads relations since T196g.
