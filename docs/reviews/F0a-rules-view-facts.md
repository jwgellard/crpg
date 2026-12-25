# F0a facts: rules view of a record

## 1. Header

- Base commit: `92812f1c11c0b407c09f7da0e4c2e9d5cc63c02c` (`git rev-parse HEAD`)
- Date: 2026-12-22 (UTC)
- `wc -l` of every file under `crates/crpg-sim/src/combat/`:

| file | lines |
|---|---:|
| `crates/crpg-sim/src/combat/convert.rs` | 291 |
| `crates/crpg-sim/src/combat/definition.rs` | 950 |
| `crates/crpg-sim/src/combat/entry.rs` | 300 |
| `crates/crpg-sim/src/combat/error.rs` | 306 |
| `crates/crpg-sim/src/combat/mod.rs` | 192 |
| `crates/crpg-sim/src/combat/plan.rs` | 545 |
| `crates/crpg-sim/src/combat/resolve.rs` | 353 |
| `crates/crpg-sim/src/combat/rounds.rs` | 582 |
| `crates/crpg-sim/src/combat/start.rs` | 1177 |
| `crates/crpg-sim/src/combat/tests.rs` | 782 |
| `crates/crpg-sim/src/combat/view.rs` | 182 |
| **total** | **5660** |

## 2. Where combat builds a view today

The one view the action plan uses is the group `action_plan` + `view_modifiers` +
`combatant_tags` + `bonus_modifiers` + `rebuild_modifier` + `int_definitions` +
`base_block` + `query_int` (all marked **[plan]** below).

### `action_plan` — `crates/crpg-sim/src/combat/plan.rs:29-223` **[plan]**

```rust
pub(crate) fn action_plan(
    world: &World,
    mut scratch: Interners,
    entry: &AbilityDefinition,
    actor: EntityId,
    target: EntityId,
) -> Result<ActionPlan, CombatError>
```

- Output: `Result<ActionPlan, CombatError>` (`plan.rs:29-35`); `ActionPlan` fields
  `pipeline, roll_tag, actor_stats, target_stats, actor_tags, target_tags, actor_mods, target_mods, against`
  at `plan.rs:9-23`.
- Inputs: `World::combat()` -> `CombatState.definition` and `.round` (`plan.rs:36-38`,
  `world.rs:1416`), `World::combatants()` -> actor/target `Combatant.health`,
  `.attributes`, `.attached`, `.tags` (`plan.rs:39-45`, `world.rs:1235`, `mod.rs:82-115`),
  `World::interners()` tag `COMBAT_ROLL_TAG` (`plan.rs:46-51`, `world.rs:1431`);
  `definition.health_stat`, `attribute_names`, `derived`, `effects` (`plan.rs:52-61`);
  `entry.defense`, `entry.bonus_stats` (`plan.rs:62-71`).
- Builds: `int_definitions` (`plan.rs:52-57`), policies map (`plan.rs:58-71`),
  `ModifierPipeline::new` (`plan.rs:72-73`), `base_block` for actor and target
  (`plan.rs:74-85`), `combatant_tags` (`plan.rs:87-92`), `view_modifiers` with
  `Folds` (`plan.rs:93-119`), `QueryContext`s (`plan.rs:123-143`), `against`
  queries (`plan.rs:144-189`), bonus stat queries and synthetic `bonus_modifiers`
  (`plan.rs:190-211`).
- Scratch interner: caller clones `world.interners()` before the call (`plan.rs:31`;
  callers at `plan.rs:440`, `resolve.rs:158-159`, `preview/mod.rs:342`, `tests.rs:398`);
  `int_definitions`/`base_block`/`rebuild_modifier` intern into that clone
  (`convert.rs:224-248`, `convert.rs:261-270`, `view.rs:65`) and nothing is written
  back to the world (`plan.rs:25-28`).
- Callers: `admit` stat stage `plan.rs:440`; `resolve_use` `resolve.rs:159`;
  `preview_action` `preview/mod.rs:342`; unit test `combat/tests.rs:398`.

### `view_modifiers` — `crates/crpg-sim/src/combat/view.rs:88-122` **[plan]**

```rust
pub(super) fn view_modifiers(
    definition: &CombatDefinition,
    combatant: &Combatant,
    round: u32,
    tag: RollTag,
    scratch: &mut Interners,
    folds: Folds,
) -> Vec<Modifier>
```

- Inputs: `combatant.attached` (`view.rs:97`; `mod.rs:94-95`), each `EffectDefinition`
  from `definition.effects` via `effect_entry` (`view.rs:101-103`), its
  `modifiers` (`view.rs:104`), `combatant.attached[].expires_round` vs `round`
  (`view.rs:98`). `Folds` is `mod.rs:188-191`.
- Output: `Vec<Modifier>`, in attachment order then authored modifier order
  (`view.rs:85-87`); `Stat` targets always included, `Roll`/`Dc` filtered by
  `folds` (`view.rs:105-109`).
- Callers: `plan.rs:97` (actor), `plan.rs:108` (target, non-self).

### `rebuild_modifier` — `crates/crpg-sim/src/combat/view.rs:55-84` **[plan]**

```rust
fn rebuild_modifier(
    effect: Ulid,
    mod_type: &str,
    entry: &EffectModifier,
    tag: RollTag,
    scratch: &mut Interners,
) -> Modifier
```

- Inputs: `EffectModifier { id, target, op, value, priority, name }`
  (`definition.rs:268-282`), `tag` (`RollTag`), `effect` id, `mod_type`.
- Output: `Modifier`; `source.kind = "effect"` (`definition.rs:16`, `view.rs:73-76`),
  `condition: None` (`view.rs:81`), `Stat` target interned into `scratch`
  (`view.rs:65`).
- Caller: `view.rs:111` inside `view_modifiers`.

### `combatant_tags` — `crates/crpg-sim/src/combat/view.rs:126-148` **[plan]**

```rust
pub(super) fn combatant_tags(
    definition: &CombatDefinition,
    combatant: &Combatant,
    round: u32,
    scratch: &mut Interners,
) -> TagSet
```

- Inputs: `combatant.tags` (`view.rs:133`; `mod.rs:99-102`), `combatant.attached`
  (`view.rs:136`), `EffectDefinition.grants` via `effect_entry` (`view.rs:140-145`),
  expiry vs `round` (`view.rs:137`).
