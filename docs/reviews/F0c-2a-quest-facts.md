# F0c-2a quest move fact pack (T185-facts)

## 1. Header

- Base commit (`git rev-parse HEAD`): `ae372939be9e45f2b5e857234f4a476eedd2881e`
- Date: 2026-12-25 (UTC)
- Working tree at start: clean (`git status --short` empty).
- `wc -l`:
  - `crates/crpg-sim/src/campaign.rs`: 395
  - `crates/crpg-sim/src/world.rs`: 1629
  - `crates/crpg-sim/src/area.rs`: 259
  - `crates/crpg-script/src/interpreter.rs`: 1311
  - `crates/crpg-script/src/pages.rs`: 265
  - `crates/crpg-sim/src/operation/`: `builtins.rs` 240, `context.rs` 274, `mod.rs` 195, `registry.rs` 296, `tests.rs` 398
  - `crates/crpg-sim/src/history/`: `apply.rs` 205, `de.rs` 1318, `event.rs` 241, `journal.rs` 92, `tests.rs` 1316, `world.rs` 852

## 2. What the ADR asks

ADR-0039 `docs/adr/0039-crpg-range-and-scope.md`, A2.5 (lines 872–915), verbatim:

```
872: A2.5 **Absence-compatible, saved and hashed.**
873: - The save gains a campaign section, absent when campaign state is empty.
874: - `Host::authority_hash` covers the campaign state and every area. When
875:   campaign state is empty and one area is held, it is byte-identical to
876:   today's `history_hash` of that area (`host.rs:1158`).
877: - So no golden, save or hash moves for a campaign that uses no
878:   campaign-scope state.
879: - **The quest move** (F-01). Quest progress moves out of `World.quests` into
880:   campaign scope. It is not a one-crate change. Its readers today:
881:   `crpg-script` (`pages.rs:185`, `interpreter.rs:1143`, `:1171`; the page
882:   slice stages a clone of the area `World`), `crpg-server`
883:   (`Host::quest_state`, `host.rs:1192–1193`; `host/pages.rs`;
884:   `HistoryWorld::run_script`, `history.rs:748–790`; `script_only_change`,
885:   `world.rs:1452–1481`), `crpg-godot` tests (`core/tests/pages.rs:194–197`,
886:   `:257`; `authority/v4/tests/pages.rs:33`), and the sim tests that pin
887:   `World`'s JSON key set including `quests` (`crpg-sim/tests/continuation.rs:123`,
888:   `:132`; `continuation_contract.rs`). The move therefore runs as one task
889:   per crate, in this order, with the workspace building after each:
890:   1. F0c-2a (`crpg-sim`): `Campaign` gains the campaign-level quest API and
891:      one staged-state type (staged area `World` plus staged campaign state)
892:      that a page slice uses. Storage does not move yet: the API reads and
893:      writes the held area's store, so nothing changes in behaviour or bytes.
894:      No `#[deprecated]` attribute is used (it would fail `-D warnings` in
895:      the readers); the old accessors are documented as transitional.
896:   2. F0c-2b (`crpg-script`): the interpreter and `PageContext` read and
897:      stage through the staged-state type.
898:   3. F0f (`crpg-server`): the host holds the `Campaign` and reads quests
899:      through its API.
900:   4. F0c-2c (`crpg-godot`): the tests read through the host's API.
901:   5. F0c-2d (`crpg-sim`): the storage moves into campaign state; the
902:      transitional accessors on `World` go; `WorldRepr` reads a legacy
903:      `quests` key and `Campaign::restore` relocates it into campaign state,
904:      so an old save loads with its quests; the shape pins in
905:      `continuation*.rs` are rewritten to the new key set.
906: - Rewriting those shape pins is a consequence of the move that F0c-2d's
907:   contract names and authorises; it is not weakening a test.
908: - **Goldens.** No stored golden or fixture contains `"quests"` today (the
909:   review's search of `campaigns/` and `crates/*/tests`). F0c-2d's contract
910:   lists every golden and every shape pin that moves; the golden list may be
911:   empty. Any golden that does move is reviewed (H-golden). This is the only
912:   golden move A2 allows.
913:
914: Test (AT10): a campaign with no quest, variable, standing, roster or clock
915: keeps every golden, save and authority hash byte-identical.
```

Note: the line references inside the ADR quote are from the ADR's writing base; at `ae372939` the same readers are at `crates/crpg-script/src/pages.rs:189`, `crates/crpg-script/src/interpreter.rs:1143` and `:1171`, `crates/crpg-server/src/host.rs:1254–1256`, `crates/crpg-sim/src/history/world.rs:308–350`, and `crates/crpg-sim/src/world.rs:1453–1503` (see sections 3–5).

Rows (`docs/adr/0039-crpg-range-and-scope.md`), verbatim:

```
1800: | F0c-2a | **Quest move, step 1** (A2.5): the campaign-level quest API and the staged-state type a page slice uses; storage unchanged, no behaviour or byte change | C | `crpg-sim` | — | F0c-1 |
1805: | F0c-2b | **Quest move, step 2**: the interpreter and `PageContext` read and stage through the staged-state type | C | `crpg-script` | — | F0c-2a |
1806: | F0i | **Page bridge** (A1.7): `PageEffect::Operation`; a page's operations run steps 1–6 on the page's staged state and commit once; the extended page guard; `PAGES_CALL_OPERATIONS` set to `true` (A3.8). AT5b (script half) | C | `crpg-script` | 1.8, 2.2; X3 | F0b, F0c-2b |
1815: | F0f | **Host holds the `Campaign`** (A2.3–A2.5, A1.7): save section, authority-hash composition, quests read through the campaign API (quest move, step 3); the page pass stages campaign state and routes `PageEffect::Operation` through A1.3 with one commit per page. AT5, AT5b (host half), AT9b, AT10 (host) | C, S | `crpg-server` | A.6, A.7 | F0l, F0c-2b, F0i |
1816: | F0c-2c | **Quest move, step 4**: the `crpg-godot` tests read quest state through the host's campaign API | C | `crpg-godot` (tests) | — | F0f |
1817: | F0c-2d | **Quest move, step 5**: storage moves into campaign state; the transitional `World` accessors go; the legacy `quests` key relocated on read by `Campaign::restore`; the `continuation*.rs` shape pins rewritten (authorised, A2.5); the list of moved goldens and pins. AT9a (quest half) | C, S | `crpg-sim` | 10.1 | F0c-2c |
```

Acceptance rows (`docs/adr/0039-crpg-range-and-scope.md`), verbatim:

```
1940: | AT5 | A page `rest.take` and a player `rest.take` from one state give one authority hash | A1.7 | F0f |
1941: | AT5b | A page whose second operation is refused applies neither; a page-called operation outside its declared set is `NotAllowedChange` | A1.7 | F0i (script), F0f (host) |
1945: | AT9a | A campaign variable (and, from F0c-2d, a quest state) set in area A survives travel to B, unload of A, checkpoint and load of the `Campaign`; A's state returns on reload; hash differs from the control and repeats across runs | A2.4 | F0c-1, F0c-2d |
1946: | AT9b | Host save and load with the campaign section, one loaded area, keep the variable and the quest | A2.3, A2.5 | F0f |
1948: | AT10 | A campaign with no campaign-scope state keeps every golden, save and authority hash byte-identical | A2.5 | F0c-1, F0f |
1949: | AT11 | An unclassified `World` or campaign field fails to build | A2.6 | F0c-1 |
```

AT11 is F0c-1's row but A2.6 is the scope mechanism the F0c-2a staged-state type must keep (see section 4 and 7). A2.6 (lines 917–920) verbatim:

```
917: A2.6 **No silent scope.** A new authoritative field cannot compile until it
918: has a scope. Tests destructure `World` and the campaign state with no
919: wildcard in `script_only_change`, in the transfer preflight and in the scope
920: table, so an unclassified field fails the build (R2 F8). Test: AT11.
```

`tasks/T184.md` "Manager edits this contract implies" (lines 1499–1502), verbatim:

```
1499: - F0c-2a's contract: its staged-state type builds on
1500:   `OperationContext::with_campaign`, and its campaign script batch replaces
1501:   the `Campaign::area_mut` script-site destructure with a staged comparison
1502:   that names every campaign field (Reading 18).
```

T184 Reading 18 (lines 242–272) is the AT11 mechanism; Reading 9 (lines 163–167) is preconditions; Reading 19 (lines 273–277) is value bounds (not F0c-2a's). Reading 18's operative sentence is quoted in `tasks/T184.md:242–272`; its summary at `tasks/T184.md:327` reads `| a19 / b7 AT11 mechanism | production destructures; fields stay private; transfer_holds | Reading 18 |`.

## 3. Quest storage today

### Store and state types (verbatim)

`crates/crpg-sim/src/continuation.rs:21–51`:

```rust
/// A running event graph paused in `Wait` (Reading 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScriptContinuation {
    /// Authored `EventGraph.id`.
    pub graph: Ulid,
    /// The authored `Wait` node the graph resumes after.
    pub node: Ulid,
    /// Ticks left; `0` is due.
    pub remaining: u64,
}

