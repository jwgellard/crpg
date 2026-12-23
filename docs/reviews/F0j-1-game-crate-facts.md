# F0j-1 facts: the `crpg-game` crate

## 1. Header

- Base commit: `886199b578c6e6474285abf2e50fbe5a05a0a076` (`git rev-parse HEAD`, 2026-12-23 working tree clean).
- Date: 2026-12-23 (UTC).
- Root workspace member list, verbatim from `Cargo.toml:3`:

```toml
members = ["crates/*"]
```

- `wc -l` of every `.rs` file under `crates/crpg-data/src/` and `crates/crpg-script/src/` (`find crates/crpg-data/src crates/crpg-script/src -name '*.rs' | xargs wc -l`):

| file | lines |
|---|---:|
| `crates/crpg-data/src/actions.rs` | 183 |
| `crates/crpg-data/src/action_signatures.rs` | 801 |
| `crates/crpg-data/src/canonical.rs` | 420 |
| `crates/crpg-data/src/combat.rs` | 1861 |
| `crates/crpg-data/src/document.rs` | 806 |
| `crates/crpg-data/src/error.rs` | 176 |
| `crates/crpg-data/src/introspection.rs` | 237 |
| `crates/crpg-data/src/inventory.rs` | 1386 |
| `crates/crpg-data/src/ir.rs` | 681 |
| `crates/crpg-data/src/lib.rs` | 44 |
| `crates/crpg-data/src/loader.rs` | 429 |
| `crates/crpg-data/src/migrations/ability.rs` | 41 |
| `crates/crpg-data/src/migrations/item.rs` | 29 |
| `crates/crpg-data/src/migrations/mod.rs` | 966 |
| `crates/crpg-data/src/migrations/placements.rs` | 193 |
| `crates/crpg-data/src/migrations/quest.rs` | 146 |
| `crates/crpg-data/src/migrations/ruleset.rs` | 36 |
| `crates/crpg-data/src/package.rs` | 296 |
| `crates/crpg-data/src/pointer_edit.rs` | 256 |
| `crates/crpg-data/src/runnable.rs` | 804 |
| `crates/crpg-data/src/schema.rs` | 155 |
| `crates/crpg-data/src/types.rs` | 299 |
| `crates/crpg-data/src/ui.rs` | 1456 |
| `crates/crpg-data/src/validation.rs` | 2730 |
| `crates/crpg-script/src/bindings.rs` | 451 |
| `crates/crpg-script/src/campaign.rs` | 141 |
| `crates/crpg-script/src/interpreter.rs` | 1311 |
| `crates/crpg-script/src/lib.rs` | 35 |
| `crates/crpg-script/src/pages.rs` | 265 |
| **total** | **16634** |

No `crates/crpg-game` directory, `GameDefinition`, `compile`, or game-digest type exists at this base; the workspace member glob is only `Cargo.toml:3`.

## 2. What `compile` would assemble, as it exists today

A3.1's inputs are currently spread across `crpg-data`, `crpg-sim`, `crpg-script`, `crpg-persist`, `crpg-godot` and `crpg-cli`; nothing assembles a `GameDefinition` (no such type or crate exists at base). The items below give the exact current definition, producer signature and owner of each named input, and mark what does not exist.

### 2.1 Campaign document, loaded campaign, entry, variables

**Campaign document.** Owned by `crpg-data`; definition verbatim from `crates/crpg-data/src/document.rs:14-45`:

```rust
/// Campaign manifest and explicit entry placement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Campaign {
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
    /// Immutable publication coordinate.
    pub package: PackageId,
    /// Published semantic version.
    #[schemars(with = "crate::schema::VersionText")]
    pub version: Version,
    /// Compatible engine version range.
    #[schemars(with = "crate::schema::RequirementText")]
    pub engine: VersionReq,
    /// Flat dependency requirements, retaining authored order.
    pub requires: Vec<PackageRequirement>,
    /// Starting world, area and placement.
    pub entry: EntryPoint,
    /// Player slots and the creature placements each controls (ADR-0039
    /// A3.5); absent means the implicit seat plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub players: Option<Vec<PlayerSlot>>,
}
```

- `Document` is the schema-tagged envelope of all document kinds (`crates/crpg-data/src/document.rs:527-599`), with `Campaign` at `document.rs:530-532`.
- Loaded set type, definition verbatim `crates/crpg-data/src/loader.rs:169-176`:

```rust
/// All loaded source documents and their derived ULID index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedCampaign {
    /// Source information, including author notes.
    pub documents: BTreeMap<SourcePath, Document>,
    /// Derived lookup; never serialized or trusted by the writer.
    pub index: BTreeMap<Ulid, IndexEntry>,
}
```

- Producers in `crpg-data`: `pub fn read_document(bytes: &[u8]) -> Result<Document, DataError>` (`document.rs:621`); `read_document` parses strict canonical JSON then migrates and decodes (`document.rs:613-625`). `load_campaign`, signature verbatim (`loader.rs:363-368`):

```rust
pub fn load_campaign(
    files: &BTreeMap<SourcePath, Vec<u8>>,
    engine_version: &Version,
) -> Result<LoadedCampaign, DataError> {
```

  `load_campaign_with_limits`, signature verbatim (`loader.rs:371-375`):

```rust
pub fn load_campaign_with_limits(
    files: &BTreeMap<SourcePath, Vec<u8>>,
    engine_version: &Version,
    limits: &CampaignLimits,
) -> Result<LoadedCampaign, DataError> {
```

  `load_campaign` delegates to `load_campaign_with_limits(files, engine_version, &CAMPAIGN_LIMITS)` (`loader.rs:367`). Decode order is content limits, paths, document reads, layout, engine match, index, locks (`loader.rs:376-400`). Semantic validation is `pub fn validate(campaign: &LoadedCampaign) -> Vec<Diagnostic>` (`validation.rs:1816`, docs `validation.rs:1810-1815`); file-map validation is `pub fn validate_files(files: &BTreeMap<SourcePath, Vec<u8>>, engine_version: &Version) -> Vec<Diagnostic>` (`validation.rs:319-322`), calling `load_campaign` once (`validation.rs:323-326`). Writing is `pub fn write_document(document: &Document) -> Result<Vec<u8>, DataError>` (`document.rs:628`) and `pub fn serialize_campaign(campaign: &LoadedCampaign) -> Result<BTreeMap<SourcePath, Vec<u8>>, DataError>` (`loader.rs:407-409`).

- Identity fields live in `Campaign.id`/`package`/`version`/`engine` (`document.rs:20,30-36`); the server save-identity type currently carries only `campaign_id` and `campaign_version` (`crates/crpg-server/src/save.rs:87-94`). No campaign-level identity/digest type exists (`crpg-game` absent; `crpg_data::Digest` is only the digest value type, `types.rs:71-85`).
- Variable declarations: `VariableScope` (`crates/crpg-data/src/types.rs:230-242`), `VarDecl` (`types.rs:244-260`), `VariablesDocument` (`document.rs:506-519`); `VarDecl` definition verbatim (`types.rs:244-260`):

```rust
/// Authored variable declaration; default-type consistency is a T011 check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VarDecl {
    /// Symbolic variable name.
    pub name: String,
    /// Declared category.
    pub value_type: ValueType,
    /// Initial tagged value.
    pub default: DataValue,
    /// Owning scope.
    pub scope: VariableScope,
    /// Whether the declared value replicates to seats as a declared fact
    /// (ADR-0039 A1.10); absent means false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replicated: Option<bool>,
}
```

  `VariablesDocument` definition verbatim (`document.rs:506-519`):

```rust
/// Explicit campaign-owned variable declaration aggregate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VariablesDocument {
    /// Owning campaign identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_CAMPAIGN)))]
    pub campaign: Ulid,
    /// Declarations in authored order.
    pub variables: Vec<VarDecl>,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
```

  Both `VarDecl` and `VariablesDocument` are produced by `read_document`/`load_campaign` (`document.rs:621-625`, `loader.rs:378-389`) and checked by `validate` (`validation.rs:2148-2152`). World documents also carry `variables: Vec<VarDecl>` (`document.rs:105`).

### 2.2 Entry

**EntryPoint.** Owned by `crpg-data`; definition verbatim from `crates/crpg-data/src/document.rs:67-83`:

```rust
/// Authored-object references defining the campaign entry point.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EntryPoint {
    /// Starting world identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_WORLD)))]
    pub world: Ulid,
    /// Starting area identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_AREA)))]
    pub area: Ulid,
    /// Placement identity whose transform supplies the spawn point.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_PLACEMENT)))]
    pub spawn: Ulid,
}
```

- `Campaign.entry: EntryPoint` is at `document.rs:39-40`. Parsed by `load_campaign`/`read_document` as part of `Campaign` (`loader.rs:378-389`, `document.rs:621-625`).
- Today `entry.area` is read by `crpg-data`'s runnable helpers: `pub fn entry_area_encounters(campaign: &LoadedCampaign) -> Vec<&Encounter>` (`runnable.rs:352-369`, reads `manifest.entry.area` at `runnable.rs:356`) and `pub fn validate_runnable(campaign: &LoadedCampaign) -> Vec<Diagnostic>` (`runnable.rs:452`, error text at `runnable.rs:473`). `entry.world` and `entry.spawn` are only inventoried as authored references (`crates/crpg-data/src/inventory.rs:924,934,944`). Production open paths instead choose the first encounter (`crates/crpg-godot/src/core/authority.rs:691-699`; `crates/crpg-cli/src/play.rs:73` calls `first_encounter`, defined at `play.rs:262`).
- **No compiled entry exists**: there is no function returning a `GameDefinition.entry`; `EntryPoint` is the authored reference triple only.

### 2.3 Encounter specs, creature records and placement overrides

**Authored source types (owned by `crpg-data`).** `Creature` (`crates/crpg-data/src/document.rs:136-170`), `Placement` (`document.rs:421-447`), `PlacementsDocument` (`document.rs:459-472`), `Encounter` (`crates/crpg-data/src/combat.rs:771-799`), `EncounterParticipant` (`combat.rs:760-769`). `Placement.overrides` is `BTreeMap<String, OverrideValue>` (`document.rs:442-443`); `Placement::effective_tags` is the one tag rule (`document.rs:449-456`). `Encounter` verbatim definition (`combat.rs:771-799`):