- Output: `TagSet` of handles from `scratch` (`view.rs:124-125`).
- Callers: `plan.rs:87` (actor), `plan.rs:91` (target, non-self); unit test
  `tests.rs:475`.

### `bonus_modifiers` — `crates/crpg-sim/src/combat/view.rs:153-182` **[plan]**

```rust
pub(super) fn bonus_modifiers(
    ability: Ulid,
    values: &[i32],
    tag: RollTag,
    view: &[Modifier],
) -> Vec<Modifier>
```

- Inputs: ability id, computed bonus values, roll tag, the current `view` slice
  (used ids `BTreeSet<Ulid>`, `view.rs:159`).
- Output: one synthetic `Roll` `Add` modifier per value, `mod_type`
  `COMBAT_BONUS_MOD_TYPE` = `"combat.bonus_stat"` (`definition.rs:19`, `view.rs:174`),
  `source.kind = "bonus_stat"` (`definition.rs:21`, `view.rs:168-171`), ids the
  k-th smallest `Ulid` from 1 not already in `view` (`view.rs:160-180`),
  `condition: None`, `priority: 0` (`view.rs:175-177`).
- Callers: `plan.rs:202` (actor), `plan.rs:206` (self-target opposing),
  `plan.rs:209` (target opposing); unit tests `tests.rs:350,363`.

### `int_definitions` — `crates/crpg-sim/src/combat/convert.rs:217-250` **[plan]**

```rust
pub(crate) fn int_definitions(
    health_stat: &str,
    attribute_names: &[String],
    derived: &[DerivedStat],
    scratch: &mut Interners,
) -> Vec<StatDefinition>
```

- Inputs: `definition.health_stat`, `definition.attribute_names`,
  `definition.derived` (`definition.rs:371+`; fields `health_stat` 383,
  `attribute_names` 385, `derived` 409); `IntFormula`/`DerivedStat` symbolic
  (`definition.rs:70-134`).
- Output: `Vec<StatDefinition>`: health, each attribute, then each derived with
  `Some(formula_expr(..))` (`convert.rs:223-249`); handles interned in exactly that
  order (`convert.rs:214-216`).
- Inputs detail: `definition.health_stat`, `definition.attribute_names`,
  `definition.derived` (`definition.rs:383,385,409`).
- Callers: `plan.rs:52`; `start.rs:276` (start derived preflight), `start.rs:863`
  (start initiative), `start.rs:1078` (`derived_failure`), `world.rs:364` (load L2),
  `entry.rs:181` (join initiative).

### `formula_expr` — `crates/crpg-sim/src/combat/convert.rs:174-212` **[plan]**

```rust
fn formula_expr(formula: &IntFormula, scratch: &mut Interners) -> Expr
```

- Inputs: `IntFormula` nodes (`definition.rs:77-124`); interns names into `scratch`
  (`convert.rs:186`). Output: kernel `Expr` (`stats.rs:96-115`). Caller:
  `int_definitions` at `convert.rs:246`.

### `convert_formula` — `crates/crpg-sim/src/combat/convert.rs:129-170`

```rust
pub(super) fn convert_formula(expr: &ExprWire, int_names: &BTreeSet<&str>) -> IntFormula
```

- Inputs: authored `ExprWire` and declared `Int` names; panics
  `DERIVED_PRECONDITION` on non-`Int` literal or undeclared name (`convert.rs:126-143`,
  `definition.rs:22-24`). Caller: `start.rs:169`.

### `base_block` — `crates/crpg-sim/src/combat/convert.rs:254-275` **[plan]**

```rust
pub(super) fn base_block(
    health_stat: &str,
    health: u32,
    attributes: &[(String, i32)],
    scratch: &mut Interners,
) -> StatBlock
```

- Inputs: `Combatant.health`/`.attributes` (from `plan.rs:74-85`), or record values
  (`start.rs:288`, `start.rs:878`, `start.rs:908`, `start.rs:1089`, `entry.rs:192`),
  or prefab values (`start.rs:245` -> `Pending` -> `start.rs:288`). Output:
  `StatBlock` with health clamped `i32::try_from(health).unwrap_or(i32::MAX)` and
  each attribute `StatValue::Int` (`convert.rs:260-274`).
- Callers listed at `plan.rs:74`, `plan.rs:80`, `start.rs:288`, `start.rs:878`,
  `start.rs:908`, `start.rs:1089`, `entry.rs:192`.

### `query_int` — `crates/crpg-sim/src/combat/convert.rs:279-291` **[plan]**

```rust
pub(super) fn query_int(
    pipeline: &ModifierPipeline,
    entity: EntityId,
    name: &str,
    scratch: &Interners,
    context: &QueryContext<'_>,
) -> Option<i32>
```

- Inputs: pipeline, entity, stat name resolved in `scratch`, `QueryContext` (stats,
  tags, modifiers); calls `ModifierPipeline::query` (`convert.rs:287`) and returns
  `Some` only for `StatValue::Int` (`convert.rs:288`).
- Callers: `plan.rs:146,155,171,192,198`; `start.rs:301,892,922,1099`;
  `entry.rs:201`.

### Start-side stat assembly

- Start conversion of stat declarations and attributes: `start.rs:157-199`
  (`int_names` 158-163, `derived` 164-172, `attribute_names` 173-182, `usable`
  183-186).
- Per-participant prefab read: `start.rs:240-258` calls `read_creature_stats`
  (`start.rs:245`); output `Pending { attributes, health, tags, fixed, faction }`
  (`start.rs:222-230`).
- Derived preflight over authored participants: `start.rs:273-309` builds
  `int_definitions` (276), `ModifierPipeline::new` (281), fresh probe entity (283-285),
  empty tags (286), `base_block` (288), queries every derived name (299-305), returns
  `InvalidStatValue { stat }` (302).
- Initiative bonus query: `start.rs:861-934` builds a scratch pipeline
  (`863-870`), probe entity (871-872), `base_block` + `query_int` for participants
  (`878-895`) and members (`908-925`), one `combat.roll` draw per member
  (`897-899`, `927-929`).
- Join entry key: `entry.rs:179-209` builds scratch pipeline (`180-188`), probe
  (`189-190`), `base_block` (`192`), `query_int` for `rule.bonus_stats` (`200-204`),
  one `combat.roll` draw (`205-208`).
- `derived_failure` — `start.rs:1068-1104`:

```rust
fn derived_failure(
    world: &World,
    definition: &CombatDefinition,
    health: u32,
    attributes: &[(String, i32)],
) -> Option<String>
```

  Inputs `world.interners()` (`1077`), `definition.*` (`1079-1082`),
  health/attributes (record values at `1168`); returns first failing derived stat
  name (`1096-1103`). Caller: `check_stats_and_tags` at `start.rs:1168`.
- `check_stats_and_tags` — `start.rs:1162-1177`:

```rust
pub(super) fn check_stats_and_tags(
    world: &World,
    definition: &CombatDefinition,
    granted: &BTreeSet<&str>,
    record: &CreatureState,
) -> Result<(), CombatError>
```

  Runs `derived_failure` (`1168-1170`) then bounds `granted ∪ record.tags`
  (`1171-1175`). Callers: `check_entry` (`start.rs:1128`), `start.rs:841`
  (member M7-M8), `entry.rs:172` (join J10-J11).
- `check_entry` — `start.rs:1120-1127`; caller `start.rs:830`.
- `check_ruleset` — `start.rs:1133-1157`; compares `record.ruleset`,
  `record.attributes`, `record.pools` (`1138-1154`); callers `start.rs:1127`,
  `entry.rs:156`, `start.rs:834`.
- Start tag-union bound for grants + member tags: `start.rs:570-583`; member tags
  copied into `Combatant.tags` at `start.rs:987`.
- Load coherence L1/L2: `world.rs:348-378` checks derived names and validates
  `int_definitions` through a fresh `Interners` (`361-377`).

### `read_creature_stats` — `crates/crpg-sim/src/combat/convert.rs:52-114`

```rust
pub(crate) fn read_creature_stats(
    ruleset: &AuthoredRuleset,
    creature: &AuthoredCreature,
) -> Result<CreatureStats, CombatError>
```

- Shared by start and `register_creature`; inputs `ruleset.stats` and
  `creature.stats`/`creature.tags` (`convert.rs:61-79`, `99-101`); output
  `CreatureStats { attributes, health, fixed, tags }` (`convert.rs:37-46`).
  Reads every non-derived `Int` stat, requires `Fixed` presence, ignores other
  kinds (`convert.rs:61-75`), sorts/dedups tags (`convert.rs:99-101`), builds
  attributes excluding health (`convert.rs:102-107`).
- Callers: `start.rs:245`, `creature.rs:185`.

### Other combat callers that consume the plan

- `resolve_use` — `resolve.rs:143-272` (`pub(crate)`), destructures `ActionPlan`
  (`resolve.rs:161-171`), forwards `COMBAT_ROLL_STREAM` into `RollRequest`
  (`resolve.rs:172-180`), builds `QueryContext`s and `ResolutionContext`
  (`resolve.rs:186-224`), calls `resolve` (`resolve.rs:199,222`). Callers:
  `resolve.rs:88`, `rounds.rs:498`.
- `ActionPlan` is also read by `preview_action` — `preview/mod.rs:305-312`
  signature:

```rust
pub fn preview_action(
    world: &World,
    actor: EntityId,
    ability: Ulid,
    target: EntityId,
    rules: &PreviewRules,
) -> Result<ActionPreview, PreviewError>
```

  It destructures the plan at `preview/mod.rs:343-355` and calls `resolve` with a
  local seed-0 RNG (`preview/mod.rs:413`).

## 3. The record side

### Storage

- Record type: `CreatureState`, `crates/crpg-sim/src/creature.rs:49-66`. Fields:
  `placement: Ulid` (50), `ruleset: Ulid` (51), `attributes: Vec<(String, i32)>` (52),
  `fixed: Vec<(String, Fx16_16)>` (53-54), `health: u32` (55),
  `max_health: u32` (56), `pools: Vec<ResourcePool>` (57),
  `suspended: Vec<SuspendedEffect>` (58-59), `tags: Vec<String>` (60-61),
  `faction: Option<Ulid>` (64-65). `SuspendedEffect { effect, remaining_rounds }`
  at `creature.rs:26-33`. Fields are `pub(crate)` (`creature.rs:50-65`) with
  public accessors (`creature.rs:68-123`; `dead()` is `health == 0` at `99-102`).
- Storage: `World.creatures: ComponentStore<CreatureState>` (`world.rs:102-106`),
  skipped when empty; accessor `world.rs:1247-1249`, crate-private mutator
  `world.rs:1252-1254`. Deserialization coherence is in `world.rs:167+` (K1-K12
  named in `crates/crpg-sim/AGENTS.md`).
- Creation: `register_creature` `creature.rs:156-243`; uses
  `read_creature_stats` (`creature.rs:180-185`), builds pools at max
  (`creature.rs:204-221`), inserts `CreatureState` (`creature.rs:222-237`), draws
  no RNG, interns nothing, adds no timeline entry (`creature.rs:5-8`,
  `creature.rs:145-150`).
- Enter/exit conversion: `enter_combatant` `entry.rs:8-52` (record -> combatant,
  `entered: true` at `entry.rs:49`, suspended -> attached only for known effects
  at `entry.rs:28-35`); `exit_record` `entry.rs:57-103` (combatant -> record,
  writes `ruleset` from the encounter at `entry.rs:93`, sorts/dedups tags
  `entry.rs:85-87`, keeps `suspended` according to `EffectsOnExit`
  `entry.rs:67-84`).

### What reads a record outside combat today

- `crpg-server/src/host/records.rs` does **not** read `CreatureState`: it builds
  `HostRecord` (`records.rs:31-56`) and `CapturedOutcome` from journal envelopes
  (`records.rs:58-92`).
- `crpg-server/src/host_v3.rs:383` `read_world` builds stat/tag fact rows from
  `world.combatants()` (`host_v3.rs:441-443`) and else `world.creatures()`
  (`host_v3.rs:445-463`): raw `creature.attributes()`, `creature.fixed()`,
  `creature.tags()`, `creature.pools()`; no derived-stat evaluation and no RNG.
- `crpg-script/src/interpreter.rs:193-204`: `ScriptEvent::from_sim` reads only a
  record's `placement()` (combatant first, then record).