/// One participant's open dialogue (Reading 2b).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenDialogue {
    /// Authored `Dialogue.id`.
    pub dialogue: Ulid,
    /// The current `DialogueNode.id`.
    pub node: Ulid,
}

/// One quest's current state (Reading 2c).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestProgress {
    /// Authored `Quest.id`.
    pub quest: Ulid,
    /// The current `QuestState.id`.
    pub state: Ulid,
}
```

`ContinuationError` is `crates/crpg-sim/src/continuation.rs:53–93` (`NotContinuation`, `NotLive`, `DialogueOpen`, `NoDialogue`; `Display` is `<VariantName> at script/state`, lines 80–91). `wait_system` is `continuation.rs:99–103`.

The quest store is a field of `World`, not a separate type: `crates/crpg-sim/src/world.rs:124–126`:

```rust
    /// Quest states, strictly ascending by quest (T052). Skipped when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    quests: Vec<QuestProgress>,
```

`WorldRepr` mirrors it at `world.rs:164–165` (`#[serde(default)] quests: Vec<QuestProgress>,`); `World::new` initialises `quests: Vec::new()` at `world.rs:1002`; deserialization validates ascending order at `world.rs:950–958` (`"quest progress breaks ascending order"`).

### `World` methods that read or write quests

| Signature | Visibility | File:line |
|---|---|---|
| `pub fn quests(&self) -> &[QuestProgress]` | public | `crates/crpg-sim/src/world.rs:1297–1299` |
| `pub fn quest_state(&self, quest: Ulid) -> Option<Ulid>` | public | `crates/crpg-sim/src/world.rs:1302–1307` |
| `pub fn set_quest_state(&mut self, quest: Ulid, state: Ulid) -> Option<Ulid>` | public | `crates/crpg-sim/src/world.rs:1394–1405` |
| `pub fn remove_quest(&mut self, quest: Ulid) -> Option<Ulid>` | public | `crates/crpg-sim/src/world.rs:1408–1414` |
| `pub(crate) fn script_only_change(&self, staged: &World) -> bool` (destructures `quests: _`) | crate | `crates/crpg-sim/src/world.rs:1453–1503` |
| `pub(crate) fn transfer_holds(&self, entity: EntityId) -> TransferHolds<'_>` (destructures `quests: _`) | crate | `crates/crpg-sim/src/world.rs:1520–1559` |
| `pub(crate) fn store_differs(&self, staged: &World, store: Store) -> bool` (`Store::Quests => *quests != staged.quests`) | crate | `crates/crpg-sim/src/world.rs:1566–1604` |
| `pub fn set_quest_state(&mut self, quest: Ulid, state: Ulid) -> Result<Option<Ulid>, HistoryError>` | public (`HistoryWorld`) | `crates/crpg-sim/src/history/world.rs:283–292` |
| `pub fn remove_quest(&mut self, quest: Ulid) -> Result<Option<Ulid>, HistoryError>` | public (`HistoryWorld`) | `crates/crpg-sim/src/history/world.rs:295–300` |

`World::set_quest_state` keeps ascending order with `binary_search_by_key` and inserts on miss (`world.rs:1395–1404`); `remove_quest` removes by binary search (`world.rs:1409–1413`); neither enqueues an event.

### Callers outside its own file, per crate (tests listed apart)

Production source (`src/`):

- `crpg-sim`: `crates/crpg-sim/src/history/world.rs:289` (`world.set_quest_state`), `:297` (`world.remove_quest`). `campaign.rs` has no direct quest-method call; it only names `Store::Quests` at `campaign.rs:91`.
- `crpg-script`: `crates/crpg-script/src/pages.rs:189` (`context.world().quest_state(quest)`); `crates/crpg-script/src/interpreter.rs:1143` (`staged.quest_state(quest)`), `:1171` (`staged.set_quest_state(quest, state)`).
- `crpg-server`: `crates/crpg-server/src/host.rs:1255` (`self.history.world().quest_state(quest)`), `:1261` (`self.history.world().quests().len()`).
- `crpg-godot`: none in `src/` (search `grep -rn "quest_state(\|set_quest_state\|remove_quest\|\.quests()" crates/crpg-godot/src` matched only test files).
- `crpg-game`: none on `World`; its tests call `PageSet::quests()` (`crates/crpg-game/tests/compile.rs:535,548,556`; `compile_contract.rs:605,619,628`), a different type.
- `crpg-ai`, `crpg-net`, `crpg-cli`, `crpg-data`, `crpg-edit`: no `World` quest-method callers (search `grep -rn "quest_state(\|set_quest_state\|remove_quest\|\.quests()" crates/ --include=*.rs`; data/edit hits are their own `Quest`/`QuestState` types).