```rust
/// Authored encounter: ruleset plus ordered participants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Encounter {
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
    /// Ruleset identity governing this encounter.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_RULESET)))]
    pub ruleset: Ulid,
    /// Participants in authored order.
    pub participants: Vec<EncounterParticipant>,
    /// Whether every start spawns the participants fresh and keeps none; absent means false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub respawns: Option<bool>,
    /// What starts this fight by itself (ADR-0029 Amendment 1 S3), any one
    /// entry sufficing; absent means no authored trigger, empty means never.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engage: Option<Vec<EngageTriggerWire>>,
}
```

  `Creature` (`document.rs:136-170`) and `Placement` (`document.rs:421-447`) are the prefab and placed-instance shapes; definitions verbatim:

```rust
/// Authored creature prefab with symbolic stats and tags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Creature {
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
    /// Symbolic stat keys mapped to raw fixed-point values.
    #[schemars(with = "BTreeMap<String, i32>")]
    #[schemars(extend("x-fixed-point" = true))]
    pub stats: BTreeMap<String, Fx16_16>,
    /// Symbolic tags in authored order.
    pub tags: Vec<String>,
    /// Faction reference; explicit null is required when absent.
    #[serde(deserialize_with = "crate::types::required_nullable")]
    #[schemars(required, schema_with = "crate::schema::nullable_ulid")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_FACTION)))]
    pub faction: Option<Ulid>,
    /// Item identities in authored order.
    #[schemars(with = "Vec<crate::schema::UlidText>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_ITEM)))]
    pub inventory: Vec<Ulid>,
    /// `assets.lock` key of the model; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-asset" = true))]
    pub model: Option<String>,
}
```

```rust
/// Identified placed prefab instance, stored only inside an aggregate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Placement {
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
    /// Prefab object identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_PREFAB)))]
    pub prefab: Ulid,
    /// Authored fixed-point transform.
    pub transform: Transform,
    /// Overrides keyed by object-relative JSON Pointer into the prefab's shape.
    pub overrides: BTreeMap<String, OverrideValue>,
    /// Author-defined tags in authored order; absent means none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}
```

**Runtime spec and record types (owned by `crpg-sim`).** `EncounterSpec` definition verbatim (`crates/crpg-sim/src/combat/definition.rs:865-888`):