- `crpg-sim/src/area.rs:139-145,186,230`: transfers copy `CreatureState`.
- `crpg-sim/src/movement.rs:701`: dead check consults a record (`dead()`).
- `crpg-sim/src/combat/start.rs:776-807` (Enter/Skip resolution, check at `793`),
  `start.rs:820-849` (member seats, checks at `832,841`), `entry.rs:122-249` (join)
  read records during
  combat operations; `combat/entry.rs:57-103` writes them back.

### Combatant vs record

- `Combatant` (`mod.rs:82-115`) has `placement`, `initiative` (84), `attributes`
  (85), `health`, `max_health`, `dead: bool` (88), `action_pool` (89),
  `extra_pools` (90-92), `attached: Vec<AttachedEffect>` (93-95),
  `order: Option<StandingOrder>` (96-98), `tags` (99-102), `fixed` (103-106),
  `entered: bool` (107-110), `faction` (111-114).
- Combatant-only: `initiative`, `dead` flag, `order` (RT standing order),
  `entered`, live `attached` effects (`AttachedEffect { effect, expires_round }`
  `definition.rs:146-153`), split `action_pool` + `extra_pools`, and a
  `CombatDefinition` reachable through `world.combat()` (`world.rs:1416`,
  `definition.rs:816-823`).
- Record-only: `ruleset: Ulid`, `suspended` effects with `remaining_rounds`,
  flat `pools` vector. Both carry `placement`, `attributes`, `fixed`, `health`,
  `max_health`, `tags`, `faction`.
- Temporary modifiers: combatants rebuild `Modifier`s from live `attached` effects
  (`view.rs:88-122`) plus per-action synthetic bonus modifiers (`view.rs:153-182`);
  records have only `suspended` (`creature.rs:59`, `entry.rs:72-84`) and no
  modifiers are synthesized outside combat.
- Conditions: `Modifier.condition: Option<ConditionExpr>` exists in the kernel
  (`modifier.rs:97-102,110-128`), but combat sets `condition: None` on both effect
  and bonus modifiers (`view.rs:81`, `view.rs:176`), and `EffectModifier`
  (`definition.rs:268-282`) has no condition field.
- Equipment: no field or reference named equipment exists in `crates/crpg-sim/src`
  or `crates/crpg-data/src` (grep for `equipment`/`Equipment` returns no matches).
- Tags: both store `tags: Vec<String>` ascending/distinct (`mod.rs:99-102`,
  `creature.rs:114-117`); grants live only in `EffectDefinition.grants`
  (`definition.rs:300`) and are projected only by `combatant_tags`
  (`view.rs:143-145`).

## 4. `crpg-rules` surface

All exported at the crate root (`crates/crpg-rules/AGENTS.md` "Public surface";
re-exported from modules `stats`, `modifier`, `derived`, `dice`, `resolution`,
`resource`).

### Stat evaluation and derived stats

- `StatDefinition` `crates/crpg-rules/src/stats.rs:117-124`:
  `{ id: StatId, kind: StatKind, derived: Option<Expr> }`.
- `StatKind` `stats.rs:69-93` (`Int`, `Fixed`, `Bool`, `Tags`, `Dice`, `Enum`);
  `StatValue` `stats.rs:51-67`; `Expr` `stats.rs:96-115` (`Literal`, `Stat`,
  `Add`, `Subtract`, `Multiply`, `Divide`, `Min`, `Max`); `TagSet = BTreeSet<TagId>`
  `stats.rs:23`.
- `StatBlock` `stats.rs:202-204` (`entries: IndexMap<StatId, StatValue>`);
  `new` `stats.rs:221`, `insert` `stats.rs:232`, `get` `stats.rs:251`,
  `remove` `stats.rs:256`, `iter` `stats.rs:261`, `len` `stats.rs:267`.
  Persistence via `to_serializable`/`from_serializable`
  `stats.rs:288,348` using `SerializableStatBlock` `stats.rs:469`.
- `QueryContext<'a>` `modifier.rs:147-156`:
  `{ entity: EntityId, stats: &StatBlock, tags: &TagSet, modifiers: &[Modifier] }`.
- `Modifier` `modifier.rs:110-128`:
  `{ id: Ulid, source: SourceRef, target: ModifierTarget, op: ModOp, mod_type: ModTypeId,
  name: Option<String>, condition: Option<ConditionExpr>, priority: i16 }`;
  `SourceRef` `modifier.rs:41-46`; `ModifierTarget` `modifier.rs:55-66`
  (`Stat(StatId)`, `Roll(RollTag)`, `Dc(RollTag)`); `RollTag(pub TagId)`
  `modifier.rs:69`; `ModOp` `modifier.rs:73-...`; `StackingPolicy` `modifier.rs:131-144`.
- `ModifierPipeline` `modifier.rs:235-238`;
  `new` `modifier.rs:336-339`:

```rust
pub fn new(
    definitions: Vec<StatDefinition>,
    policies: BTreeMap<ModTypeId, StackingPolicy>,
) -> Result<Self, RulesError>
```

  `query` `modifier.rs:543-548`:

```rust
pub fn query(
    &self,
    entity: EntityId,
    stat: StatId,
    context: &QueryContext<'_>,
) -> Result<(StatValue, ModifierBreakdown), RulesError>
```

  `query_numeric` `modifier.rs:590-596`:

```rust
pub fn query_numeric(
    &self,
    entity: EntityId,
    target: ModifierTarget,
    base: i32,
    context: &QueryContext<'_>,
) -> Result<(i32, NumericModifierBreakdown), RulesError>
```

  Ordering: targeting sorted by `(phase_of(op), priority, id)`
  `modifier.rs:615,1021,1065,1287`; phases `Set -> Add -> Multiply -> Clamp`
  (`modifier.rs:240-250`). Derived graph validation is in `ModifierPipeline::new`
  (`derived.rs:1-8`); evaluation memoizes per query (`derived.rs:1-6`).

### Dice and resolution

- `DiceExpr` `dice.rs:52`; `evaluate` `dice.rs:142-147`:

```rust
pub fn evaluate(
    &self,
    rng: &mut DeterministicRng,
    stream: &str,
) -> Result<DiceRoll, RulesError>
```

  validates the stream name via `check_stream` (`dice.rs:180`) then takes
  `rng.stream(stream)` (`dice.rs:153`) and draws each die with
  `gen_range_u32(bound) + 1` (`dice.rs:155-161`).
- `OutcomeTable::new` `resolution.rs:115`, `OutcomeTable::evaluate(margin: i64,
  natural: Option<u32>) -> OutcomeDecision` `resolution.rs:197`.