Tests:

- `crpg-sim`: `crates/crpg-sim/src/world/tests.rs:73`; `tests/campaign_ops.rs:115,166,214,304`; `tests/campaign_ops_contract.rs:132,204,259,298,364`; `tests/continuation.rs` (e.g. `:122,124,130,332–356,370,378,584–585,662,674–675,684,703–704,713,733,801,856–867,919`); `tests/continuation_contract.rs` (e.g. `:114,183,185,446–508,638–639,738–751,768,780,916–919,942`); `tests/operation_apply.rs:115,130,150,198,238,245,255,268,275,330,342,356,371,379,396,405`; `tests/operation_apply_contract.rs` (many, e.g. `:147,157,190,201–234,264,282,417,444,494–696,870,915,954,1124`); `tests/script_batch.rs:97,99,115,117,267`; `tests/script_batch_contract.rs` (e.g. `:111,118,166,172,250,356–377,437–476,546–550`).
- `crpg-script`: `tests/campaign_pages.rs:205,213`; `tests/campaign_pages_contract.rs:261,268,327,338,385,386`; `tests/interpreter.rs` (e.g. `:234,255,261,429,498,525,539,548,562,581,629,666,674,689,704,726,738,775,792,816,833,863,907,934,961,980,1030,1058,1121,1160,1224,1237,1276,1462,1480,1932,1954,1961,2276–2287,2336–2337`); `tests/interpreter_contract.rs` (e.g. `:67,194,207,224,757,827–828,856,937,1039,1097,1123,1156,1172,1192,1237,1344–1345,1550–1551,1568–1569,1611,1689,1778,1813,1842,1899,1932–1933,1953,2000–2001`).
- `crpg-server`: `tests/host_pages.rs:83,427,454,468,493,571,585,633,664,786,839,925,965,982,994–998,1069,1077,1091,1149,1165,1197`; `tests/host_pages_contract.rs:76,267,1466,1479–1488`; `tests/host_script_state.rs:87,179,295,305`; `tests/server_binary.rs:131,616`; `src/host/tests/g04_event_pages.rs:170`.
- `crpg-godot`: `src/core/tests/pages.rs:194–197,257`; `src/core/authority/v4/tests/pages.rs:33`.

## 4. `Campaign` and `CampaignState` today

### Every item in `crates/crpg-sim/src/campaign.rs`

| Item | Visibility | File:line |
|---|---|---|
| `CAMPAIGN_UNKNOWN_AREA: &str = "campaign.unknown_area"` | `pub(crate)` | `campaign.rs:18` |
| `VARIABLE_ORDER: &str` | private | `campaign.rs:21` |
| `pub struct CampaignState { variables: BTreeMap<String, DataValue> }` | public | `campaign.rs:27–37` |
| `pub fn new() -> Self` | public | `campaign.rs:41–43` |
| `pub fn is_empty(&self) -> bool` | public | `campaign.rs:46–49` |
| `pub fn variable(&self, name: &str) -> Option<&DataValue>` | public | `campaign.rs:52–54` |
| `pub fn variables(&self) -> &BTreeMap<String, DataValue>` | public | `campaign.rs:57–59` |
| `pub fn set_variable(&mut self, name: &str, value: DataValue) -> Option<DataValue>` | public | `campaign.rs:62–64` |
| `pub fn remove_variable(&mut self, name: &str) -> Option<DataValue>` | public | `campaign.rs:67–69` |
| `pub(crate) fn store_differs(&self, staged: &CampaignState, store: Store) -> bool` | crate | `campaign.rs:73–93` |
| `fn ascending_variables<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, DataValue>, D::Error>` | private | `campaign.rs:98–127` |
| `pub struct Campaign { state: CampaignState, areas: BTreeMap<Option<Ulid>, HistoryWorld> }` | public | `campaign.rs:132–138` |
| `pub enum CampaignError { NoArea, AreaOrder, DuplicateArea { area: Option<Ulid> } }` | public | `campaign.rs:141–152` |
| `impl fmt::Display for CampaignError` | public trait | `campaign.rs:154–163` |
| `impl std::error::Error for CampaignError` | public trait | `campaign.rs:165` |
| `pub fn new(area: HistoryWorld) -> Self` | public | `campaign.rs:169–176` |
| `pub fn restore(state: CampaignState, areas: Vec<HistoryWorld>) -> Result<Self, CampaignError>` | public | `campaign.rs:180–195` |
| `pub fn insert_area(&mut self, area: HistoryWorld) -> Result<(), CampaignError>` | public | `campaign.rs:198–205` |
| `pub fn state(&self) -> &CampaignState` | public | `campaign.rs:208–210` |
| `pub fn area(&self, area: Option<Ulid>) -> Option<&HistoryWorld>` | public | `campaign.rs:213–215` |
| `pub fn area_mut<R>(&mut self, area: Option<Ulid>, change: impl FnOnce(&mut HistoryWorld) -> R) -> Option<R>` | public | `campaign.rs:221–238` |
| `pub fn areas(&self) -> impl Iterator<Item = &HistoryWorld> + '_` | public | `campaign.rs:241–243` |
| `pub fn apply_operation(&mut self, area: Option<Ulid>, registry: &OperationRegistry, operation: &Operation) -> Result<CampaignApplied, OperationRefusal>` | public | `campaign.rs:252–272` |
| `fn travel(&mut self, area: Option<Ulid>, operation: &Operation, call: String) -> Result<EntityId, OperationRefusal>` | private | `campaign.rs:277–306` |
| `pub enum CampaignApplied { Area(Applied), Travel(EntityId) }` | public | `campaign.rs:310–316` |
| `struct CampaignOut<'a> { state: &'a CampaignState, areas: Vec<&'a HistoryWorld> }` | private | `campaign.rs:319–326` |
| `fn no_state(state: &&CampaignState) -> bool` | private | `campaign.rs:329–331` |
| `struct CampaignIn { state: CampaignState, areas: Vec<HistoryWorld> }` | private | `campaign.rs:334–342` |
| `impl Serialize for Campaign` | public trait | `campaign.rs:344–352` |
| `impl<'de> Deserialize<'de> for Campaign` | public trait | `campaign.rs:354–359` |
| `pub fn campaign_hash(campaign: &Campaign) -> [u8; 32]` | public | `campaign.rs:368–392` |
| `mod tests` | test | `campaign.rs:394–395` |