```rust
/// Resolved references one encounter adapter consumes.
///
/// All maps are caller-assembled from data-validated documents: the adapter
/// re-checks the combat table (positions below) but does not re-run data
/// validation. The caller must supply every ruleset-listed ability and
/// outcome table the encounter transitively needs, plus every referenced
/// effect.
#[derive(Debug)]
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

  `PlacementAndArea` (`definition.rs:856-863`), `CreatureSpec` (`crates/crpg-sim/src/creature.rs:125-136`), `CreatureState` (`creature.rs:45-66`). `CreatureSpec` verbatim (`creature.rs:125-136`):

```rust
/// Resolved references one registration consumes (T139).
#[derive(Debug)]
pub struct CreatureSpec<'a> {
    /// The ruleset the creature is instantiated under.
    pub ruleset: &'a AuthoredRuleset,
    /// The placed-creature document.
    pub placement: &'a AuthoredPlacement,
    /// The area owning the placement.
    pub area: Ulid,
    /// The placement's prefab.
    pub creature: &'a AuthoredCreature,
}
```

  `CreatureState` verbatim (`creature.rs:45-66`):

```rust
/// One creature's persistent state while it is outside every encounter
/// (T139 D1). Keyed by entity in [`World::creatures`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreatureState {
    pub(crate) placement: Ulid,
    pub(crate) ruleset: Ulid,
    pub(crate) attributes: Vec<(String, i32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) fixed: Vec<(String, Fx16_16)>,
    pub(crate) health: u32,
    pub(crate) max_health: u32,
    pub(crate) pools: Vec<ResourcePool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) suspended: Vec<SuspendedEffect>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) tags: Vec<String>,
    /// The creature's faction, copied from its document; skipped when absent
    /// (T157a S-A1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) faction: Option<Ulid>,
}
```

  Producers/operations: `pub fn start_encounter(world: &mut World, spec: &EncounterSpec<'_>) -> Result<(), CombatError>` (`crates/crpg-sim/src/combat/start.rs:69`), `start_encounter_in_mode` (`start.rs:80-84`), `start_encounter_with_members` (`start.rs:128-133`), `pub fn register_creature(world: &mut World, spec: &CreatureSpec<'_>) -> Result<EntityId, CombatError>` (`creature.rs:156-159`; history wrapper `crates/crpg-sim/src/history.rs:801`). `register_creature` has no production caller outside tests and the history wrapper at base; the search finds only its definition (`creature.rs:156`), the wrapper (`history.rs:801`) and tests (`crates/crpg-script/tests/support/mod.rs:461`, `crates/crpg-sim/tests/*`, `crates/crpg-testkit/tests/ai_fixture/mod.rs:457`).

**Current adapter assembly.** `crpg-godot` owns `SpecParts` definition verbatim (`crates/crpg-godot/src/core/authority.rs:745-759`):

```rust
/// Builds the start spec's document lookups from the loaded campaign (B1(6)).
pub(crate) struct SpecParts<'a> {
    /// The matching ruleset document.
    pub(crate) ruleset: &'a crpg_data::Ruleset,
    /// Ability documents by identity.
    pub(crate) abilities: BTreeMap<Ulid, &'a crpg_data::Ability>,
    /// Outcome-table documents by identity.
    pub(crate) outcome_tables: BTreeMap<Ulid, &'a crpg_data::OutcomeTable>,
    /// Placement documents with their owning areas.
    pub(crate) placements: BTreeMap<Ulid, crpg_sim::PlacementAndArea<'a>>,
    /// Creature prefabs by identity.
    pub(crate) creatures: BTreeMap<Ulid, &'a crpg_data::Creature>,
    /// Effect documents by identity.
    pub(crate) effects: BTreeMap<Ulid, &'a crpg_data::Effect>,
}
```

  Produced by `SpecParts::load`, verbatim signature (`authority.rs:763-766`):

```rust
    pub(crate) fn load(
        loaded: &'a LoadedCampaign,
        encounter: &crpg_data::Encounter,
    ) -> Result<Self, Fault> {
```

  and borrowed as `EncounterSpec` by `SpecParts::spec`, verbatim signature (`authority.rs:835-839`):

```rust
    pub(crate) fn spec(
        &'a self,
        encounter: &'a crpg_data::Encounter,
    ) -> crpg_sim::EncounterSpec<'a> {
```

  `crpg-cli` owns `CombatAdapter` definition verbatim (`crates/crpg-cli/src/combat_apply.rs:65-73`):

```rust
/// Owned combat decode/bind state for one playback.
pub(crate) struct CombatAdapter {
    /// Owned production documents.
    loaded: LoadedCampaign,
    /// Authored placement identity to runtime entity, bound at init.
    entities: BTreeMap<Ulid, EntityId>,
    /// Whether `init` has been accepted.
    initialized: bool,
}
```

  Producer/constructor signatures: `pub(crate) fn combat_intents(loaded: LoadedCampaign) -> crpg_testkit::ApplyInput` (`combat_apply.rs:32`), `pub(crate) fn new(loaded: LoadedCampaign) -> Self` (`combat_apply.rs:77`), `pub(crate) fn start(&mut self, world: &mut World, encounter: Ulid) -> Result<(), String>` (`combat_apply.rs:91`), `fn apply_init(&mut self, world: &mut World, encounter_id: Ulid) -> Result<(), String>` (`combat_apply.rs:211`); `apply_init` resolves the encounter/ruleset at `combat_apply.rs:215-232`, collects abilities/outcome tables/placements/creatures/effects at `combat_apply.rs:233-275`, builds the local `EncounterSpec` at `combat_apply.rs:276-284`, and calls `crpg_sim::start_encounter(world, &spec)` at `combat_apply.rs:285`. Neither `SpecParts` nor `CombatAdapter` applies placement overrides.

**Overrides applied today: none at run time.** `Placement.overrides` appears in production source only in `crpg-data` validation/inventory and one `crpg-edit` empty construction (`crates/crpg-edit/src/intent/world.rs:150`); no `.overrides` read exists in `crpg-sim`, `crpg-script`, `crpg-server`, `crpg-godot`, or `crpg-cli` (search hits are `document.rs:443`, `inventory.rs:1297,1305`, `migrations/placements.rs:86`, `validation.rs:626,646`). Validation table and fit rules are in section 4. **No compiled `creature records` with overrides exist.**

### 2.4 Pages

**Authored page types (owned by `crpg-data`).** `EventGraph` definition verbatim (`crates/crpg-data/src/ir.rs:10-37`):

```rust
/// An independently stored or aggregate-owned authored event graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EventGraph {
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
    /// Initiating trigger.
    pub entry: Trigger,
    /// First node identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_NODE)))]
    pub start: Ulid,
    /// Nodes in authored order.
    pub nodes: Vec<Node>,
    /// Connections in authored order.
    pub edges: Vec<Edge>,
    /// Graph-local declarations.
    pub locals: Vec<VarDecl>,
}
```

  `TriggersDocument` (`crates/crpg-data/src/document.rs:474-487`) contains `area: Ulid`, `graphs: Vec<EventGraph>`, `note: Option<String>` (`document.rs:479-486`). `Quest` (`document.rs:315-336`) is the quest-state-machine document; `Triggers` and `Quest` are the two document kinds `campaign_interpreter` reads (`crates/crpg-script/src/campaign.rs:93-99`).

**Compiled page set (owned by `crpg-script`).** There is no separate compiled-page-set type: the builder returns an `Interpreter` directly. `campaign_placement_facts`, verbatim signature (`crates/crpg-script/src/campaign.rs:38`):

```rust
pub fn campaign_placement_facts(campaign: &LoadedCampaign) -> Vec<PlacementFacts> {
```

  `campaign_interpreter`, verbatim signature (`crates/crpg-script/src/campaign.rs:84-87`):

```rust
pub fn campaign_interpreter(
    campaign: &LoadedCampaign,
    vocabulary: PageVocabulary,
) -> Result<Interpreter, CampaignPagesError> {
```

  `Interpreter` definition verbatim (`crates/crpg-script/src/interpreter.rs:283-290`):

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

  `Interpreter::new`, verbatim signature (`interpreter.rs:675-680`):

```rust
    pub fn new(
        pages: Vec<EventGraph>,
        quests: &[Quest],
        subjects: SubjectIndex,
        vocabulary: PageVocabulary,
    ) -> Result<Self, Vec<PageProblem>> {
```

  `SubjectIndex::new` signature (`interpreter.rs:127`), `PlacementFacts` (`interpreter.rs:89-99`), `SubjectIndex` (`interpreter.rs:101-106`), `Interpreter::advance` (`interpreter.rs:765-770`). `campaign_interpreter` builds `SubjectIndex::new(campaign_placement_facts(campaign))` (`campaign.rs:88-89`), clones every `Triggers` graph and `Quest` in document key order (`campaign.rs:91-99`), then calls `Interpreter::new` (`campaign.rs:101`). Production caller: `crpg-godot` only, `open_prefix` calls `crpg_script::campaign_interpreter(&loaded, crpg_script::PageVocabulary::builtin())` at `crates/crpg-godot/src/core/mod.rs:932-940`. No `crpg-game` compiled page set or vocabulary-free page artifact exists.

### 2.5 Relation/side data

**Authored faction data (owned by `crpg-data`).** `Faction` definition verbatim (`crates/crpg-data/src/document.rs:390-407`):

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
```

  `FactionRelation` definition verbatim (`document.rs:409-419`):

```rust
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

**Runtime side data (owned by `crpg-sim` and `crpg-ai`).** `Side` definition verbatim (`crates/crpg-sim/src/combat/definition.rs:169-176`):

```rust
/// Which side a combatant or creature record fights on (ADR-0029 Amendment 1 S1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    /// Every combatant of this faction.
    Faction(Ulid),
    /// A combatant with no faction: a side of its own.
    Alone(EntityId),
}
```

  `pub fn side_of(world: &World, entity: EntityId) -> Option<Side>` (`definition.rs:182-190`) maps a combatant/record's `faction: Option<Ulid>` to `Faction` or `Alone`; `pub fn opposed(world: &World, a: EntityId, b: EntityId) -> bool` (`definition.rs:193-201`) currently returns `side_a != side_b` (`definition.rs:198`). `crpg-ai`'s `Sides` is a caller-built sorted list (`crates/crpg-ai/src/sides.rs:21-24`), `Sides::new` (`sides.rs:55-63`), `Sides::hostile` compares side ids (`sides.rs:79-84`). No relation table or relation→hostility predicate exists; `Faction.relations` is only reference-inventoried (`crates/crpg-data/src/inventory.rs:1269-1281`) and listed in `NOT_EXECUTED` (`runnable.rs:302-308`, owner `F0r`). Today's presentation "side" comes from faction display name or creature/placement name (`crates/crpg-godot/src/core/authority.rs:431-449`; `crates/crpg-cli/src/demo.rs:211-235`), not `Faction.relations`.

### 2.6 Seat plan

**Authored seat plan (owned by `crpg-data`).** `PlayerSlot` definition verbatim (`crates/crpg-data/src/document.rs:47-58`):

```rust
/// One slot of the authored seat plan (ADR-0039 A3.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlayerSlot {
    /// Slot name: 1–32 bytes of `[a-z0-9]+(-[a-z0-9]+)*`, unique in the list.
    pub slot: String,
    /// Creature placements this slot controls, in authored order; 0..=1024,
    /// and no placement in two slots.
    #[schemars(with = "Vec<crate::schema::UlidText>")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_PLACEMENT)))]
    pub controls: Vec<Ulid>,
}
```

  `Campaign.players: Option<Vec<PlayerSlot>>` (`document.rs:41-44`); constants `MAX_PLAYER_SLOTS = 64`, `MAX_SLOT_PLACEMENTS = 1024`, `MAX_SLOT_ID_BYTES = 32` (`document.rs:60-65`). Local validation is `fn validate_campaign_local(campaign: &Campaign) -> Result<(), DataError>` (`document.rs:662-701`); semantic reference/seat check is `fn walk_seats(tables: &Tables, docs: &BTreeMap<SourcePath, Document>, out: &mut Vec<Diagnostic>)` (`validation.rs:1758-1808`, called at `validation.rs:2229`), emitting `SeatNotCreature` (`validation.rs:1792-1804`).

**Derived seat source (owned by `crpg-data`).** `SeatPlan` definition verbatim (`crates/crpg-data/src/runnable.rs:21-33`):

```rust
/// Where a campaign's seat plan comes from (ADR-0039 A3.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatPlan<'a> {
    /// `Campaign.players` is present.
    Authored(&'a [PlayerSlot]),
    /// No `players`: one slot controls `encounter`'s first participant's side.
    Implicit {
        /// The seat encounter (Reading 8).
        encounter: Ulid,
    },
    /// No `players` and no entry-area encounter.
    Missing,
}
```

  `pub fn seat_plan(campaign: &LoadedCampaign) -> Option<SeatPlan<'_>>` (`runnable.rs:384-400`); `pub fn validate_runnable(campaign: &LoadedCampaign) -> Vec<Diagnostic>` (`runnable.rs:452-661`) emits `ImplicitSeatPlan`/`MissingSeatPlan` at `/players` (`runnable.rs:455-478`). No compiled seat plan exists; `seat_plan` computes from `LoadedCampaign` on each call.

### 2.7 Bounds and limits

**Authored bounds (owned by `crpg-data`).** `Area` (`crates/crpg-data/src/document.rs:108-134`) has `pub bounds: Bounds` (`document.rs:123-124`). `Bounds` definition verbatim (`crates/crpg-data/src/types.rs:287-299`):

```rust
/// Authored fixed-point bounding coordinates, without geometry validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bounds {
    /// Minimum XYZ coordinates.
    #[schemars(with = "[i32; 3]")]
    #[schemars(extend("x-fixed-point" = true))]
    pub min: [Fx16_16; 3],
    /// Maximum XYZ coordinates.
    #[schemars(with = "[i32; 3]")]
    #[schemars(extend("x-fixed-point" = true))]
    pub max: [Fx16_16; 3],
}
```

  Current production bounds readers: `crpg-godot`'s `pub(crate) fn encounter_bounds(loaded: &LoadedCampaign, parts: &SpecParts<'_>, participants: &[Ulid]) -> Result<([Fx16_16; 3], [Fx16_16; 3]), Fault>` (`crates/crpg-godot/src/core/authority/v4.rs:26-30`, reads first participant's area at `v4.rs:41-51`; called by `mod.rs:730-755` to `host.bind_area_bounds`); `crpg-server` binary's own `AreaConfig` JSON (`crates/crpg-server/src/main.rs:202-210`, bound at `main.rs:778-783`), not from campaign documents. No compiled bounds-per-area table exists.

**Content limits (owned by `crpg-data` and `crpg-persist`).** `CampaignLimits` definition verbatim (`crates/crpg-data/src/loader.rs:8-19`):

```rust
/// Bounds on one campaign's document set (ADR-0039 A3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CampaignLimits {
    /// Most bytes of one document.
    pub file_bytes: u64,
    /// Most documents in the set.
    pub entries: usize,
    /// Most directories below the campaign root in one path.
    pub depth: usize,
    /// Most bytes of all documents together.
    pub total_bytes: u64,
}
```

  `CAMPAIGN_LIMITS` verbatim (`loader.rs:21-27`):

```rust
/// The engine's limits; a contract may lower a number, raising one amends A3.1.
pub const CAMPAIGN_LIMITS: CampaignLimits = CampaignLimits {
    file_bytes: 16_777_216,
    entries: 65_536,
    depth: 128,
    total_bytes: 268_435_456,
};
```

  `ContentLimit` (`loader.rs:29-40`); `fn content_limit(files: &BTreeMap<SourcePath, Vec<u8>>, limits: &CampaignLimits) -> Result<(), DataError>` (`loader.rs:55-98`) runs in `load_campaign_with_limits` before path checks/reads (`loader.rs:376-388`). `WalkLimits` is a distinct type in `crpg-persist` (`crates/crpg-persist/src/walk.rs:82-93`) with the same four fields, and `walk_campaign` takes `&WalkLimits` (`walk.rs:396-401`); no conversion between the two exists. No `crpg-game` re-export exists.

### 2.8 Presentation tables

No `crpg-data` document type or shared table type exists for names/sides/abilities per entity; two private copies do:

- `crpg-godot` `Presentation` (`crates/crpg-godot/src/core/authority.rs:372-380`): fields `strings`, `placements`, `creatures`, `factions`, `abilities` (`authority.rs:375-379`); built by `pub(crate) fn from_loaded(loaded: &LoadedCampaign) -> Self` (`authority.rs:384`); resolves one combatant `(name, side)` by `pub(crate) fn combatant(&self, placement: Ulid) -> (String, String)` (`authority.rs:432-449`); abilities by `pub(crate) fn ability_table(&self) -> BTreeMap<Ulid, String>` (`authority.rs:453-458`). `PresentationRow`/`PresentationTable` definitions are at `crates/crpg-godot/src/core/client.rs:403-424`.

```rust
pub(crate) fn presentation_tables(
    host: &Host,
    player: PeerHandle,
    npc: PeerHandle,
    bound: &[(EntityId, Ulid)],
    presentation: &Presentation,
) -> Result<(PresentationTable, BTreeMap<NetId, String>), Fault>
```
  (`authority.rs:702-708`); it builds rows keyed by replica ids and abilities map (`authority.rs:709-742`).
- `crpg-cli` `Names` (`crates/crpg-cli/src/demo.rs:106-127`) and `Show::from_loaded` (`demo.rs:292-294`); `Names::combatant` resolves names/sides (`demo.rs:211-235`).

No public `PresentationTable` or ruleset/definition-level presentation type exists.

### 2.9 Locale and operation signature table

**Locale (owned by `crpg-data`).** `LocaleDocument` definition verbatim (`crates/crpg-data/src/document.rs:489-504`):

```rust
/// Explicit campaign-owned localized string table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LocaleDocument {
    /// Owning campaign identity.
    #[schemars(with = "crate::schema::UlidText")]
    #[schemars(extend("x-ref-kinds" = crate::inventory::ref_kinds(crate::inventory::ALLOWED_CAMPAIGN)))]
    pub campaign: Ulid,
    /// Locale matching the file stem.
    pub locale: String,
    /// Locale keys mapped to display text.
    pub strings: BTreeMap<String, String>,
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}
```

  It is parsed by `read_document`/`load_campaign` like every other document (`loader.rs:378-389`), constrained to `locale/<stem>.json` by `locale_shape` (`loader.rs:213-219`) and `check_layout` (`loader.rs:247-252`), and classified by `campaign_document_path` (`validation.rs:361`). Production consumers merge every `Document::Locale` in path order: godot `Presentation::from_loaded` (`authority.rs:390-396`) and cli `Names::from_loaded` (`demo.rs:141-148`).

**Operation signature table (owned by `crpg-data`).** `ActionsDocument` definition verbatim (`crates/crpg-data/src/actions.rs:20-37`):

```rust
/// One package's declared extension surface: `crpg.actions/1` (ADR-0039 X5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ActionsDocument {
    /// Preserved author annotation.
    #[serde(rename = "_note", default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The package's namespace (A1.1 part, not an engine namespace).
    pub namespace: String,
    /// Page actions, in authored order.
    pub actions: Vec<ActionSignature>,
    /// Page checks, in authored order.
    pub checks: Vec<ActionSignature>,
    /// Operations, in authored order.
    pub operations: Vec<OperationSignature>,
    /// Custom trigger ids, in authored order.
    pub triggers: Vec<TriggerDeclaration>,
}
```

  `OperationSignature` (`actions.rs:39-49`), `OperationTarget` (`actions.rs:51-61`), `TriggerDeclaration` (`actions.rs:63-69`), `OperationSignature::action_signature` (`actions.rs:71-79`), `ActionsDocument::declares` (`actions.rs:81-93`). `ActionSignatureStore` (`crates/crpg-data/src/action_signatures.rs:61-70`) and `ActionBundleIdentity` (`action_signatures.rs:51-59`) are the declaration store/identity; producer `pub fn read_action_signatures(bytes: &[u8]) -> Result<ActionSignatureStore, SignatureError>` (`action_signatures.rs:740`), `ActionSignatureStore::new` (`action_signatures.rs:553`). `EXECUTABLE_SET` (`crates/crpg-data/src/ir.rs:289-309`) lists engine page triggers/nodes/actions/checks; `ENGINE_NAMESPACES` (`ir.rs:311-315`) lists operation namespaces. No compiled operation signature table or runtime operation registry exists.

**Absent from the base (A3.1 items):** `crates/crpg-game`, `GameDefinition`, `compile`, authoritative-content digest, compiled page-set artifact, compiled encounter specs/records with overrides applied, relation table/hostility predicate, compiled seat plan, compiled area-bounds table, shared presentation tables, and game crate re-exports of `CAMPAIGN_LIMITS`/classifier.

## 3. Digest and identity

**Digest value type (owned by `crpg-data`).** `Digest` definition verbatim (`crates/crpg-data/src/types.rs:71-85`):

```rust
/// A BLAKE3 content digest encoded as exactly 64 lowercase hex characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, JsonSchema)]
#[schemars(with = "crate::schema::DigestText")]
pub struct Digest([u8; 32]);

impl Digest {
    /// Constructs a digest from all 32 supplied bytes.
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
    /// Borrows the complete digest bytes.
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}
```

  Its `FromStr` requires exactly 64 lowercase hex characters (`types.rs:87-112`); `Display` prints lowercase hex (`types.rs:124-131`); serde is text (`types.rs:133-147`).

**How it is computed.** `asset_digest`, definition verbatim (`crates/crpg-data/src/package.rs:240-244`):

```rust
/// BLAKE3 digest of `bytes`: the `AssetRecord.hash` a host records for an
/// imported source file. The same hash `assets_lock_digest` uses.
pub fn asset_digest(bytes: &[u8]) -> Digest {
    Digest::from_bytes(*blake3::hash(bytes).as_bytes())
}
```

  It hashes exactly the supplied bytes with unkeyed BLAKE3 (`package.rs:243`). `assets_lock_digest` computes over `write_assets_lock(lock)?` (`package.rs:246-249`); `write_assets_lock` calls `write_document(&Document::AssetsLock(...))` (`package.rs:293-296`), which validates local rules and returns `canonical_json` (`document.rs:627-631`); `canonical_json` recursively sorts keys with two-space pretty JSON and one final LF (`crates/crpg-data/src/canonical.rs:77-86`). `make_campaign_lock` stores that digest in `CampaignLock.assets_lock` (`package.rs:251-264`); `check_locks` recomputes it and compares it with the lock (`loader.rs:351-358`). The A3.1 canonical framing `(sorted source path, length, bytes)` over all authoritative document kinds except locale/assets-lock/ui/campaign-lock does not exist at base; no function takes a `LoadedCampaign` or document map and returns a `Digest` (only `asset_digest` and `assets_lock_digest` exist in `package.rs`, and `check_locks` uses only the latter at `loader.rs:352`).

**Every existing place that hashes document content (or state named like documents):**

- `crates/crpg-data/src/package.rs:242-243`: `asset_digest` — BLAKE3 over caller bytes; production caller `assets_lock_digest` at `package.rs:248` (search finds no other source caller).
- `crates/crpg-data/src/package.rs:247-248`: `assets_lock_digest` — BLAKE3 over canonical `AssetsLock` document bytes via `write_assets_lock`/`write_document`/`canonical_json`; called by `check_locks` (`loader.rs:352`) and `make_campaign_lock` (`package.rs:261`).
- `crates/crpg-data/src/action_signatures.rs:403-418`: `revision_of` — BLAKE3 hasher fed the capped canonical `BundleView` of `{version, bundle, actions}` (module doc `action_signatures.rs:13-16`; `ActionSignatureStore::new` sets it at `action_signatures.rs:553-563`; `read_action_signatures` verifies it at `action_signatures.rs:779-785`).
- `crates/crpg-sim/src/hash.rs:37-48`: `state_hash` — BLAKE3 over `serde_json::to_vec(world)`; `crates/crpg-sim/src/history.rs:1297-1308`: `history_hash` — BLAKE3 over serialized `HistoryWorld`. These hash simulation state, not campaign document bytes.
- `crates/crpg-persist/src/envelope.rs:215-235`: envelope digest — keyed BLAKE3 (`new_derive_key(DIGEST_CONTEXT)`) over header prefix plus stored body (save payload bytes, not campaign documents).
- `crates/crpg-server/src/quic.rs:912`: keyed BLAKE3 over a resume-proof message (not document content).

**Identity today.** Authored identity is `Campaign.id`, `Campaign.package`, `Campaign.version`, `Campaign.engine` (`document.rs:18-36`); the save header carries only `campaign_id` + `campaign_version` + recorded engine version (`crates/crpg-server/src/save.rs:5-20,87-94`); `SaveIdentity` has `campaign_id: Ulid` and `campaign_version: String` (`save.rs:88-94`). No authoritative-content digest exists in the save or in campaign identity at base.

**How a locale document is told apart from an authoritative one today.** Only by document kind/path: `Document::Locale(LocaleDocument)` (`document.rs:581-583`), `locale_shape` requiring `locale/<stem>.json` (`loader.rs:213-219`), `check_layout` matching the locale document to `locale_shape` and stem equality (`loader.rs:247-252`), and `campaign_document_path` including `locale_shape` (`validation.rs:361`). There is no helper partitioning documents into authoritative vs excluded kinds for hashing (search of `crpg-data` finds none); `validate` treats locale documents as ordinary documents for reference/coverage checks (`validation.rs:1871-1877`, `2147`), and both presentation readers merge every locale document (`authority.rs:390-396`, `demo.rs:141-148`). `NOT_EXECUTED` warns `crpg.locale` after the first locale document (`runnable.rs:295-301`, status "only one locale is read"). The locality exclusion in A3.1 (`crpg.locale/1`, `crpg.assets-lock/1`, `crpg.ui/1`, `crpg.campaign-lock/1`) is not implemented in any digest function.

## 4. Overrides (AT29)

**Representation (owned by `crpg-data`).** `Placement.overrides: BTreeMap<String, OverrideValue>` (`crates/crpg-data/src/document.rs:442-443`); keys are object-relative RFC 6901 JSON Pointers into the prefab shape (`document.rs:442`, migration header `crates/crpg-data/src/migrations/placements.rs:1-4`), values are untagged JSON-shaped `OverrideValue` (`crates/crpg-data/src/types.rs:188-206`). `OverrideValue` definition verbatim (`types.rs:188-206`):

```rust
/// One override value, written in the overridden field's own JSON shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum OverrideValue {
    /// JSON null.
    Null,
    /// JSON boolean.
    Bool(bool),
    /// JSON integer that fits `i64`; decoding always picks this for such a value.
    Integer(i64),
    /// JSON integer above `i64::MAX`; decoding picks this only for such a value.
    Unsigned(u64),
    /// JSON string.
    Text(String),
    /// JSON array.
    List(Vec<OverrideValue>),
    /// JSON object.
    Map(BTreeMap<String, OverrideValue>),
}
```

**The three AT29 paths as validated today:**

- `/stats/health` (any `/stats/<k>`): accepted for a creature (or item) prefab by `override_field(prefab, pointer)` at `crates/crpg-data/src/inventory.rs:452-464`, arm `(Document::Creature(_) | Document::Item(_), ["stats", _]) => Some(OverrideField::Fixed)` (`inventory.rs:456`). `override_fit` requires `OverrideValue::Integer(v)` fitting `i32` and rejects `Unsigned`/out-of-range (`inventory.rs:504-507`). It does not look up whether the stat key exists on the prefab or ruleset; `walk_overrides` checks only pointer resolution (`override_field`), fit, and asset-key cases (`crates/crpg-data/src/validation.rs:613-696`, pointer path at `validation.rs:646-677`). Nothing reads or applies the value at run time (`Placement.overrides` search in section 2.3).
- `/faction`: accepted only for a creature, as `OverrideField::NullableRef(ALLOWED_FACTION)` (`inventory.rs:457`); `override_fit` accepts `Null` or a text parsing as an object id (`inventory.rs:513-518`); reference ids are collected by `override_ids` (`inventory.rs:537-555`) and inventoried at `crates/crpg-data/src/inventory.rs:1305-1314`; `walk_overrides` emits no runtime action. It is not applied to `Creature.faction` or `CreatureState.faction` anywhere; `CreatureState.faction` is copied from the prefab (`crates/crpg-sim/src/creature.rs:235`) and `Combatant.faction` is read by `side_of` (`definition.rs:184,189`).
- `/model`: accepted for creature/item/prop as `OverrideField::AssetKey` (`inventory.rs:459-461`); `override_fit` requires `OverrideValue::Text` (`inventory.rs:509-512`); `walk_overrides` checks the text is in `assets.lock` via `asset_known` and emits `MissingAsset` if absent (`validation.rs:679-692`). No client or runtime loads a model override (the `not_executed` row at `runnable.rs:92-98` states "no client loads a placement's model override", owner `none`; creature/item/prop `/model` rows are `runnable.rs:239-259`).

**Where `not_executed` warnings are produced (T187, owned by `crpg-data`).** `Condition` (`crates/crpg-data/src/runnable.rs:35-50`), `NotExecutedRow` (`runnable.rs:52-67`), `NOT_EXECUTED` table (`runnable.rs:69-316`); the placement override rows are `runnable.rs:70-98`, including `/faction` and `/stats/*` with owner `F0j-1` (`runnable.rs:70-84`) and `/model` (`runnable.rs:92-98`). Evaluation: `pub fn not_executed_findings(campaign: &LoadedCampaign, rows: &[NotExecutedRow]) -> Vec<Diagnostic>` (`runnable.rs:403-406`) serializes every document with `serde_json::to_value` (`runnable.rs:417-425`), walks each row pattern (`runnable.rs:427-444`, `Walk::walk` `runnable.rs:708-766`), and emits `DiagnosticCode::NotExecuted` warnings via `push_warning` with `format!("{}; owner: {}", row.status, row.owner)` (`runnable.rs:717-724`). `validate_runnable` extends its findings with `not_executed_findings(campaign, NOT_EXECUTED)` (`runnable.rs:658`) and is itself sorted (`runnable.rs:659-660`); `validate_runnable`/`not_executed_findings` have **no production caller** at base (only definitions at `runnable.rs:403,452` and tests in `crates/crpg-data/tests/runnable.rs`, `runnable_contract.rs`). `crpg-data::validate` does not call them (`validation.rs:1816-2311`); `NOT_EXECUTED` rows are owned per the table and the `crpg-data` AGENTS rule says a wiring task never deletes its row (`crates/crpg-data/AGENTS.md:589-607`).

**What a compile would need to call (current items/facts, not recommendations).** Existing public/exposed items: `load_campaign`/`validate` (`loader.rs:363`, `validation.rs:1816`), `NOT_EXECUTED`/`not_executed_findings`/`validate_runnable` (`runnable.rs:70,403,452`), `Placement.overrides` (`document.rs:443`), `OverrideValue` (`types.rs:188`), `Placement::effective_tags` (`document.rs:451`). The table lookup and fit helpers are crate-private to `crpg-data`: `override_field` and `override_fit` are `pub(crate)` (`inventory.rs:452,499`), `walk_overrides` is private (`validation.rs:620`). No existing public function applies `/stats/<k>`, `/faction` or `/model` overrides to a `Creature`, a `Placement`, a `CreatureState` or an `EncounterSpec`, and no public `apply_overrides` type/function exists.

## 5. Pages and the executable set

**How `crpg-script` compiles a page set today.** `campaign_interpreter(campaign, vocabulary)` (`crates/crpg-script/src/campaign.rs:84-87`) builds `SubjectIndex` from `campaign_placement_facts` (`campaign.rs:88-89`), clones every `Document::Triggers` graph into `pages` and every `Document::Quest` into `quests` in `loaded.documents` key order (`campaign.rs:91-99`), then calls `Interpreter::new(pages, &quests, subjects, vocabulary)` (`campaign.rs:101`). `Interpreter::new` validates/freezes pages, quest rules, subject index and vocabulary, returning `Vec<PageProblem>` (`crates/crpg-script/src/interpreter.rs:666-680`); it sorts compiled pages by graph id (`interpreter.rs:746`) and returns `Interpreter` (`interpreter.rs:748-761`). `Interpreter` is not `Clone` (no `Clone` derive at `interpreter.rs:283-290`); `Interpreter::advance` signature is `pub fn advance(&self, world: &mut World, events: &[ScriptEvent], limits: Limits) -> AdvanceReport` (`interpreter.rs:765-770`).

**What `PageVocabulary` and `ActionBindings` need at construction.**

- `PageVocabulary` definition verbatim (`crates/crpg-script/src/pages.rs:110-120`):

```rust
/// Engine built-ins plus trusted extras; immutable.
///
/// Constructed only by [`PageVocabulary::builtin`] or
/// [`PageVocabulary::new`]; there is no mutator, no late registration and no
/// deserialization.
pub struct PageVocabulary {
    actions: ActionSignatureStore,
    checks: ActionSignatureStore,
    effect_handlers: BTreeMap<String, EffectHandler>,
    check_handlers: BTreeMap<String, CheckHandler>,
}
```

  `PageVocabulary::builtin() -> Self` (`pages.rs:194-196`) calls `Self::new(Vec::new(), Vec::new())`. `PageVocabulary::new`, verbatim signature (`pages.rs:207-210`):

```rust
    pub fn new(
        actions: Vec<EffectBinding>,
        checks: Vec<CheckBinding>,
    ) -> Result<Self, VocabularyError> {
```

  It extends `page_actions()`/`page_checks()` with the supplied signatures, builds two `ActionSignatureStore::new(Ulid::NIL, ...)` stores, installs built-in `quest.set`/`quest.is` handlers, then supplied handlers (`pages.rs:211-237`). `EffectBinding`/`CheckBinding` pair `ActionSignature` + fn pointer (`pages.rs:76-99`); handler types `EffectHandler = for<'a> fn(&PageContext<'a>, &ActionCall) -> Result<Vec<PageEffect>, HandlerError>` (`pages.rs:69-70`) and `CheckHandler = for<'a> fn(&PageContext<'a>, &ActionCall) -> Result<bool, HandlerError>` (`pages.rs:74`). Built-in ids/constants `QUEST_SET = "quest.set"`, `QUEST_IS = "quest.is"` (`crates/crpg-data/src/ir.rs:260-263`) and `page_actions`/`page_checks` (`ir.rs:279-287`) are supplied by `crpg-data` (dependency direction `crpg-script` -> `crpg-data`, `crates/crpg-script/Cargo.toml` deps; `pages.rs:19-22`).
- `ActionBindings` definition verbatim (`crates/crpg-script/src/bindings.rs:153-160`):

```rust
/// An immutable, validated table of trusted action bindings.
///
/// Constructed only by [`ActionBindings::new`]; there is no mutator, no
/// late registration, no hot replacement and no deserialization.
pub struct ActionBindings {
    declarations: ActionSignatureStore,
    handlers: BTreeMap<String, ActionHandler>,
}
```

  `ActionBindings::new`, verbatim signature (`bindings.rs:323-327`):

```rust
    pub fn new(
        declarations: ActionSignatureStore,
        identity: ActionBundleIdentity,
        bindings: Vec<ActionBinding>,
    ) -> Result<Self, BindingError> {
```

  It requires `identity == *declarations.identity()` (`bindings.rs:328-330`), at most `MAX_ACTION_SIGNATURES` bindings, unique/declared/complete bindings, and exact signature equality with declarations (`bindings.rs:331-371`). `ActionBinding` is `{ signature: ActionSignature, handler: ActionHandler }` (`bindings.rs:137-142`); `ActionHandler` is `for<'a> fn(&InvocationContext<'a>, &ActionCall) -> Result<Vec<CombatAction>, HandlerError>` (`bindings.rs:48-49`); `ActionBundleIdentity { bundle: Ulid, revision: Digest }` (`crates/crpg-data/src/action_signatures.rs:51-59`); `ActionSignatureStore::new(bundle: Ulid, signatures: Vec<ActionSignature>) -> Result<Self, SignatureError>` (`action_signatures.rs:553`). `ActionBindings::dispatch` signature (`bindings.rs:409-415`) runs T029a `validate_call`, T028 `validate_action(EndTurn)`, one handler, proposal limits, then `perform_action` on a staged clone (`bindings.rs:416-449`).

**Executable set.** `ExecutableSet` definition verbatim (`crates/crpg-data/src/ir.rs:289-301`):

```rust
/// What this engine build's page interpreter runs (ADR-0039 A3.8). Each
/// list is sorted ascending; `crpg-script`'s pin test keeps it true.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExecutableSet {
    /// Trigger `kind` words that run.
    pub triggers: &'static [&'static str],
    /// Node body `kind` words that run.
    pub nodes: &'static [&'static str],
    /// Declared page action ids.
    pub actions: &'static [&'static str],
    /// Declared page check ids.
    pub checks: &'static [&'static str],
}
```

  `EXECUTABLE_SET` is `triggers: &["death", "quest_state_change"]`, `nodes: &["action", "check", "wait"]`, `actions: &[QUEST_SET]`, `checks: &[QUEST_IS]` (`ir.rs:303-309`). `ENGINE_NAMESPACES` is the sorted array `area, check, combat, create, dialogue, item, level, party, quest, rest, var` (`ir.rs:311-315`). The script pin test is `crates/crpg-script/tests/executable_set.rs:58-164` (`executable_set_matches_the_interpreter`), checking interpreter acceptance equals `EXECUTABLE_SET` and `PAGES_CALL_OPERATIONS` is false (`executable_set.rs:163`).

**What "compile without operations" (A3.8) leaves out at base.** `PAGES_CALL_OPERATIONS: bool = false` is defined at `crates/crpg-script/src/pages.rs:30-32` and re-exported at `crates/crpg-script/src/lib.rs:34`; its comment says `false` until F0i and "`crpg-game`'s compile reads it (F0j-2)" (`pages.rs:31`). `crpg-script` has no operation registry/handler type: `PageVocabulary` holds only page effect/check handlers (`pages.rs:115-120`), `ActionBindings` maps action ids to `ActionHandler` returning `Vec<CombatAction>` (`bindings.rs:48-49,157-160`), and `Interpreter::new` takes only pages, quests, subjects and vocabulary (`interpreter.rs:675-680`). `crpg-data` has `ActionsDocument.operations` declarations (`actions.rs:33-34`) and `ActionsDocument::declares` includes operations (`actions.rs:81-93`), but no operation execution table. `validate_runnable`'s `unknown_action` check accepts declared ids and any id whose namespace is in `ENGINE_NAMESPACES` or declared by a package (`runnable.rs:561-592`), deliberately leaving namespace ids to `compile` (A3.8 says `crpg-data::validate` reports `unknown_action` only outside declared/engine namespaces and `compile` checks operation ids against the operation table and `PAGES_CALL_OPERATIONS`, ADR `docs/adr/0039-crpg-range-and-scope.md:1235-1244`; F0j-2 owns the operation table and World/Graph variable refusal, ADR lines `1265-1269`). World/Graph variable declarations are `VariableScope::World`/`Graph` (`types.rs:233-242`) and currently produce `not_executed` warnings for world/graph scope (`runnable.rs:134-154`), not compile errors. Thus F0j-1's compile without operations has no operation signature table input, no operation-id check, no operation handler binding, and no page-operation call policy; those are absent until F0j-2.

## 6. Lints

### 6.1 `tools/lint/deps.py`

`ALLOWED` table verbatim for the requested rows (`tools/lint/deps.py:48-60,68-69`):

```python
    "crpg-data":      ({"crpg-core"}, set()),
    "crpg-rules":     ({"crpg-core", "crpg-data"}, set()),
    "crpg-sim":       ({"crpg-core", "crpg-data", "crpg-rules"}, set()),
    "crpg-script":    ({"crpg-core", "crpg-data", "crpg-rules", "crpg-sim"}, set()),
    "crpg-persist":   ({"crpg-core", "crpg-data", "crpg-sim"}, set()),
    "crpg-testkit":   (None, {"crpg-godot"}),
    "crpg-server":    (None, {"crpg-godot", "crpg-edit"}),
```

  Full table is `tools/lint/deps.py:46-72`; `crpg-game` is not present. `IO_FREE_CRATES` and `IO_CRATES` verbatim (`deps.py:77-82`):

```python
# ADR-0024: crates that must stay free of sockets, async runtimes and TLS.
# A direct manifest entry for any of these, in any section (target tables
# included, renamed entries resolved), is a violation. Transitive edges are
# covered by the ALLOWED table: none of these crates may reach crpg-net-quic.
IO_FREE_CRATES = {"crpg-core", "crpg-data", "crpg-rules", "crpg-sim", "crpg-net"}
IO_CRATES = {"tokio", "quinn", "quinn-proto", "quinn-udp", "rustls", "ring", "mio", "socket2"}
```

  How checked: `dep_tables` collects `dependencies`, `dev-dependencies`, `build-dependencies` plus every `[target.<cfg>.<section>]` (`deps.py:101-124`); `real_name` resolves a renamed entry's `package` (`deps.py:127-138`); `build_graph` puts non-workspace names in the external graph (`deps.py:144-163`); `check_io_free` only iterates `IO_FREE_CRATES` and tests each external entry's direct dependency set against `IO_CRATES` (`deps.py:249-264`) — direct edges only, not transitive walk. `main` combines `check_godot + check_io_free + check_cycles(runtime_edges) + check_allowed + check_unsafe + check_build_scripts` (`deps.py:327-343`). `check_allowed` fails closed on a crate absent from `ALLOWED` (`deps.py:183-202`, message at `192`); `check_cycles` uses `[dependencies]` only (`deps.py:166-180,205-229`); `check_unsafe` requires `#![forbid(unsafe_code)]` in `src/lib.rs`, `src/main.rs`, and `src/bin/*.rs` (`deps.py:267-293`); `check_build_scripts` rejects `build.rs` and external build deps (`deps.py:296-324`).

**How `crpg-ai` was added in T152.** `git log --oneline --grep T152` at the base returns (newest first):

```text
507a5d4e Session 76: handover (T150a/b approved; T152, T152-fix and T154c fix rounds on PR #98; T153 next)
01a56426 Session 76: bookkeeping (T154c, T152, T056a/b and T150a/b done; T153 row; T154c follow-up; throughput 75–76)
4f39c06e T152-fix: tuple field after ) or ] is not a float literal
1423bc3f T152: determinism lint covers crpg-ai (full float ban)
```

  The T152 commit is `1423bc3fc74c6bfe3271fc617bb698b93e73bb39` ("T152: determinism lint covers crpg-ai (full float ban)", `git show --stat 1423bc3f`); it changed exactly `AGENTS.md`, `tools/lint/determinism.py`, `tools/lint/test_determinism.py` (`git show --name-status 1423bc3f`: M on those three). Its diff added `crpg-ai` to `CRATES` and `NO_FLOAT_CRATES` in `tools/lint/determinism.py`, updated the module doc comment, changed both root `AGENTS.md` ban lines, added `TestAiScope` (`test_ai_bans`, `test_ai_clean_passes`, `test_ai_stub_passes`) and updated `LINTED_CRATES`/`test_crates_list_is_exact` in `tools/lint/test_determinism.py`. The follow-up `4f39c06e` ("T152-fix") changed `tools/lint/determinism.py` and `tools/lint/test_determinism.py` for the float-literal regex boundary (`git show --stat 4f39c06e`). `crpg-ai`'s resulting entries are `tools/lint/determinism.py:67-69` and `crates/crpg-ai` is in `ALLOWED` at `deps.py:53`.

### 6.2 `tools/lint/determinism.py`

Current crate lists, verbatim (`tools/lint/determinism.py:66-69`):

```python
ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
CRATES = ["crpg-core", "crpg-rules", "crpg-sim", "crpg-nav", "crpg-ai"]
# Crates under the full float ban (no-float-crates scope).
NO_FLOAT_CRATES = ("crpg-core", "crpg-rules", "crpg-nav", "crpg-ai")
```

Current rule scopes, verbatim (`determinism.py:71-86`):

```python
# (crate name, rule name, regex)
RULES = [
    ("both", "no-hashmap", re.compile(r"\bHashMap\b")),
    ("both", "no-hashset", re.compile(r"\bHashSet\b")),
    ("both", "no-wallclock", re.compile(r"\b(SystemTime|Instant)\b|std::time::")),
    ("both", "no-thread", re.compile(r"std::thread")),
    ("both", "no-external-rng", re.compile(r"\brand::|thread_rng")),
    # `\bf(?:32|64)\b` missed every suffixed float literal: in `1.5f64` the
    # character before `f` is a digit, so there is no word boundary and the
    # type annotation was the only form the ban caught. A lookbehind for a
    # letter instead of a word boundary catches `1.5f64`, `1.0_f64` and
    # `to_f32`, while still leaving an identifier like `buf32` alone.
    ("no-float-crates", "no-float", re.compile(r"(?<![A-Za-z])f(?:32|64)\b")),
    # E006-A: `f64` is banned in crpg-sim too (`f32`-spatial only). A dedicated
    # scope so the f32 positions spec 2.4 requires keep passing.
    ("no-f64-crates", "no-f64", re.compile(r"(?<![A-Za-z])f64\b")),
```

The no-f64 selection is hard-coded in `check_file` (`determinism.py:255-282`), verbatim lines `272-276`:

```python
        applies = ("both",)
        if crate_name in NO_FLOAT_CRATES:
            applies = ("both", "no-float-crates")
        elif crate_name == "crpg-sim":
            applies = ("both", "no-f64-crates")
```

Thus at base `crpg-sim` is the only crate that receives `no-f64`; adding a crate to `CRATES` alone does not give it `no-f64` (`determinism.py:272-276`), and `crpg-game` is absent from both lists (`determinism.py:67-69`). `main` scans every `.rs` file under each crate in `CRATES` (`determinism.py:285-306`) and when root has a `Cargo.toml`, absent crate sources report `missing-crate` (`determinism.py:285-301`). Other self-test-visible facts: `scan_targets` handles doc fences and comments (`determinism.py:217-252`), `check_file` checks escapes (`determinism.py:266-271`) and rules (`determinism.py:277-281`).

**Self-tests (`tools/lint/test_*.py`) — test names:**

- `tools/lint/test_deps.py` (classes/tests at `test_deps.py:92-528`): `TestCleanGraph`: `test_clean`, `test_external_dev_dependency_is_fine`, `test_legal_target_specific_dependency_is_fine`; `TestCycle`: `test_cycle`, `test_target_specific_cycle`; `TestUpwardEdge`: `test_upward`, `test_upward_dev_dependency`, `test_upward_build_dependency`; `TestTargetSpecificTables`: `test_upward_target_dependency`, `test_upward_target_dev_dependency`, `test_target_dependency_on_godot`; `TestRenamedDependencies`: `test_renamed_workspace_crate_is_still_an_edge`, `test_renamed_godot_is_still_godot`, `test_renamed_dependency_in_a_target_table`, `test_workspace_inherited_dependency_keeps_its_key`; `TestUnknownCrate`: `test_crate_missing_from_the_table_fails_closed`; `TestGodotRule`: `test_non_godot_depends_on_godot`, `test_non_godot_dev_depends_on_godot`, `test_godot_depends_on_godot_ok`, `test_testkit_may_not_depend_on_the_godot_bridge`, `test_testkit_may_depend_on_a_simulation_crate`; `TestUnsafeRule`: `test_missing_forbid_attribute_fails`, `test_bom_prefixed_root_still_counts`, `test_crate_with_no_root_fails`, `test_extra_binary_target_needs_its_own_attribute`, `test_compliant_extra_binary_passes`; `TestBuildScripts`: `test_crate_root_build_rs_fails`, `test_external_top_level_build_dependency_fails`, `test_external_target_build_dependency_fails`, `test_workspace_build_edge_does_not_trip_the_external_ban`, `test_clean_tree_has_no_build_script_violations`; `TestNetQuicPlacement`: `test_net_quic_may_depend_on_net`, `test_net_quic_may_not_depend_on_sim`, `test_net_may_not_depend_on_net_quic`, `test_server_may_depend_on_net_quic`; `TestIoFreeCrates`: `test_net_with_tokio_dependency_fails`, `test_net_with_tokio_dev_dependency_fails`, `test_net_with_target_rustls_fails`, `test_net_with_renamed_tokio_fails`, `test_every_io_free_crate_is_banned_every_io_crate`, `test_net_quic_may_name_every_io_crate`, `test_server_may_name_tokio`. `TestIoFreeCrates::test_every_io_free_crate_is_banned_every_io_crate` hard-codes the current five crates and eight I/O names (`test_deps.py:505-517`).
- `tools/lint/test_determinism.py` (classes/tests at `test_determinism.py:354-866`): `TestClean`: `test_clean_tree_passes`; `TestBannedPatterns`: `test_banned_patterns_are_detected`; `TestSkips`: `test_banned_pattern_in_comment_passes`, `test_escape_with_reason_passes`, `test_escape_without_reason_fails`; `TestFloatScope`: `test_float_in_core_fails`, `test_float_in_rules_fails`, `test_f32_in_sim_passes`, `test_f64_in_sim_fails`, `test_f64_suffix_literal_in_sim_fails`, `test_f32_suffix_literal_in_sim_passes`, `test_unsuffixed_literal_in_sim_passes`; `TestFloatLiterals`: `test_suffixed_literal_fails`, `test_underscore_suffixed_literal_fails`, `test_identifier_ending_in_the_token_passes`; `TestUnsupportedFloatLiterals`: `test_float_literal_unsuffixed_fails`, `test_float_literal_exponent_fails`, `test_float_literal_in_string_pass`, `test_plain_integer_stays_clean`, `test_integer_with_method_stays_clean`, `test_range_and_member_access_pass`, `test_range_only_pass`, `test_multi_digit_range_bound_pass`, `test_tuple_field_after_call_passes`, `test_tuple_field_after_index_passes`, `test_tuple_field_after_dynamic_index_passes`, `test_tuple_field_after_call_in_comparison_passes`, `test_parenthesised_literal_fails`, `test_bracketed_literal_fails`, `test_call_with_leading_dot_literal_fails`, `test_assigned_literal_fails`, `test_hex_int_pass`, `test_char_literal_pass`; `TestStringEscapeMasking`: `test_escape_marker_inside_string_does_not_suppress`, `test_rule_from_violation_handles_spaced_path`; `TestDoctests`: `test_doctest_body_is_scanned`, `test_inner_doc_comment_doctest_is_scanned`, `test_doc_prose_outside_a_fence_is_not_scanned`, `test_text_fence_is_not_scanned`, `test_ignore_fence_is_not_scanned`; `TestBlockComments`: `test_single_line_block_comment_passes`, `test_multiline_block_comment_passes`, `test_nested_block_comment_passes`, `test_code_after_a_block_comment_is_still_scanned`, `test_block_comment_opener_in_a_string_does_not_swallow_the_file`, `test_unterminated_block_comment_is_reported`; `TestEncoding`: `test_bom_does_not_hide_a_violation_on_line_one`; `TestNavScope`: `test_nav_bans`, `test_nav_clean_passes`, `test_nav_stub_passes`; `TestAiScope`: `test_ai_bans`, `test_ai_clean_passes`, `test_ai_stub_passes`; `TestCrateCoverage`: `test_workspace_with_all_crates_passes`, `test_missing_crate_fails_at_workspace_root`, `test_crate_without_sources_fails`, `test_fixture_root_still_skips_absent_crates`, `test_missing_crate_reported_before_file_violations`; `TestScopeIsPinned`: `test_crates_list_is_exact`, `test_repository_passes`. `TestScopeIsPinned::test_crates_list_is_exact` asserts exact `CRATES == ["crpg-core", "crpg-rules", "crpg-sim", "crpg-nav", "crpg-ai"]` and exact `NO_FLOAT_CRATES == ("crpg-core", "crpg-rules", "crpg-nav", "crpg-ai")` (`test_determinism.py:852-863`); there is no `no-f64`/`NO_F64_CRATES` tuple yet.

## 7. Walker and limits

**`crpg-persist` walker (T192, `crates/crpg-persist/src/walk.rs`).** Module doc says "Bounded, payload-neutral campaign-directory walker (T192, ADR-0039 A3.3)" (`walk.rs:1-6`); re-exported at crate root (`crates/crpg-persist/src/lib.rs:21-24`). Public entry points, verbatim signatures:

```rust
pub fn walk_campaign<F: WalkFs, K: Ord, E>(
    fs: &F,
    root: &Path,
    limits: &WalkLimits,
    classify: impl FnMut(&str) -> Result<Option<K>, E>,
) -> Result<BTreeMap<K, Vec<u8>>, WalkError<E>> {
```
(`walk.rs:395-403`; body delegates at `walk.rs:402`).

```rust
#[allow(clippy::type_complexity)]
pub fn walk_campaign_with_paths<F: WalkFs, K: Ord, E>(
    fs: &F,
    root: &Path,
    limits: &WalkLimits,
    classify: impl FnMut(&str) -> Result<Option<K>, E>,
) -> Result<(BTreeMap<K, Vec<u8>>, Vec<PathBuf>), WalkError<E>> {
```
(`walk.rs:407-414`; body through `walk.rs:426`).

  Supporting public surface (same file, re-exported `lib.rs:21-24`): `ROOT_LOGICAL = "<campaign-root>"` (`walk.rs:16`), `EntryKind` (`walk.rs:19-29`), `WalkFs` trait (`walk.rs:31-44`), `RealFs` (`walk.rs:46-68`), `WalkLimits` (`walk.rs:82-93`), `WalkOp` (`walk.rs:95-117`), `WalkIoKind` (`walk.rs:119-151`), `WalkLimit` (`walk.rs:153-175`), `WalkError<E>` (`walk.rs:177-203`). Walker properties in code: sorted by `as_encoded_bytes` (`walk.rs:306`), names listed with `remaining + 1` budget (`walk.rs:294-305`), depth checked before recursion (`walk.rs:287-293`), files read through `take(file_bytes + 1)` (`walk.rs:370-375`), per-file/total limits checked (`walk.rs:376-388`), symlinks refused (`walk.rs:340-362`; `RealFs` uses `symlink_metadata` at `walk.rs:52-55`). `WalkFs` trait differs from the private traits in `crpg-cli` (`main.rs:1062-1066`) and `crpg-godot` (`authority.rs:191-198`).

**Classifier.** `crpg-data` owns `campaign_document_path`, verbatim signature (`crates/crpg-data/src/validation.rs:337`):

```rust
pub fn campaign_document_path(value: &str) -> Result<Option<SourcePath>, DataError> {
```

  It accepts the exact document path families and returns `None` for non-documents (`validation.rs:329-366`); it shares `area_file`/`family`/`locale_shape` with the loader layout (`validation.rs:337-338`; `crates/crpg-data/src/loader.rs:202-219`). Its result type fits the walker's `classify: impl FnMut(&str) -> Result<Option<K>, E>` with `K = SourcePath`, `E = DataError` (`walk.rs:396-401`, `validation.rs:337`).

**`CAMPAIGN_LIMITS`.** Defined in `crates/crpg-data/src/loader.rs:21-27` (`pub const CAMPAIGN_LIMITS: CampaignLimits`), with `CampaignLimits` at `loader.rs:8-19` and `ContentLimit` at `loader.rs:29-40`; passed to `load_campaign_with_limits` by `load_campaign` (`loader.rs:367`) and enforced before parsing (`loader.rs:376`, `content_limit` `loader.rs:54-98`). It is a different type from `WalkLimits` (`crates/crpg-persist/src/walk.rs:82-93`), and no `From`/conversion implementation exists in either file; `walk_campaign` currently requires `&WalkLimits` (`walk.rs:399`). A `crpg-game` re-export does not exist.

**Who calls them today.** `walk_campaign`/`walk_campaign_with_paths`: only `crates/crpg-persist/tests/walk.rs` (via `walk_with` at `walk.rs:30`, `walk_fake` `walk.rs:33`, `walk_fake_paths` `walk.rs:37`; direct calls at `tests/walk.rs:243,280,391,464,613,625,930,935,944,954,968,1006,1012,1021`) and internal delegation `walk.rs:402`; no production caller calls the persist walker. `campaign_document_path`: production callers `crates/crpg-cli/src/main.rs:1272` (`collect_file_entry`, called from the CLI private walker) and `crates/crpg-godot/src/core/authority.rs:352` (`collect_file_entry`, called from the godot private walker); tests include `crates/crpg-godot/src/core/authority/tests.rs:398`, `crates/crpg-data/tests/*`, `crates/crpg-cli/tests/*`. `CAMPAIGN_LIMITS`: production caller only `crates/crpg-data/src/loader.rs:367`; tests in `crates/crpg-data/tests/content_limits*.rs`. `WalkLimits`: only `crates/crpg-persist/tests/walk.rs` (e.g. `tests/walk.rs:13,30-37`); no production code constructs one. The two private walkers remain at base: godot `collect_campaign`/`collect_into`/`collect_file_entry` (`crates/crpg-godot/src/core/authority.rs:272-370`) and cli `collect_campaign_files`/`collect_campaign_files_with`/`collect_campaign_files_and_paths_with`/`collect_into`/`collect_file_entry` (`crates/crpg-cli/src/main.rs:1137-1300`); neither calls `crpg-persist::walk_campaign`.

## 8. Callers that would switch to the definition later

- **`crpg-server`.** No campaign-file boot path exists today: `Config` is a JSON config with `campaign_id`, `campaign_version`, optional `area` bounds, optional `ai` file, `movement`, etc. (`crates/crpg-server/src/main.rs:173-209`); `serve` reads invitations/AI, spends incarnation, and loads the host save with `load_host_file` (`main.rs:739-765`), then binds area bounds from the config's `AreaConfig` (`main.rs:202-210,778-783`) and runs the host (`main.rs:795-840`). `crates/crpg-server/Cargo.toml:16-56` has no `crpg-data` edge (and no `crpg-game` edge); the crate contract records no `crpg-data` edge and its tests build authorities from the checked-in `HistoryWorld` fixture (`crates/crpg-server/AGENTS.md:243-246,260,284-287`), and the save format is `crates/crpg-server/src/save.rs:1-26`.
- **`crpg-cli`.** `play::run` collects with `collect_campaign_files` (`crates/crpg-cli/src/play.rs:54`), loads with `load_for_command` (`play.rs:58`), runs `crpg_data::validate(&loaded)` (`play.rs:62`), picks `first_encounter` (`play.rs:66-77`), builds `Show::from_loaded` (`play.rs:78`) and `CombatAdapter::new` (`play.rs:79`), then `adapter.start` (`play.rs:81`). `demo::run` does collection at `crates/crpg-cli/src/demo.rs:50`, load at `demo.rs:54`, validate at `demo.rs:58`, `Show::from_loaded` at `demo.rs:66-69`, `CombatAdapter::new` at `demo.rs:71`, `play_replay` at `demo.rs:96`. `run_validate` at `crates/crpg-cli/src/main.rs:1639-1652` collects at `1639-1640` and calls `validate_with_engine_version` (`1558-1563`). `run_combat_replay_with` at `main.rs:2619-2642` collects (`2626`), loads (`2630`), validates (`2634`), creates adapter (`2638`), runs `play_and_verify` (`2639`). Private collector entry `collect_campaign_files` (`main.rs:1137-1139`) / `collect_file_entry` classifier call (`main.rs:1272`), loader `load_with_engine_version` (`main.rs:1569-1585`) and `load_for_command` (`main.rs:1912-1922`), adapter assembly (`combat_apply.rs:32-35,66-83,211-323`).
- **`crpg-godot`.** All opens funnel through `BridgeCore::open_prefix` (`crates/crpg-godot/src/core/mod.rs:899-1043`): `collect_campaign(&RealFs, Path::new(campaign_dir))` (`mod.rs:907`), engine parse + `crpg_data::load_campaign` (`mod.rs:911-925`), `crpg_data::validate` with first-finding refusal (`mod.rs:926-929`), pages via `crpg_script::campaign_interpreter(&loaded, PageVocabulary::builtin())` (`mod.rs:932-940`), `first_encounter` when no encounter id (`mod.rs:942-950`), `SpecParts::load` (`mod.rs:967-970`), `HistoryWorld::start_encounter_in_mode(&parts.spec(encounter), mode)` (`mod.rs:975-978`), `Presentation::from_loaded` (`mod.rs:994`) and `grants` (`mod.rs:1017-1021`). `open_guarded`/`open_v4_guarded` call `open_prefix` (`mod.rs:617`/`718`), so all `open*` use it (`mod.rs:186-405`). Private collector is `collect_campaign` at `crates/crpg-godot/src/core/authority.rs:272-304`, classifier call at `authority.rs:352`; `first_encounter` `authority.rs:691-699`; `SpecParts` `authority.rs:746-832`; `Presentation` `authority.rs:374-459`.

## 9. Testkit

**Wiring.** `crates/crpg-testkit/Cargo.toml` verbatim (lines 1-39):

```toml
[package]
name = "crpg-testkit"
version = "0.1.0"
edition.workspace = true
license.workspace = true

[dependencies]
# Plain testkit -> sim normal dependency: permitted by the ALLOWED table and
# matching the ratified E005 one-way rule (testkit may reach sim; sim never
# reaches testkit, including through dev-dependencies).
crpg-sim = { path = "../crpg-sim" }
# Replay format (T009a): serde + serde_json via the existing workspace
# dependencies. Both are already in the workspace graph (crpg-sim serializes
# through them), so no new package or version enters the lockfile's novel set.
serde = { workspace = true }
serde_json = { workspace = true }

[dev-dependencies]
# Tests name EntityId directly (tracked live ids). Same direction, tests only.
crpg-core = { path = "../crpg-core" }
# T016c combat adapter (tests only): production content loading through
# crpg-data (load_campaign, SourcePath, Document, validate) and the exact
# trace oracle type from crpg-rules (Outcome). Both are existing workspace
# members; the lock grows by these edge entries only. Approved in-session
# 2026-09-26; ALLOWED already permits testkit -> {anything but crpg-godot}.
crpg-data = { path = "../crpg-data" }
crpg-rules = { path = "../crpg-rules" }
# T037e authored movement suite (tests only): the host under a v4 client over
# real campaign data. crpg-server, crpg-net and crpg-nav are existing
# workspace path crates (T037 Question 1 (a), approved 2026-11-15), so the
# lock grows by these edge entries only and no package is added.
crpg-nav = { path = "../crpg-nav" }
crpg-net = { path = "../crpg-net" }
crpg-server = { path = "../crpg-server" }
# T056b MVP AI behaviour suite (tests only): crpg-ai is the decision under
# test and crpg-nav the mesh the host routes on. Both are existing workspace
# members, so the lock grows by these edge entries only; approved in D62
# (Question 2), and ALLOWED already permits testkit -> {anything but crpg-godot}.
crpg-ai = { path = "../crpg-ai" }
```

  Testkit's `ALLOWED` row is `(None, {"crpg-godot"})` (`tools/lint/deps.py:68`); it has no `crpg-game` edge at base. Root `AGENTS.md:36-42` states the one-way testkit rule and that a higher crate may dev-depend on testkit only when every normal dependency testkit brings is already a legal dependency and testkit does not depend back; A3.2 specifically forbids `crpg-game` dev-depending on testkit (`docs/adr/0039-crpg-range-and-scope.md:1016-1019`).

**Existing cross-layer test to copy.** `crates/crpg-testkit/tests/combat_replay.rs`, test `production_content_loads_and_initializes` (`combat_replay.rs:228-316`): loads `campaigns/fixtures/combat_basic` through `tests/support/combat.rs::CombatContent::load` (`crates/crpg-testkit/tests/support/combat.rs:281-309`), which uses production `crpg_data::load_campaign`, checks `crpg_data::validate(&loaded).is_empty()`, asserts index/canonical parity, then drives production `crpg_sim` start/action paths (`combat_replay.rs:229-316`). A second cross-layer content test is `crates/crpg-testkit/tests/host_movement.rs::k1_authored_area_binds` (`host_movement.rs:663-690`). Golden test consumers include `crates/crpg-testkit/tests/combat_replay.rs:1014-1026` (`native_target_golden_replay`, `portable_repeatability_without_golden`).

## 10. Risks

- No `crpg-game` row in `ALLOWED`: any new crate without a row fails closed at `tools/lint/deps.py:190-193`; the table has no `crpg-game` entry at `deps.py:46-72`.
- Adding `crpg-game` only to `CRATES` does not apply `no-f64`: `tools/lint/determinism.py:272-276` hard-codes `elif crate_name == "crpg-sim"`, and `NO_FLOAT_CRATES` (`determinism.py:69`) excludes it; a named `NO_F64_CRATES`/tuple change is needed (`docs/adr/0039-crpg-range-and-scope.md:1027-1034`).
- `TestScopeIsPinned::test_crates_list_is_exact` and `test_determinism.py` pin exact `CRATES`/`NO_FLOAT_CRATES` lists, so the named tuple addition breaks current exact assertions until tests change (`tools/lint/test_determinism.py:852-863`).
- `IO_FREE_CRATES` has no `crpg-game` or `crpg-script` at base (`tools/lint/deps.py:81`); the check is direct-edge only (`deps.py:249-264`), so both must be added for the property to hold across `crpg-game`'s row, and the self-test hard-codes only five crates (`test_deps.py:505-517`).
- `deps.py` cycles are checked over `[dependencies]` only (`deps.py:166-180,205-229`), so a forbidden dev-only testkit edge (`crpg-game` -> `crpg-testkit`) is not caught by `check_cycles`; the testkit exclusion only excludes `crpg-godot` (`deps.py:68`).
- Root `AGENTS.md:43-48` currently names `crpg-core`, `crpg-rules`, `crpg-sim`, `crpg-ai` only; F0j-1's required edits to both ban lines and the agent-log attribution rule (`AGENTS.md:81-85`) are outside the code lint, and no `crates/crpg-game`/`docs/architecture/crpg-game.md` exists (`AGENTS.md:59-65`).
- A new crate root must carry `#![forbid(unsafe_code)]` in `src/lib.rs`/`src/main.rs`/`src/bin/*.rs`, have no `build.rs`, and no external build dependencies (`tools/lint/deps.py:267-293,296-324`).
- `crpg-data::CampaignLimits`/`CAMPAIGN_LIMITS` (`crates/crpg-data/src/loader.rs:10-27`) and `crpg-persist::WalkLimits` (`crates/crpg-persist/src/walk.rs:82-93`) are distinct types with no conversion; `walk_campaign` takes `&WalkLimits` (`walk.rs:399`), so re-exporting `CAMPAIGN_LIMITS` alone cannot be passed as `WalkLimits` at base.
- Two private walkers remain (`crates/crpg-godot/src/core/authority.rs:272-370`, `crates/crpg-cli/src/main.rs:1137-1300`) with private `WalkFs` traits (`authority.rs:191-198`, `main.rs:1062-1066`), unlike `crpg-persist`'s `WalkFs` (`walk.rs:31-44`); switching only one later can leave different refusal/order behavior.
- Overrides are validated but never applied (`Placement.overrides` only in `crates/crpg-data/src/document.rs:442-443`, `validation.rs:613-696`, `inventory.rs:452-555`); implementing `compile` cannot reuse any existing application function, and `walk_overrides`/`override_field`/`override_fit` are private/crate-private (`validation.rs:620`, `inventory.rs:452,499`).
- `not_executed_findings` and `validate_runnable` have no production callers (`crates/crpg-data/src/runnable.rs:403,452`); `NOT_EXECUTED` still owns `/faction` and `/stats/*` to `F0j-1` and `/model` to `none` (`runnable.rs:70-98`), and the data AGENTS rule says a wiring task never deletes a row (`crates/crpg-data/AGENTS.md:603-606`), while `validate_runnable` includes `implicit_seat_plan` which fires on every shipped campaign (`runnable.rs:1-8,455-465`).
- `crpg-script` compile currently returns the concrete `Interpreter` holding handler pointers (`crates/crpg-script/src/interpreter.rs:283-290`, `campaign.rs:84-101`); `PAGES_CALL_OPERATIONS` is false (`pages.rs:30-32`), so a `crpg-game` compile cannot validate operation ids/World-Graph variable refusal without F0j-2's operation table and policy (`docs/adr/0039-crpg-range-and-scope.md:1235-1244,1265-1269`).
- `crpg-data::validate` has warnings and callers refuse any finding in several paths: godot refuses first finding (`crates/crpg-godot/src/core/mod.rs:926-929`), cli play/demo/combat refuse any (`play.rs:62-65`, `demo.rs:58-61`, `main.rs:2634-2637`), and `validate_runnable` warnings are kept out of `validate` for this reason (`runnable.rs:1-8`); moving findings into compile/validate changes existing campaign acceptance.
- Existing campaign entry is not used by open paths: godot/cli use `first_encounter` (`authority.rs:691-699`, `play.rs:73,262`), while `entry.area` only drives data `runnable` helpers (`runnable.rs:352-369`); switching to `Campaign.entry` changes which encounter/start is chosen.
- Existing identity/save has only `campaign_id`/`campaign_version` (`crates/crpg-server/src/save.rs:5-20,87-94`); there is no digest field, and the only document-content digests are the assets-lock and action-signature revisions (`package.rs:247-248`, `action_signatures.rs:403-418`), so a new digest framing cannot reuse an existing campaign digest.
- `assets_lock_digest` calls `write_document`/`canonical_json` over `AssetsLock` (`package.rs:247-248,293-296`, `document.rs:627-631`) while A3.1's digest framing (`sorted path, length, bytes`, excluding locale/assets-lock/ui/campaign-lock) does not exist; locale only distinguished by `Document::Locale`/`locale_shape` (`document.rs:581-583`, `loader.rs:213-219,247-252`).
- Existing testkit goldens are pinned per native target by `combat_replay.rs:1014-1026`/`srd_replay.rs` and sim goldens by `crates/crpg-sim/tests/surface_golden.rs` and history/movement golden suites; any change to specs/records/start assembly moves hashes, and `crpg-testkit` loads real campaigns (`tests/support/combat.rs:281-309`, `tests/support/srd.rs:246-260`).
- `crpg-server/Cargo.toml:16-56` has no `crpg-data` edge and its binary boot uses config/save (`crates/crpg-server/src/main.rs:173-209,739-783`); moving campaign assembly below server without adding the approved `crpg-game` edge later leaves server boot unchanged and risks a duplicate campaign parser.
- `crpg-edit` cannot link `crpg-game` (its row is core/data/rules at `tools/lint/deps.py:61`, and ADR notes the editor reaches compile-side diagnostics through `crpgc validate`, `docs/adr/0039-crpg-range-and-scope.md:1271-1274`), so any new public compile API cannot be consumed by the editor directly.
- `crpg-game` must not add `blake3` (`docs/adr/0039-crpg-range-and-scope.md:969-970`); root rule says no dependencies without being asked (`AGENTS.md:52`), and `crpg-data` already owns `asset_digest` (`package.rs:242`).

## Agent log

- 2026-12-23 (UTC) · opencode-go/deepseek-v4.1-flash + T193-facts · Recorded the F0j-1 fact pack at base 886199b so the T193 contract writer has exact file:line facts for compile inputs, digest, overrides, pages, lints, walker, callers, testkit and risks.