- `RollSpec` `resolution.rs:272-277`; `RollRequest` `resolution.rs:281-299`
  (`stream: String` at `293-295`); `Against` `resolution.rs:303-324`;
  `ResolutionRequest` `resolution.rs:328-338`; `ResolutionContext<'a>`
  `resolution.rs:342-350`; `ResolutionResult` `resolution.rs:384-395`;
  `OutcomeDecision` `resolution.rs:261-268`.
- `resolve` `resolution.rs:480-484`:

```rust
pub fn resolve(
    request: &ResolutionRequest,
    context: &ResolutionContext<'_>,
    rng: &mut DeterministicRng,
) -> Result<ResolutionResult, RulesError>
```

  Shape/validation order at `resolution.rs:485-611`; actor draws then opposing
  draws on a staged clone (`resolution.rs:612-665`); commits the staged RNG only
  when `rolled` (`resolution.rs:705-707`); `RollSpec::None` requires an empty
  stream and draws nothing (`resolution.rs:410-425`).
- `ResourcePool` `resource.rs:80`; `new` `resource.rs:96`; `spend`
  `resource.rs:184`; `refresh` `resource.rs:206`.

### How derived stats are declared in `rulesets/`

- `rulesets/srd-lite/ruleset.json:33-54` declares five base `int` stats
  (`might`, `guile`, `resolve`, `ward`, `health`), none derived;
  `rulesets/minimal-d6/ruleset.json:23-40` declares four base `int` stats, none
  derived. `grep -n derived rulesets/` finds no match in any checked-in ruleset.
- Authored shape: `StatDecl { name: String, kind: StatKindWire,
  derived: Option<ExprWire> }` `crates/crpg-data/src/combat.rs:82-90`;
  `ExprWire` nodes `crates/crpg-data/src/combat.rs:41+`, `120+`; read-time
  validation of derived expressions and graph at
  `crates/crpg-data/src/combat.rs:1488-1530`, `1555-1603`.
- Test fixtures declare a derived `Int` stat through
  `Fixture::add_derived` (`crates/crpg-sim/tests/support/mod.rs:652-656`, shape
  `{"name", "kind": "int", "derived": formula}`) and
  `tests/support/surface_schedule.rs:91` (`"guard"`).

### How combat evaluates them today

- At start: converted from `ruleset.stats` into `CombatDefinition.derived`
  (`start.rs:157-172`), preflighted on every participant with a probe entity and
  empty tags/modifiers (`start.rs:273-309`), and preflighted on each entering
  record by `derived_failure` (`start.rs:1068-1104`, called at `start.rs:1168`).
- During an action: `action_plan` builds `int_definitions` from
  `definition.derived` (`plan.rs:52-57`), creates `ModifierPipeline`
  (`plan.rs:72-73`), and reads any stat (base or derived) through
  `pipeline.query` inside `query_int` (`convert.rs:279-291`), for the defence stat,
  ability bonus stats, and opposing bonus stats (`plan.rs:144-201`).
  `ModifierPipeline::query` evaluates derived formulas before applying that stat's
  modifiers (`stats.rs:122-123`, `modifier.rs:543-566`).
- On load: `world.rs:348-378` validates derived names and kernel pipeline
  construction.
- On join/member initiative bonus: `entry.rs:179-209`, `start.rs:861-934`.

## 5. RNG streams

### Naming, creation, storage, advancement

- Constant name: `COMBAT_ROLL_STREAM: &str = "combat.roll"`
  `crates/crpg-sim/src/combat/definition.rs:11-12`; roll tag name
  `COMBAT_ROLL_TAG: &str = "roll"` `definition.rs:14`.
- General mechanism: named streams exist as a `BTreeMap<String, Pcg32>` on the
  single `DeterministicRng` (`crates/crpg-core/src/rng.rs:112-120`); no
  `StreamId` type exists; the name type is `String`/`&str`. Key public items
  (`rng.rs:117-183`):

```rust
pub struct DeterministicRng {
    seed: u64,
    streams: BTreeMap<String, Pcg32>,
}
```

  `from_seed(seed: u64) -> Self` `rng.rs:151`;
  `stream(&mut self, name: &str) -> &mut Pcg32` `rng.rs:167-172` (lazy
  `entry(name).or_insert_with(|| derive_stream(seed, name))`);
  `has_stream(&self, name: &str) -> bool` `rng.rs:175`;
  `stream_names(&self) -> impl Iterator<Item = &str>` `rng.rs:180`.
  Streams derive only from `(seed, name)` (`rng.rs:185-193`, doc `163-166`);
  `Pcg32 { state: u64, inc: u64 }` `rng.rs:16-20`; `next_u32`
  `rng.rs:54-63`; deserialization checks `inc` against seed+name
  `rng.rs:129-147`.