`CampaignState` derives `Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize` with `#[serde(deny_unknown_fields)]` (`campaign.rs:27–28`); `Campaign` derives `Debug, Clone, PartialEq` (`campaign.rs:132`). `Campaign::area_mut`'s doc comment at `campaign.rs:226–228` says: "A2.6, the script site: a closure here, a script batch through `HistoryWorld::run_script` included, reaches one area's `World` only, so no campaign field is script state. F0c-2a replaces this line."

### Staged-state mechanism (verbatim signatures)

`crates/crpg-sim/src/history/apply.rs:63–69`:

```rust
    pub(crate) fn apply_checked(
        &mut self,
        entry: &Entry,
        call: String,
        operation: &Operation,
        campaign: Option<&mut CampaignState>,
    ) -> Result<Applied, OperationRefusal> {
```

`crates/crpg-sim/src/operation/context.rs:134–141` (`OperationContext` fields) and `:157–166`, `:211–235`:

```rust
pub struct OperationContext<'w> {
    world: &'w mut World,
    campaign: Option<&'w mut CampaignState>,
    actor: EntityId,
    target: Option<EntityId>,
    units_left: u32,
    exhausted: bool,
}
```

```rust
    pub(crate) fn with_campaign(
        world: &'w mut World,
        campaign: Option<&'w mut CampaignState>,
        actor: EntityId,
        target: Option<EntityId>,
    ) -> Self {
        let mut context = Self::new(world, actor, target);
        context.campaign = campaign;
        context
    }
```

```rust
    pub fn read_campaign<R>(
        &mut self,
        read: impl FnOnce(&CampaignState) -> R,
    ) -> Result<R, HandlerRefusal> {
        self.spend()?;
        match self.campaign.as_deref() {
            Some(state) => Ok(read(state)),
            None => Err(HandlerRefusal::Rule(CAMPAIGN_ABSENT)),
        }
    }

    pub fn stage_campaign<R>(
        &mut self,
        change: impl FnOnce(&mut CampaignState) -> R,
    ) -> Result<R, HandlerRefusal> {
        self.spend()?;
        match self.campaign.as_deref_mut() {
            Some(state) => Ok(change(state)),
            None => Err(HandlerRefusal::Rule(CAMPAIGN_ABSENT)),
        }
    }
```

`OperationContext::new` is `pub(crate)` at `context.rs:145–154`; `exhausted` is `pub(crate)` at `context.rs:169–171`; `read`/`stage` are public at `context.rs:193–205`; `CAMPAIGN_ABSENT = "campaign.absent"` is `pub(crate)` at `context.rs:11`. `apply_checked` clones the world and campaign state (`apply.rs:94–95`), builds the context with `with_campaign` (`apply.rs:96–101`), runs the handler (`apply.rs:102`), checks the unit budget (`apply.rs:103–105`), checks undeclared stores in `Store::ALL` order across both `World::store_differs` and `CampaignState::store_differs` (`apply.rs:107–119`), drains events and prepends `HistoryEvent::Operation` (`apply.rs:120–131`), commits (`apply.rs:132–133`), and only then publishes the staged campaign state (`apply.rs:134–136`).

### Where `Campaign::area_mut` destructures `CampaignState` (and where it will)

- `Campaign::area_mut`: `campaign.rs:229` — `let CampaignState { variables: _ } = &self.state;` (with the F0c-2a replacement comment at `campaign.rs:226–228`).
- `Campaign::travel`: `campaign.rs:286` — `let CampaignState { variables: _ } = &self.state;` (the transfer site).
- Other `CampaignState` destructures in `campaign.rs`: `is_empty` at `campaign.rs:47`, `store_differs` at `campaign.rs:74`.
- `tests/scope_guard.rs:113–137` requires exactly four `let CampaignState {` destructures in `campaign.rs`, each naming every field with no `..`, and `:186–193` requires each of `is_empty`, `store_differs`, `area_mut`, `travel` to destructure once.

## 5. A page slice today

### `PageContext` and the page vocabulary (`crates/crpg-script/src/pages.rs`)

- `PAGES_CALL_OPERATIONS: bool = false` at `pages.rs:32`.
- `PageEffect::SetQuestState { quest: Ulid, state: Ulid }` at `pages.rs:36–44` (the only variant today).
- `PageContext<'a> { world: &'a World }` at `pages.rs:49–51`; `pub fn world(&self) -> &'a World` at `pages.rs:55–57`; `pub(crate) fn new(world: &'a World) -> Self` at `pages.rs:62–64`.
- `set_quest` handler (`pages.rs:175–183`) returns `PageEffect::SetQuestState` from the call's `quest`/`state` `ObjectRef`s; it does not read the world.
- `is_quest` handler (`pages.rs:186–190`) reads `context.world().quest_state(quest) == Some(state)` at `pages.rs:189`.
- `PageVocabulary::builtin` installs `QUEST_SET` and `QUEST_IS` (`pages.rs:194–196`, `:221–230`).

### Interpreter staging, step by step (`crates/crpg-script/src/interpreter.rs`)

1. `Interpreter::advance(&self, world: &mut World, events: &[ScriptEvent], limits: Limits) -> AdvanceReport` (`interpreter.rs:765–770`) reads `let due = world.due_continuations();` at `:785` and processes the event FIFO before due resumes (`:788–839`).
2. A fresh slice (`run_fresh_slice`, `:863–891`) clones the live world: `let mut staged = world.clone();` at `:870`, then `self.execute(&mut staged, page, page.start, None, limits)` at `:871–872`. On `Completed` or `Suspended` it assigns `*world = staged;` (`:875`, `:879`); on `Faulted` it drops `staged` (`:887–889`).
3. A resume (`run_resume`, `:894–969`) reads `world.continuations().get(holder)` (`:900`); a stale holder is despawned on the live world (`:901`, `:916`); a `wait` with no `next` edge clones, despawns the holder on the clone and assigns (`:928–930`); otherwise it clones at `:933`, executes at `:934–935`, and on `Completed` despawns the holder on the staged clone then assigns (`:938–939`), on `Suspended` assigns (`:946`), on `Faulted` despawns the holder on the live world (`:959`) and drops the staged clone.
4. `execute` (`:973–1131`) walks nodes on `staged: &mut World`:
   - `NodeBody::Check` builds `PageContext::new(&*staged)` at `:1014` and calls the check handler (`:1015`).
   - `NodeBody::Action` builds `PageContext::new(&*staged)` at `:1040` and calls the effect handler (`:1041`); each effect is applied by `self.apply_effect(staged, effect, node_id)` at `:1077`.
   - `NodeBody::Wait` either `staged.set_continuation(holder, ScriptContinuation { graph, node, remaining })` at `:1100–1109` or `staged.spawn_continuation(ScriptContinuation { graph, node, remaining })` at `:1112–1116`, then returns `ExecutionEnd::Suspended`.
5. `apply_effect` (`:1135–1175`) for `PageEffect::SetQuestState` reads `let from = staged.quest_state(quest);` at `:1143`, refuses unknown quest/state/illegal move as `Fault::QuestMoveRefused` (`:1144–1170`), returns `Ok(None)` when `from == Some(state)` (`:1160–1162`), otherwise calls `staged.set_quest_state(quest, state);` at `:1171` and returns `Ok(Some(ScriptEvent::QuestEntered { quest, state }))` at `:1172`.

The slice therefore uses a **clone of the area `World`** (`interpreter.rs:870`, `:933`), with no campaign state in it; `PageContext` borrows `&World` (`pages.rs:50`).

### Host page pass (`crates/crpg-server/src/host/pages.rs`)

- `run_page_pass` (`host/pages.rs:85–117`) checks `due = !self.history.world().due_continuations().is_empty()` at `:93`, then calls `self.history.run_script(|world| bound.interpreter.advance(world, &events, bound.limits))` at `:98–100`.
- On `Ok(report)` it computes `journaled = self.history.last_sequence() > before` (`:103`) and records a `PageRun` (`:104–112`); on `Err(_)` it returns `Err(HostError::Invariant("page pass refused by the history"))` (`:115`).

### `HistoryWorld::run_script` (verbatim, `crates/crpg-sim/src/history/world.rs:302–350`)

```rust
    /// Runs `script` on a staged clone of the owned world and commits it as
    /// one journaled operation when it changed script state only (T168):
    /// quest progress, continuation records, and the spawn or despawn of
    /// continuation holders, journaling their drained `Spawned`/`Despawned`
    /// in drain order. Anything else is [`HistoryError::NotScriptChange`]
    /// and commits nothing; a commit refusal commits nothing.
    pub fn run_script<R>(
        &mut self,
        script: impl FnOnce(&mut World) -> R,
    ) -> Result<R, HistoryError> {
        let mut staged = self.world.clone();
        let result = script(&mut staged);
        let drained = staged.events_mut().drain();
        let mut spawned: Vec<EntityId> = Vec::new();
        let mut despawned: Vec<EntityId> = Vec::new();
        for envelope in &drained {
            match &envelope.payload {
                SimEvent::Spawned { entity } => spawned.push(*entity),
                SimEvent::Despawned { entity } => despawned.push(*entity),
                _ => return Err(HistoryError::NotScriptChange),
            }
        }
        spawned.sort();
        despawned.sort();
        let mut live_staged_only: Vec<EntityId> = staged
            .ids()
            .filter(|id| !self.world.contains(*id))
            .collect();
        live_staged_only.sort();
        let mut live_owned_only: Vec<EntityId> = self
            .world
            .ids()
            .filter(|id| !staged.contains(*id))
            .collect();
        live_owned_only.sort();
        if spawned != live_staged_only || despawned != live_owned_only {
            return Err(HistoryError::NotScriptChange);
        }
        if !self.world.script_only_change(&staged) {
            return Err(HistoryError::NotScriptChange);
        }
        let tick = staged.tick();
        let events: Vec<HistoryEvent> = drained
            .iter()
            .map(|envelope| translate_legacy(&envelope.payload))
            .collect();
        self.commit(staged, events, tick)?;
        Ok(result)
    }
```

### `World::script_only_change` (verbatim, `crates/crpg-sim/src/world.rs:1442–1503`)

```rust
    /// Whether `staged` differs from `self` in script state only (T168a B-2a):
    /// quest progress, the continuation records of ids live in both, and the
    /// spawn or despawn of continuation holders.
    ///
    /// True iff every compared field — `transforms`, `timeline`, `rng`, `tick`,
    /// `combatants`, `combat`, `interners`, `area`, `creatures`, `movers`,
    /// `nav` and `dialogues` — is equal, and every id live in exactly one of
    /// the two worlds holds a continuation there. `quests`, the continuations
    /// of ids live in both, the arena's free list and generations, and `events`
    /// are deliberately not compared: a script batch may only rewrite script
    /// state and journal the holders it spawns or despawns.
    pub(crate) fn script_only_change(&self, staged: &World) -> bool {
        let World {
            // Compared through the holder loops below.
            entities: _,
            transforms,
            timeline,
            // Drained, never compared.
            events: _,
            rng,
            tick,
            combatants,
            combat,
            interners,
            area,
            creatures,
            movers,
            nav,
            continuations,
            dialogues,
            // Script state: free to change.
            quests: _,
        } = self;
        if *transforms != staged.transforms
            || *timeline != staged.timeline
            || *rng != staged.rng
            || *tick != staged.tick
            || *combatants != staged.combatants
            || *combat != staged.combat
            || *interners != staged.interners
            || *area != staged.area
            || *creatures != staged.creatures
            || *movers != staged.movers
            || *nav != staged.nav
            || *dialogues != staged.dialogues
        {
            return false;
        }
        // Every id live in exactly one world must hold a continuation there:
        // the only entities a script batch may mint or remove are holders.
        for id in self.ids() {
            if !staged.entities.contains(id) && !continuations.contains(id) {
                return false;
            }
        }
        for id in staged.ids() {
            if !self.entities.contains(id) && !staged.continuations.contains(id) {
                return false;
            }
        }
        true
    }
```

### What is journaled for a quest change, and what commits or rolls back on an error

- A quest change through `HistoryWorld::set_quest_state` / `remove_quest` clones the world, mutates it, and calls `commit_script` (`history/world.rs:288–291`, `:296–299`), which calls `commit(world, Vec::new(), tick)` (`history/world.rs:353–356`): **zero events**. `commit` validates strings, sequence, event count and bytes before assigning `self.version`, `self.world`, `self.pending` and `self.next_seq` (`history/world.rs:767–843`); a refusal commits nothing. A quest change never upgrades the wrapper version (`history/world.rs:828–839`; pinned at `crates/crpg-sim/tests/continuation.rs:836,846` and `tests/continuation_contract.rs:869–925`).
- A page pass through `run_script` journals only the drained `Spawned`/`Despawned` holder events (`history/world.rs:314–348`); a quest-only batch commits zero envelopes and keeps version 1 (`crates/crpg-sim/tests/script_batch_contract.rs:158–172`; `tests/continuation_contract.rs:869–925`).
- Rollback: `run_script` returns `HistoryError::NotScriptChange` before `commit` when a drained payload is not `Spawned`/`Despawned` (`history/world.rs:321`), when drained ids do not match the live-id difference (`:337–339`), or when `script_only_change` is false (`:340–342`); the staged clone is dropped. A `commit` refusal returns the error unchanged and commits nothing (`:348`, `commit` at `:767–843`). Inside the interpreter, a faulted fresh slice drops its staged clone (`interpreter.rs:887–889`); a faulted resume despawns its holder on the live world (`:959`) and drops the staged clone; a stale holder is despawned on the live world (`:901`, `:916`). The host maps any `run_script` error to `HostError::Invariant` (`host/pages.rs:115`).