- World storage: `World.rng: DeterministicRng` `crates/crpg-sim/src/world.rs:76`;
  serde repr field `rng` `world.rs:143`; constructed from seed at `world.rs:990`;
  deserialized at `world.rs:963`; only public mutator `rng_mut` `world.rs:1227-1229`
  (doc: "Callers name their stream explicitly; streams they do not name they do not
  disturb").
- Where `combat.roll` is used in combat:
  - start initiative participants `start.rs:897-899`;
  - start initiative members `start.rs:927-929`;
  - join entry key `entry.rs:205-208` (doc "one `combat.roll` draw" at
    `entry.rs:115`);
  - main attack `RollRequest.stream` `resolve.rs:172-180` / `plan.rs:181-188`
    (opposed request) -> `resolve` draws `resolution.rs:618-621`, `654-657`;
  - damage dice `damage_for` `resolve.rs:288-290`.
- Roll tag handle: interned into world `interners` at start `start.rs:1019`;
  read for the plan `plan.rs:46-51`; deserialization requires it in an encounter
  save `world.rs:306-310`. `resolve_use` also interns a `TargetStat` defence name
  into `world.interners_mut()` (`resolve.rs:155-157`), the sole world-interner
  write there.
- Saving and hashing:
  - `World` derives `Serialize` (`world.rs:70-71`) and serializes `rng` as its
    seed + ordered `streams` map (`rng.rs:114-127`, `world.rs:138-160`);
  - `state_hash(world) -> [u8; 32]` hashes canonical JSON of the whole `World`
    (`crates/crpg-sim/src/hash.rs:37-47`), so every touched stream is hashed;
  - `HistoryWorld` privately owns `world: World` (`crates/crpg-sim/src/history.rs:458-463`);
    `history_hash(world) -> [u8; 32]` hashes the whole wrapper JSON
    (`history.rs:1297-1308`); `HistoryWorld::world()` returns `&World` only
    (`history.rs:628-630`);
  - `HistoryEvent` carries no rolls/margins ("never rolls, margins, DCs, or interned
    handles", `history.rs:80-84`; `ActionResolved` fields `history.rs:100-115`);
  - `World::script_only_change` compares `rng` exactly (`world.rs:1445-1455`).

### Named-stream state and non-interference facts

- `RollRequest.stream` is a per-request `String` (`resolution.rs:293-295`), so any
  caller names its stream; `resolve` validates a nonempty stream of at most
  `MAX_RNG_STREAM_BYTES` for `Dice` (`resolution.rs:410-433`, `dice.rs:180-188`,
  `crpg-rules/src/lib.rs:74`).
- `resolve` clones the whole `DeterministicRng` and assigns it back only when
  `rolled` is true (`resolution.rs:614`, `705-707`). Because a stream is created
  lazily by `rng.stream(name)` (`rng.rs:167-172`), a draw on `check.roll` creates
  and advances only the `"check.roll"` entry of the map; the `"combat.roll"` entry
  is untouched. A draw-free `resolve` (`RollSpec::None`, empty stream) creates no
  stream and mutates nothing (`resolution.rs:419-424`, `410-416`, `612-707`).
- Existing non-combat RNG uses: `crpg-cli/src/apply.rs:66-74` (`"draw"` test intent
  draws one `next_u32` from a caller-named stream on `world.rng_mut()`);
  `crpg-net/src/sim.rs:405,421,574-580` uses a separate `fault_rng` with stream
  `"net-fault"` (transport simulation, not `World`).

## 6. Goldens and tests that pin this behaviour

### Golden files

- `crates/crpg-sim/tests/goldens/`:
  `history_v1.x86_64-pc-windows-msvc.txt`, `history_v1.x86_64-unknown-linux-gnu.txt`,
  `history_v2.x86_64-pc-windows-msvc.txt`, `history_v2.x86_64-unknown-linux-gnu.txt`,
  `history_v3.x86_64-pc-windows-msvc.txt`, `history_v3.x86_64-unknown-linux-gnu.txt`,
  `movement_v1.x86_64-pc-windows-msvc.txt`, `movement_v1.x86_64-unknown-linux-gnu.txt`,
  `surface_v1.x86_64-pc-windows-msvc.txt`, `surface_v1.x86_64-unknown-linux-gnu.txt`.
- `crates/crpg-testkit/goldens/`:
  `combat_basic_rust-1.98.0_x86_64-pc-windows-msvc_test-default.golden`,
  `combat_basic_rust-1.98.0_x86_64-unknown-linux-gnu_test-default.golden`,
  `replay_basic_rust-1.98.0_x86_64-pc-windows-msvc_test-default.golden`,
  `replay_basic_rust-1.98.0_x86_64-unknown-linux-gnu_test-default.golden`,
  `srd_lite_rust-1.98.0_x86_64-pc-windows-msvc_test-default.golden`,
  `srd_lite_rust-1.98.0_x86_64-unknown-linux-gnu_test-default.golden`.
- Consumers: `tests/surface_golden.rs:76` (`surface_golden`) and `:126`, path
  `surface_v1.<target>.txt` at `surface_golden.rs:81`; `tests/history_golden.rs:190`;
  `tests/history_v2_golden.rs:186,192,239`; `tests/history_v3_golden.rs:170,176,223`;
  `tests/movement_golden.rs:170`;
  `crates/crpg-testkit/tests/combat_replay.rs:1015-1018` via
  `tests/support/combat.rs:62-79`;
  `crates/crpg-testkit/tests/replay_golden.rs:28-32` via `tests/support/mod.rs:33-50`;
  `crates/crpg-testkit/tests/srd_replay.rs:1123-1126` via `tests/support/srd.rs:65-82`.

### Tests that would detect a change in view assembly

- `crates/crpg-sim/src/combat/tests.rs`:
  `synthetic_bonus_ids_skip_the_ids_a_view_uses` (`:346`),
  `the_bonus_lists_concatenate_in_one_view_when_self_targeted` (`:411`),
  `the_tag_projection_follows_the_attachments` (`:444`),
  `plan_carries_the_tag_projection_for_actor_and_target` (`:497`),
  `opposing_synthetic_bonus_ids_skip_the_target_views_ids` (`:565`).
- `crates/crpg-sim/tests/surface_resolution.rs`: `a_derived_attribute_supplies_the_defence`
  (`:86`), `a_derived_target_stat_supplies_the_defence` (`:109`),
  `a_target_stat_action_interns_only_its_defence_stat` (`:120`),
  `a_stat_add_effect_shifts_the_defence_while_attached` (`:138`),
  `a_stat_set_effect_replaces_the_defence_while_attached` (`:154`),
  `a_stat_effect_on_the_actor_shifts_a_derived_attribute` (`:168`),
  `constant_folds_the_target_dc_effect_only` (`:252`),
  `actor_stat_folds_the_actor_dc_effect_only` (`:262`),
  `actor_stat_on_a_self_target_reads_the_one_view` (`:274`),
  `bonus_stats_shift_the_margin_by_their_sum` (`:329`),
  `a_derived_bonus_stat_is_read_through_the_kernel` (`:345`),
  `a_highest_bonus_policy_effect_does_not_suppress_the_bonus` (`:361`),
  `an_authored_modifier_with_the_first_id_does_not_collide` (`:420`),
  `a_zeroed_divisor_makes_the_action_illegal` (`:494`),
  `the_defense_stat_is_queried_before_the_bonus_stats` (`:533`),
  `a_derived_health_stat_reads_current_health` (`:612`),
  `a_health_driven_divisor_fails_the_stage_after_damage` (`:673`),
  `a_stat_add_effect_shifts_an_actor_stat_defence_while_attached` (`:703`),
  `a_stat_add_effect_shifts_a_bonus_stat_while_attached` (`:754`),
  `a_fight_without_derived_stats_never_reaches_the_stage` (`:781`).
- `crates/crpg-sim/tests/surface_draws.rs`: `opposed_draws_actor_then_target_and_the_margin_is_the_difference`
  (`:37`), `opposed_folds_the_targets_roll_effect_and_bonus_but_not_its_dc_effect`
  (`:65`), `a_self_targeted_opposed_use_concatenates_both_bonus_lists` (`:172`),
  `an_opposed_bonus_stat_that_fails_to_evaluate_is_a_stat_evaluation` (`:201`),
  `opposed_actor_and_opposing_bonuses_land_on_their_own_sides` (`:731`).
- `crates/crpg-sim/tests/surface_tags.rs`: `tags_are_carried_only_with_a_granting_effect`
  (`:48`), `an_unreferenced_granting_effect_carries_nothing` (`:113`),
  `the_tag_union_is_bounded_at_the_kernel_limit` (`:133`),
  `too_many_tags_comes_after_the_effect_checks` (`:184`),
  `the_tag_bound_is_per_participant` (`:216`).
- `crates/crpg-sim/tests/surface_stats.rs`: `base_ints_derived_formula_and_typed_stats_at_start`
  (`:48`), `health_discipline_is_unchanged_and_derived_stats_need_no_value` (`:135`),
  `a_zero_divisor_fails_the_preflight_and_changes_nothing` (`:201`),
  `the_preflight_scans_participants_before_derived_stats` (`:229`).
- `crates/crpg-sim/tests/surface_stats_contract.rs`:
  `b5_zero_divisor_preflight_fails_naming_the_derived_stat` (`:118`),
  `d6_stat_evaluation_never_writes_the_world_interner` (`:192`),
  `b4_derived_int_stats_are_carried_node_for_node` (`:323`),
  `b23_l1_a_misdeclared_derived_name_is_refused` (`:445`).
- `crates/crpg-sim/tests/preview.rs`: `t12_read_only_and_deterministic` (`:1484`,
  asserts preview leaves world hash, interner and state unchanged even after RNG
  movement at `:1484-1539`), G sweep `g1_agrees_standard` (`:1776`),
  `g2_agrees_natural_rules_and_damage_dice` (`:1796`), `g3_agrees_opposed`
  (`:1816`), `g4_agrees_dropped_natural_die` (`:1836`),
  `g5_agrees_effects_and_target_stat` (`:1856`), `g6_agrees_self_target` (`:1899`),
  `g7_agrees_selections_and_tags` (`:1919`), `g8_agrees_self_target_opposed_modifier`
  (`:2036`).

### Tests that would detect a change in stream use

- `combat.rs:40-44` `assert_no_combat_stream` (asserts
  `!world.rng_mut().has_stream(COMBAT_ROLL_STREAM)`) called at
  `combat.rs:113,146,173,205,237,269,295,321,343,369,400,464,492,746,764,780,794`;
  `combat.rs:1249` ("RNG streams, isolated").
- `combat_costs.rs:28`, `combat_multi.rs:322` same helper;
  `legal_actions.rs:304`; `rt_contract.rs:243,781`;
  `surface_draws.rs:554` (`no_initiative_rule_means_no_draw` at `:551`) and
  `surface_draws.rs:587` (`a_rejected_start_with_a_valid_initiative_rule_draws_nothing`);
  `surface_draws_contract.rs:800`.
- `surface_draws.rs:418` `an_outcome_without_dice_leaves_the_rng_untouched`.
- Exact draw-count/state pins: `entry_contract.rs:424,469,1305-1340,1444-1455`;
  `history_join_contract.rs:1055-1057`; `creature_contract.rs:1136-1168`;
  `creature_entry.rs:505-615`; `creature_join.rs:950-1013`;
  `creature_lifecycle.rs:946-953`; `history.rs:420` `capacity_failure_rolls_back_rng`;
  `history_join.rs:981-1010`; `preview.rs:1640-1690` draws on `COMBAT_ROLL_STREAM`.
- Persistence/hash pins: `combat_persistence.rs:29-68` (`state_hash(&live) ==
  state_hash(&loaded)`), `combat_persistence.rs:139` (different interner order),
  `history.rs:754-788` (`history_hash` equality/refresh), `history.rs:420-494`
  (rejection preserves RNG and `history_hash`).
- Contract/writer counterpart suites: `surface_draws_contract.rs`,
  `surface_stats_contract.rs`, `entry_contract.rs`, `creature_contract.rs`,
  `history_join_contract.rs`, `combat_multi.rs`, `combat_costs.rs`,
  `legal_actions.rs`.

## 7. Existing uses outside an encounter

- No production code in `crpg-script`, `crpg-server`, `crpg-ai`, `crpg-net` or
  `crpg-cli` evaluates a `CreatureState` stat through `crpg-rules` or rolls dice
  for a check today.
- `crpg-script` has no `crpg-rules` dependency (`crates/crpg-script/Cargo.toml:8-12`);
  page check handlers receive only `&World`
  (`crates/crpg-script/src/pages.rs:45-60`, `CheckHandler` `:68-70`,
  `CheckBinding` `:90-95`); the only builtin check `quest.is` reads
  `world.quest_state(quest)` (`pages.rs:181-186`, `world.rs:1301`). Page checks
  run inside `Interpreter::advance` on a staged `World` (`interpreter.rs:765+`);
  `crpg-server/src/host/pages.rs:94-115` runs a pass through
  `HistoryWorld::run_script` (no RNG).
- `crpg-script` action dispatch always requires an encounter: it validates
  `CombatAction::EndTurn { actor }` (`bindings.rs:419-420`) and applies proposals
  through `perform_action` on a staged clone (`bindings.rs:444-450`). The
  `InvocationContext` doc example showing `world().rng_mut()` is a `compile_fail`
  doctest (`bindings.rs:100`).
- Dialogue state: `OpenDialogue` is stored per participant
  (`crates/crpg-sim/src/continuation.rs:33-39`); no stat or roll evaluation reads
  it in `crates/crpg-script` (no dice/RNG calls in `crates/crpg-script/src`,
  grep `rng|DiceExpr|evaluate` returns only the compile_fail doc at
  `bindings.rs:100`).
- `crpg-server`: `read_world` copies raw base stats/tags/pools into fact rows for
  combatants and records (`host_v3.rs:383,441-463`); no derived evaluation and no
  RNG. `host/records.rs:31-92` builds capture records only. `host/peer_view.rs:127-137`
  reads combatant health/max_health/dead for capture; no stats.
- `crpg-cli/src/apply.rs:66-74`: a replay intent `"draw"` draws one `u32` on a
  caller-named stream via `world.rng_mut().stream(name).next_u32()` — outside any
  encounter, name chosen by the intent; this is the only production
  out-of-encounter `World` RNG draw found.
- `crpg-net/src/sim.rs:405,421,574-580`: separate `fault_rng` seeded from
  transport fault config, stream `"net-fault"`; not attached to a `World`.
- `crates/crpg-sim/src/preview/mod.rs:413`: a roll-free `resolve` runs on a local
  `DeterministicRng::from_seed(0)`; the world RNG is not touched (test
  `tests/preview.rs:1484-1539`).

## 8. Risks

- A record stores only its ruleset ULID (`creature.rs:51`), and the `World` has no
  ruleset store (`world.rs:71-125`); `CombatDefinition` lives in
  `CombatState.definition` (`definition.rs:816-820`), so a record view needs a
  caller-supplied ruleset/definition; `crpg-sim` has no `crpg-data` lookup at
  view time.
- Integration is not in `CombatState`: outside an encounter there is no `round`,
  so unexpired `attached` effects (`view.rs:98,136`) and `suspended` effects
  (`creature.rs:28-33`, `entry.rs:31-34`) have no common expiry clock.
- `action_plan` depends on `world.combat()` for `definition` and `round`
  (`plan.rs:36-38`) and on the interned `COMBAT_ROLL_TAG` (`plan.rs:46-51`,
  interned at `start.rs:1019`, load-required at `world.rs:306-310`); a record view
  has neither.
- Scratch interner: every stat-view helper interns into a cloned `Interners`
  (`plan.rs:52,74,80,87,97`, `convert.rs:224-248`, `view.rs:65`), and world
  interner writes are hashed; only `TargetStat` defence interning into the world
  is allowed (`resolve.rs:155-157`, pinned by `surface_resolution.rs:120`).
- Visibility: `Combatant` fields are private to `combat/mod.rs` with accessors
  (`mod.rs:82-186`); `CreatureState` fields are `pub(crate)` (`creature.rs:50-65`);
  view helpers are `pub(super)`/private (`view.rs:17,55,88,126,153`;
  `convert.rs:254,279`), `action_plan`/`ActionPlan`/`ability_entry` `pub(crate)`
  (`plan.rs:9,29`, `view.rs:6`), and `Folds` is private (`mod.rs:187-191`).
- `World::creatures()` and `World::combatants()` are read-only accessors
  (`world.rs:1235,1247`); a check that draws needs `&mut World` (`rng_mut`
  `world.rs:1227`), while page handlers and `HistoryWorld::world()` expose only
  `&World` (`pages.rs:46`, `history.rs:628`), and `run_script` rejects any RNG
  change (`world.rs:1445,1455`).
- `resolve` validates each queried entity against the `ResolutionContext` map
  (`resolution.rs:491-515`) and `QueryContext.entity` must equal the queried
  entity (`modifier.rs:547-552`); record lookups need a stable entity id, while
  start/join preflights use a throwaway probe entity from a local arena
  (`start.rs:283-285`, `entry.rs:189-190`).
- Modifier ordering is load-bearing: `view_modifiers` emits attachment order then
  authored modifier order (`view.rs:88-121`); kernel resorts by
  `(phase, priority, id)` (`modifier.rs:615,1021,1065,1287`), with ids unique per
  view (`modifier.rs:684`, combat duplicate check and test
  `surface_resolution.rs:420`).
- Synthetic bonus modifiers reuse the smallest unused `Ulid` from 1 (`view.rs:159-179`);
  any new modifier source added to a view changes the ids/values pinned by
  `combat/tests.rs:346,411,565` and the goldens in section 6.
- Tag projection handles come from `scratch` and include unexpired grants
  (`view.rs:126-148`); records carry only base tags (`creature.rs:60-61`), so a
  record view's tag set differs when effects are suspended vs active.
- `read_creature_stats` sorts and dedups tags (`convert.rs:99-101`) and
  `exit_record` likewise (`entry.rs:85-87`); any view that reuses `combatant.tags`
  directly relies on that sort for deterministic interner order.
- Record stats are base-only; `fixed` is stored but no rules path reads it
  (`creature.rs:54`, `convert.rs:67-73` reads only presence for validation;
  AGENTS notes fixed stats are not read in combat).
- Conditions are inert in combat today (`view.rs:81,176`), so a view shared with
  records would silently keep `condition: None` for authored-suspendable effects
  until a condition source exists (`modifier.rs:100-102`).
- Selecting a different stream name in `resolve` changes only that stream's entry
  in `World.rng.streams` (`rng.rs:119,167-172`), but `state_hash`/`history_hash`
  hash the whole map (`hash.rs:37-47`, `history.rs:1297-1308`), so creating
  `check.roll` moves every hash even though `combat.roll` is unchanged.
- `resolve` clones the entire RNG for transactional draws (`resolution.rs:614`);
  a view check on a hot path pays that clone per roll.
- `World` deserialization rejects an encounter without the interned roll tag
  (`world.rs:306-310`) and validates derived formulas with a fresh `Interners`
  (`world.rs:360-378`); moving derived view construction must preserve both load
  checks and error precedence.
- `action_plan`'s callers rely on its exact B15 query order and
  `CombatError::StatEvaluation` naming (`plan.rs:25-28,120-122`), pinned by
  `surface_resolution.rs:533` and the start/join precedence tests
  (`surface_stats.rs:229,275,302`).
- No float or map-iteration risk in the view path today: no `HashMap`/`HashSet`
  (`combat/mod.rs:27` uses `BTreeMap`/`BTreeSet`), `StatBlock` uses `IndexMap`
  (`stats.rs:202-204`), and only `Fx16_16` appears for non-`Int` stored stats
  (`creature.rs:54`). `preview_action`'s local RNG is seed-0 and never touches
  `World.rng` (`preview/mod.rs:413`), so it does not mask stream changes.

## Agent log

- 2026-12-22 (UTC) · opencode-go/deepseek-v4.1-flash + T181-facts · Recorded the F0a rules-view fact pack at base `92812f1` so the T181 implementer has exact file:line facts for combat view assembly, records, rules surface, streams, goldens, outside-encounter uses and risks.