## 6. Hashes, wire forms and goldens

### Where quest state enters `World`'s serde form

- `World` derives `Serialize` (`crates/crpg-sim/src/world.rs:71`); the `quests` field is `#[serde(default, skip_serializing_if = "Vec::is_empty")]` at `world.rs:124–126`, so it is omitted when empty.
- `WorldRepr` decodes `quests` with `#[serde(default)]` at `world.rs:164–165`; `World::deserialize` rejects non-ascending/duplicate quests at `world.rs:950–958`; `World::new` starts empty at `world.rs:1002`.
- `QuestProgress` derives `Serialize, Deserialize` with `#[serde(deny_unknown_fields)]` (`continuation.rs:44–51`).

### `history_hash` and `campaign_hash`

- `history_hash(world: &HistoryWorld) -> [u8; 32]` (`crates/crpg-sim/src/history.rs:127–139`) hashes `serde_json::to_vec(world)` of the whole `HistoryWorld` wrapper (`history.rs:101–115`: `version`, `world`, `acknowledged`, `next_seq`, `pending`), so `World.quests` is inside the hashed bytes when non-empty.
- `campaign_hash(campaign: &Campaign) -> [u8; 32]` (`campaign.rs:368–392`) hashes `{"state":` + state JSON + `}` only when the state is not empty, then each area wrapper's JSON in ascending key order; with empty state and one area it equals `history_hash` of that area (pinned at `crates/crpg-sim/tests/campaign_contract.rs:175–212`; `tests/campaign.rs:160–187`).
- `Host::authority_hash` is `history_hash(&self.history)` at `crates/crpg-server/src/host.rs:1220–1222`.

### Saves and replays

- Host checkpoint encoding serializes `history: host.history()` (`crates/crpg-server/src/checkpoint.rs:131–161`), so the `World` (including `quests`) is in the checkpoint JSON; `load_checkpoint` decodes it through `HistorySeed` (`checkpoint.rs:176–220`, `:589–593`). `save_host_file` calls `host.save_checkpoint()` (`crates/crpg-server/src/save.rs:272–278`).
- Replays: `crates/crpg-testkit/fixtures/combat_basic.replay`, `combat_srd.replay`, `replay_basic.replay`; `crates/crpg-testkit/tests/replay_golden.rs:28–63`.

### Goldens and fixtures with quest state

Search run: `grep -rli "quest" crates/crpg-sim/tests/goldens crates/crpg-testkit/fixtures crates/crpg-testkit/goldens crates/crpg-server/tests/fixtures` — **no matches**. Also `grep -rn "quest" crates/crpg-testkit/fixtures/*.replay` and `grep -rn "quest" crates/crpg-sim/tests/goldens/*` — no matches. `crates/crpg-server/tests/fixtures/three_combatants.json` contains no `quest` (grep count 0). The golden files are hash lists only, e.g. `crates/crpg-sim/tests/goldens/history_v1.x86_64-pc-windows-msvc.txt` (lines `0 <hex>` …) and `crates/crpg-testkit/goldens/replay_basic_rust-1.98.0_x86_64-pc-windows-msvc_test-default.golden` (`# scope: windows/x86_64`, `# generator: crpg-testkit`, then hex lines). Golden test files: `crates/crpg-sim/tests/history_golden.rs`, `history_v2_golden.rs`, `history_v3_golden.rs`, `movement_golden.rs`, `operation_golden.rs`, `surface_golden.rs`; `crates/crpg-testkit/tests/replay_golden.rs`. None of these test files mentions `quest` (grep `quest` in those files: no matches).

## 7. Guards

- `crates/crpg-sim/tests/scope_guard.rs` (T184e, AT11):
  - `at11_every_field_is_named_with_no_wildcard` at `:169–201`.
  - `World` must declare 16 fields, first `entities`, last `quests` (`:175–178`).
  - `CampaignState` fields must equal `["variables"]` (`:180–181`).
  - `world_destructures` requires exactly three `let World {` destructures in `src/world.rs`, no `..`, each naming every field (`:66–91`, `:183`).
  - `campaign_destructures` requires exactly four `let CampaignState {` destructures in `src/campaign.rs`, no `..`, each naming every field (`:113–137`, `:184`).
  - Each of `is_empty`, `store_differs`, `area_mut`, `travel` must destructure `CampaignState` exactly once (`:186–193`).
  - `area::preflight` must call `source.transfer_holds(entity)` exactly once (`:195–200`).
- `crates/crpg-sim/tests/source_walk.rs`:
  - `the_real_tree_keeps_the_guards_honest` (`:120–136`) walks `history`, `combat`, `world`, `event`, `lib`.
  - `combat_production_imports_are_explicit` (`:590–624`) pins the combat production file list and rejects globs.
  - `history_production_imports_are_explicit` (`:626–655`) pins the six history production files (`history.rs`, `history/apply.rs`, `history/de.rs`, `history/event.rs`, `history/journal.rs`, `history/world.rs`) and rejects globs.
- `Store::ALL` and scope pins:
  - `crates/crpg-sim/tests/campaign_state.rs:8–75` (`the_store_list_ends_with_campaign_variables`): `Store::ALL.len() == 16` (`:10`), `Store::ALL[15] == Store::CampaignVariables` (`:11`), the first fifteen listed including `Store::Quests` (`:12–29`), scopes including `(Store::Quests, Scope::Campaign)` (`:47`), bit uniqueness (`:54–63`).
  - `crates/crpg-sim/tests/operation_registry.rs:472–516` (`stores_and_scopes`): exact `Store::ALL` array (`:475–495`), scopes (`:496–503`), `StoreSet` bits (`:504–515`).
  - `crates/crpg-sim/tests/operation_registry_contract.rs:588–648` (`g5_stores_and_scopes`): exact `Store::ALL` (`:607`), scopes including `(Store::Quests, Scope::Campaign)` (`:624`), bits (`:631–647`).
  - `crates/crpg-sim/src/world/tests.rs:73` (`donor()` sets a quest), `:78–130` (`world_stores`, `field_differs`, `graft` match every `Store` including `Store::Quests`), `:132` (`every_store_is_compared`), `:187–193` (`the_world_never_differs_in_a_campaign_store`).
  - `crates/crpg-sim/src/campaign/tests.rs:17–30` (`store_differs_reads_only_campaign_stores`): every `Store` in `Store::ALL` returns `store == Store::CampaignVariables`.
- Built-in registry pins (a new operation id or built-in moves these; F0c-2a adds no operation):
  - `crates/crpg-sim/src/operation/tests.rs:62–79` (`the_table_is_ascending_and_complete`) pins the five built-ins `[AREA_TRAVEL, COMBAT_END_TURN, COMBAT_STOP, COMBAT_USE_ABILITY, REST_TAKE]`.
  - `crates/crpg-sim/tests/operation_combat_contract.rs:471–531` (`c5_game_combat_namespace_and_builtins_order`): `builtins.ids().count() == 5` (`:481`), the five ids (`:494–497`), `builtins.identity().bundle == u(0)` (`:516`), oracle identity equality (`:531`); `:793–804` (`c10_builtins_count_toward_the_signature_limit`) lists the five ids.
  - `crates/crpg-sim/tests/operation_rest_contract.rs:496–499`, `:726–730` (five built-ins).
  - `crates/crpg-sim/tests/campaign_travel.rs:487` (`the_registry_admits_travel`); `campaign_travel_contract.rs:454` (`the_registry_admits_travel_contract`).
- Campaign wire/hash pins:
  - `crates/crpg-sim/tests/campaign.rs:160–187` (`campaign_hash_is_the_stream`), `:217–250` (`wire_shape_round_trips`), `:253–290` (`decode_refuses`), `:293–305` (`campaign_error_display`).
  - `crates/crpg-sim/tests/campaign_contract.rs:175–212` (`at10_one_area_hash_is_history_hash_contract`), `:217–276` (`campaign_hash_is_the_stream_contract`), `:298–334` (`wire_shape_round_trips_contract`), `:336–418` (`decode_refuses_contract`), `:420–438` (`campaign_error_display_contract`).
  - `crates/crpg-sim/tests/campaign_travel.rs:192–244` (`travel_is_transfer_history_entity_plus_its_operation`), `:246–323` (`travel_refusals_keep_every_area_byte_identical`), `:325–357` (`travel_commit_refusals_publish_neither_wrapper`), `:359–396` (`the_bare_wrapper_refuses_travel`), `:438–485` (`at9a_variable_survives_travel_unload_and_reload`).
  - `crates/crpg-sim/tests/campaign_travel_contract.rs:187–240`, `:242–311`, `:336–355`, `:357–383`, `:416–452`, `:454–471`.
- Quest shape pins:
  - `crates/crpg-sim/tests/continuation.rs:107–135` (`absent_state_is_not_serialized`; `with_key("quests")` at `:123`, `["continuations", "dialogues", "quests"]` at `:132`), `:329–364` (`quests_stay_ascending`), `:366–394` (`despawn_strips_script_state`), `:594–647` (`load_rejects_incoherent_state`; `"quests"` edits at `:616–645`), `:650–663` (`older_saves_without_the_keys_load_empty`), `:668–725` (`round_trip_keeps_everything`), `:824–906` (`history_journals_only_spawns`), `:909–925` (`full_journal_blocks_only_the_spawn`).
  - `crates/crpg-sim/tests/continuation_contract.rs:153–187` (`b1_absent_state_is_not_serialized`; `quests` key at `:183–186`), `:444–494` (`b7_quests_stay_ascending`), `:497–525` (`b8_despawn_strips_script_state`), `:633–730` (`b10_load_rejects_incoherent_state`; L3 at `:666–674`, order at `:682–699`), `:744–760` (`b11_round_trip_keeps_everything`), `:869–931` (`b12_history_journals_only_spawns`), `:934–963` (`b12_full_journal_and_zero_event_writes`).
  - `crates/crpg-sim/tests/script_batch.rs:91–134` (`batches_equal_the_typed_methods`), `:136–190` (`non_script_changes_are_refused`), `:192–244` (`every_compared_field_is_refused`), `:246–254` (`no_change_is_byte_identical`), `:256–275` (`refused_commits_change_nothing`).
  - `crates/crpg-sim/tests/script_batch_contract.rs:94–156` (`batch_journals_holders_in_drain_order_at_the_world_tick`), `:158–176` (`zero_event_batch_commits_script_state_with_no_envelope`), `:350–394` (`accepts_quests_and_continuations_of_ids_live_in_both_worlds`), `:431–508` (`script_batches_match_the_typed_methods`), `:526–552` (`a_commit_refusal_is_returned_unchanged_and_commits_nothing`).
  - `crates/crpg-sim/tests/operation_apply.rs:120–146` (`an_operation_commits_and_journals_itself`), `:155–190` (`consequences_journal_after_the_operation`), `:214–234` (`an_undeclared_store_is_refused`), `:261–282` (`past_the_budget_is_refused_at_step_5`), `:384–413` (`steps_report_in_order`), `:415` (`a_commit_refusal_is_step_7`).
  - `crates/crpg-sim/tests/campaign_ops.rs:152–182` (`staged_state_commits_with_the_area`; quest at `:166`, version 4 at `:180`), `:186–224` (`at26_declared_change_refusals_leave_both_byte_identical`), `:311–350` (`campaign_operations_match_the_bare_wrapper`).
  - `crates/crpg-sim/tests/campaign_ops_contract.rs:189–222`, `:224–277`, `:371–414`.
- Script-side pins:
  - `crates/crpg-script/tests/executable_set.rs:13,23,49,66` pins the interpreter's accepted triggers and built-in action/check ids (`quest.set`, `quest.is`) against `crpg_data::EXECUTABLE_SET`.
  - `crates/crpg-script/tests/interpreter.rs` (quest state assertions and `world.quests()` pins throughout; e.g. `:232–274` `mvp_page_completes_the_quest_on_death`, `:463–531` `quest_trigger_runs_on_raised_and_fed_events`, `:637–680` `a_refused_move_discards_the_whole_slice`, `:766–798` `a_fault_touches_only_its_slice`, `:885–1002` `unknown_quest_and_stale_state_effects_are_refused`, `:1004–1066` `wait_suspends_commits_and_resumes`, `:1131–1175` `a_faulted_resume_ends_its_continuation`, `:1245–1282` `save_and_load_mid_wait_is_identical`, `:2241–2279` `a_handlers_effects_apply_in_order`, `:2305–2340` `a_faulted_resume_drops_the_events_it_committed_before_the_fault`).
  - `crates/crpg-script/tests/interpreter_contract.rs:93–143` (`b1_builtin_binds_exactly_quest_set_and_quest_is`), `:194–231` (`b1_handlers_read_and_write_quest_state`), `:795–862` (`b3_quest_trigger_runs_on_raised_and_fed_events`), `:2000–2001` (save/load keeps quest state).
  - `crates/crpg-script/tests/campaign_pages.rs:180–221` (`the_mvp_page_builds_from_a_campaign_and_runs`), `:277–325` (`page_problems_refuse_the_build_with_every_problem`).
  - `crates/crpg-script/tests/campaign_pages_contract.rs:242–271` (`the_mvp_page_runs_on_the_right_placement_only`), `:356–388` (`pages_and_quests_come_from_every_document`), `:390–415` (`without_the_quest_document_the_page_is_refused`).
- Host-side pins:
  - `crates/crpg-server/tests/host_pages.rs` (e.g. `:83` sets quest; `:427–998` quest assertions; `:1322` pins `run_script` in the pass file).
  - `crates/crpg-server/tests/host_pages_contract.rs` (e.g. `:76`, `:267`, `:1466–1488`, `:1908–1918` pins `run_script`).
  - `crates/crpg-server/tests/host_script_state.rs:191` (`restart_keeps_script_state`), `:170–189` (`assert_state` reads `world.quest_state`), `:295–305` (remove quest).
  - `crates/crpg-server/tests/server_binary.rs:126–139` (`with_quests`), `:616` (loaded quest state).
  - `crates/crpg-server/src/host/tests/g04_event_pages.rs:78–135` (`bound_ticks_and_commands_reserve_the_pass_record`), `:137–174` (`a_refused_pass_is_an_invariant`; `:170` quest state).
- Godot test pins: `crates/crpg-godot/src/core/tests/pages.rs:148–214` (`the_goblin_dies_and_the_quest_completes_in_play`; `:194–197`), `:254–257` (`a_campaign_without_pages_binds_an_empty_interpreter`); `crates/crpg-godot/src/core/authority/v4/tests/pages.rs:28–72` (`:33`).
- Debug string pins: search `grep -rn "format!(\"{:?}\"\|{:?}\"" crates/crpg-sim/tests/*.rs crates/crpg-sim/src/campaign/tests.rs | grep -i "campaign\|quest\|store"` found none; `grep -rn "Debug" crates/crpg-sim/tests/campaign*.rs crates/crpg-sim/src/campaign/tests.rs crates/crpg-sim/tests/continuation*.rs` found none. `{store:?}` appears only as assertion context (`campaign_state.rs:51,60,69`; `operation_registry.rs:502`; `operation_registry_contract.rs:628,643,646`; `campaign/tests.rs:24`; `world/tests.rs:193`), not as a pinned string. No `Debug` string pin on `Campaign`, `CampaignState` or `QuestProgress` was found.

## 8. Risks

- **Bytes / serde shape**: adding a field to `CampaignState` or `World` changes the wire form and `history_hash`/`campaign_hash`; `World`'s `quests` is skipped when empty (`world.rs:124–126`), `CampaignState` is skipped when empty (`campaign.rs:329–331`, `:380–385`), and `campaign_hash` must keep the empty-state one-area stream equal to `history_hash` (`campaign.rs:361–392`; pinned `tests/campaign_contract.rs:175–212`).
- **Journal order / zero-event quest writes**: `HistoryWorld::set_quest_state`/`remove_quest` commit zero events (`history/world.rs:282–300`, `:353–356`); `run_script` journals only drained `Spawned`/`Despawned` in drain order (`history/world.rs:314–348`); `apply_checked` prepends `Operation` then drained events (`apply.rs:120–131`). Any move that journals a quest change would change `history_hash` and every golden/save.
- **Error order**: `run_script` checks drained payload kinds (`history/world.rs:321`), then holder-id equality (`:337–339`), then `script_only_change` (`:340–342`), then `commit` (`:348`); `apply_checked` checks budget (`apply.rs:103–105`), run error (`:106`), undeclared store in `Store::ALL` order (`:107–119`), then commit (`:132–133`). Reordering changes which refusal wins (`tests/script_batch.rs:136–190`, `tests/operation_apply.rs:384–413`).
- **Borrow structure of the interpreter**: `PageContext::new(&*staged)` borrows `&World` (`pages.rs:50`, `interpreter.rs:1014`, `:1040`); `apply_effect` takes `&mut World` (`interpreter.rs:1135–1137`); `PageEffect` is `Copy` (`pages.rs:35`). A staged-state type replacing `&World` changes these borrows and `PageContext`'s lifetime (`pages.rs:49–65`).
- **Clone/staged world**: each slice clones the area `World` (`interpreter.rs:870`, `:933`); a staged-state type must carry both staged `World` and staged campaign state (ADR A2.5 `:890–892`) without changing the clone/commit points (`interpreter.rs:874–889`, `:936–967`).
- **Scope exhaustiveness (S-set)**: `tests/scope_guard.rs:175–193` pins 16 `World` fields (last `quests`), `CampaignState` fields `["variables"]`, three `World` destructures and four `CampaignState` destructures; `Campaign::area_mut` at `campaign.rs:229` is the line F0c-2a replaces (`campaign.rs:226–228`; `tasks/T184.md:1499–1502`), and `tests/scope_guard.rs:186–193` requires each of `is_empty`, `store_differs`, `area_mut`, `travel` to keep exactly one destructure.
- **Store/registry pins**: `Store::ALL` is pinned at 16 entries (`tests/campaign_state.rs:10–29`; `tests/operation_registry.rs:475–495`; `tests/operation_registry_contract.rs:604–607`); `Store::Quests` scope is `Scope::Campaign` (`context.rs:78`; `tests/campaign_state.rs:47`; `tests/operation_registry_contract.rs:624`); built-ins are pinned at five (`src/operation/tests.rs:64–79`; `tests/operation_combat_contract.rs:481,494–497`).
- **Tick order / schema versions**: `World::tick`/`run_systems` order is serial territory (`crates/crpg-sim/AGENTS.md` "Tick order is serial territory"); `HISTORY_VERSION` is 4 (`history.rs:66`) and `commit` upgrades only on v2/v3/v4 events or a clock (`history/world.rs:823–839`); a quest change must not bump it (`tests/continuation.rs:836,846`; `tests/script_batch_contract.rs:171`).
- **Transitional accessors**: ADR A2.5 `:894–895` forbids `#[deprecated]` (it would fail `-D warnings` in the readers); the old `World` accessors stay documented as transitional until F0c-2d (`world.rs:1296–1414`).
- **Existing shape pins**: `World` JSON key pins include `quests` (`tests/continuation.rs:123,132`; `tests/continuation_contract.rs:184–186`; `tests/continuation.rs:616–652`; `tests/continuation_contract.rs:666–674`); F0c-2a must leave them unchanged (storage does not move until F0c-2d).

## Agent log
- 2026-12-25 (UTC) · deepseek-v4.1-flash + T185-facts · Fact pack for the F0c-2a quest move contract at base ae372939.
