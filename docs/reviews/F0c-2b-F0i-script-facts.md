# F0c-2b and F0i script fact pack (T190-facts)

## 1. Header

- Base commit (`git rev-parse HEAD`): `038dcbd52b5bf2983303bc065b4bde3d51e17db4`
- Date: 2026-12-25 (UTC)
- Working tree at start: clean (`git status --short` empty).
- Note: F0c-2a is not landed at this base. `grep -rn "Staged\|staged" crates/crpg-sim/src/campaign.rs crates/crpg-sim/src/campaign/ crates/crpg-sim/src/lib.rs` finds only `store_differs`'s `staged: &CampaignState` parameter (`crates/crpg-sim/src/campaign.rs:73`) and doc comments (`campaign.rs:248`); no staged-state type and no campaign-level quest API exist in `crpg-sim` at this base (`campaign.rs:167–307` public methods: `new`, `restore`, `insert_area`, `state`, `area`, `area_mut`, `areas`, `apply_operation`; no `quest` method).
- `wc -l` of every file under `crates/crpg-script/src/` and `crates/crpg-script/tests/`:
  - `crates/crpg-script/src/bindings.rs`: 451
  - `crates/crpg-script/src/campaign.rs`: 141
  - `crates/crpg-script/src/interpreter.rs`: 1311
  - `crates/crpg-script/src/lib.rs`: 35
  - `crates/crpg-script/src/pages.rs`: 265
  - `crates/crpg-script/tests/action_bindings.rs`: 1707
  - `crates/crpg-script/tests/audit_gaps.rs`: 761
  - `crates/crpg-script/tests/campaign_pages.rs`: 395
  - `crates/crpg-script/tests/campaign_pages_contract.rs`: 799
  - `crates/crpg-script/tests/executable_set.rs`: 164
  - `crates/crpg-script/tests/interpreter.rs`: 2369
  - `crates/crpg-script/tests/interpreter_contract.rs`: 2236
  - `crates/crpg-script/tests/support/mod.rs`: 470
  - total: 10634 (src 2203, tests 8431)

## 2. What the ADR asks

All quotes are verbatim from `docs/adr/0039-crpg-range-and-scope.md` with their file line numbers.
Rows (`| F0c-2b |`, `| F0i |`):

```text
1805: | F0c-2b | **Quest move, step 2**: the interpreter and `PageContext` read and stage through the staged-state type | C | `crpg-script` | — | F0c-2a |
1806: | F0i | **Page bridge** (A1.7): `PageEffect::Operation`; a page's operations run steps 1–6 on the page's staged state and commit once; the extended page guard; `PAGES_CALL_OPERATIONS` set to `true` (A3.8). AT5b (script half) | C | `crpg-script` | 1.8, 2.2; X3 | F0b, F0c-2b |
```
A2.5 (quest move, its numbered steps), lines 872–915:

```text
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
A1.7 (page bridge), lines 699–720:

```text
699: A1.7 **Pages and scripts call operations.** A page action may invoke an
700: operation (`PageEffect::Operation` in `crpg-script`). It enters A1.3 with
701: server authority, so a page and a player using the same id run the same
702: handler and the same checks. Page atomicity (`docs/architecture/crpg-script.md`
703: "Page atomicity") is kept:
704: - a page's operations run A1.3 steps 1–6 against the page's staged state
705:   (the staged area `World` and the staged campaign state, A2.3), in page
706:   order, each seeing the previous one's staged result;
707: - the page commits once, steps 7 and 8, at slice end; a refusal at any step
708:   of any of its operations drops the whole staged slice, as a page fault
709:   does today;
710: - the page's commit guard is the union of script state and the declared
711:   change sets (A1.4) of the operations the page called. A staged change
712:   outside that union is `NotAllowedChange`.
713: 
714: Lua handlers (X1, T055) and X3 code register operations in the same
715: registry. `quest.set` and `quest.is` keep working unchanged. Test (AT5): a
716: page `rest.take` and a player `rest.take` from the same state give the same
717: authority hash. Test (AT5b): a page whose second operation is refused
718: applies neither its first nor its second; a page-called operation that
719: stages a change outside its declared set is `NotAllowedChange` and nothing
720: commits.
```
A1.3 (steps 1–6 of an operation; numbered 1–8 with the unit budget), lines 614–646:

```text
614: A1.3 **One place.** The host validates and applies every operation in one
615: function: a player intent, an AI decision, a page action (A1.7) and an X3
616: call alike. The checks run in this order:
617: 1. the id is known;
618: 2. the arguments match the signature;
619: 3. authority: the peer controls the actor, or the caller is the server's own
620:    page pass or AI;
621: 4. the handler's precondition;
622: 5. the handler runs on a staged clone, under a unit budget;
623: 6. the declared-change check (A1.4);
624: 7. commit, with the journal;
625: 8. publication.
626: 
627: A failure at steps 1–7 returns one typed refusal that names the first step
628: that failed, and the authority hash (A2.5) is unchanged. Publication (step 8)
629: runs after commit; a publication fault is a host fault under the existing
630: host fault policy, not a refusal. Offered operations (A1.10) are advisory:
631: an operation is legal only if A1.3 accepts it when it arrives. Test (AT3):
632: an unknown id, a wrong argument category, a rest during an encounter and an
633: actor the peer does not control are each refused with their step's code, and
634: the hash is unchanged; and three two-fault cases report the earlier step: an
635: unknown id with an uncontrolled actor reports step 1, a wrong argument
636: category with an uncontrolled actor reports step 2, and an uncontrolled actor
637: asking to rest in an encounter reports step 3.
638: 
639: **The unit budget** (R4 F6). A handler reads and stages state only through
640: its operation context, and every read, staged change and resolution through
641: it costs units. One call's budget is D17's per-slice unit limit (100,000,
642: `Limits::units()`); a contract may lower it, and raising it amends this
643: item. A call past the budget is refused at step 5 (`Budget`), its staged
644: clone is dropped, and the hash is unchanged. Test (AT33, F0b): a test
645: handler that stages one change per unit past the budget is refused at step
646: 5 with `Budget` and commits nothing, and the state hash is unchanged.
```
A3.8 (validation is the same compile), lines 1231–1285:

```text
1231: A3.8 **Validation is the same compile** (F-03; R3 F3, F4). The command is
1232: `crpgc validate` (`crpg-cli/src/main.rs:265`); there is no `crpgc check`,
1233: and none is added.
1234: - **The executable set is data.** `crpg-data` declares, beside
1235:   `page_actions` (`crpg-data/src/ir.rs:279`), which triggers and node kinds
1236:   execute (today `Death`, `QuestStateChange`; `Action`, `Check`, `Wait`) and
1237:   the declared action and check ids. A `crpg-script` test pins the set
1238:   against what the interpreter accepts, so it cannot drift.
1239: - **Operation ids in pages are `compile`'s.** `crpg-data` cannot know the
1240:   built-in operations (they are `crpg-sim`'s). So `crpg_data::validate`
1241:   reports `unknown_action` only for an id that is neither a declared page
1242:   action or check, nor in an engine namespace (A1.2's `crpg-data`
1243:   constant), nor in a namespace a `crpg.actions/1` document declares (F13;
1244:   none before it). Ids in those namespaces are left to `compile`, which
1245:   (F0j-2) checks them against the operation table, and accepts a page call
1246:   to an operation only when the `crpg-script` constant
1247:   `PAGES_CALL_OPERATIONS` is `true`. It is `false` until F0i sets it in its
1248:   own crate, so no step edits two crates.
1249: - **`crpg_data::validate` reads it.** It reports `unsupported_trigger`,
1250:   `unsupported_node`, `unknown_action`, `missing_subject` (a death page with
1251:   no subject) and `mixed_area_encounter` (participants in two areas, which
1252:   the sim refuses at start, `combat.rs:1179`) as positioned errors. These
1253:   are campaigns the host already refuses at open, so no runnable content is
1254:   invalidated.
1255: - **What runs but is ignored is a warning.** One table in `crpg-data`, of
1256:   `(pointer pattern, status, owner row)`, drives a `not_executed` warning
1257:   class for surfaces that are valid and that no run time reads: placement
1258:   overrides other than `/stats/<k>` and `/faction`, dialogue (until F8),
1259:   `World` and `Graph` variable declarations, non-`Int` stat kinds,
1260:   `OnRest` pools (until F0b), `Effect.grants` and tags as rule input,
1261:   `Creature.inventory`, `Item.stats`, placed items and props,
1262:   `Area.neighbours`, `ambience`, `Placement.rotation` and `scale`, asset
1263:   keys, standalone `crpg.graph/1`, `QuestState.on_enter` and `terminal`,
1264:   more than one locale, and `Ruleset.preview` (until F0h). Warnings never
1265:   fail the exit code, so existing campaigns keep passing. When the task
1266:   that wires a surface merges, the manager schedules the one-line
1267:   `crpg-data` change that deletes its row; the wiring task, in another
1268:   crate, never makes it.
1269: - **`compile` adds what needs the whole definition.** `crpgc validate` runs
1270:   A3.1's compile (F0n) with the declared signatures the host uses (built-ins
1271:   and, from F13, `crpg.actions/1`). It refuses an unknown operation id, a
1272:   use of a `World` or `Graph` variable (A2.2), a seat plan that names a
1273:   non-creature placement, and an override `compile` cannot apply.
1274: - The host adds only handler binding, which fails closed (A1.2).
1275: - **The editor** reads the data-side diagnostics directly: they are in
1276:   `crpg_data::validate`, which `crpg-edit` already links. The
1277:   compile-side ones reach it through `crpgc validate` (ADR-0038 W), because
1278:   `crpg-edit` cannot link `crpg-game` (its row is core, data and rules).
1279: 
1280: Tests: AT12a (`crpg_data::validate` refuses each of the five data-side
1281: cases at its position, warns `not_executed` for a placement `/model`
1282: override and a `Graph` declaration, and the `crpg-script` pin test passes);
1283: AT12b (`crpgc validate` refuses an unknown operation id and a page that sets
1284: a `Graph` variable at their positions); AT12c (host start refuses the
1285: AT12a and AT12b campaigns with the same codes).
```
Acceptance rows AT5 and AT5b:

```text
1940: | AT5 | A page `rest.take` and a player `rest.take` from one state give one authority hash | A1.7 | F0f |
1941: | AT5b | A page whose second operation is refused applies neither; a page-called operation outside its declared set is `NotAllowedChange` | A1.7 | F0i (script), F0f (host) |
```
Dated note 3 ("F0i, F8: a page check that rolls"), lines 2222–2224:

```text
2222: 3. **F0i, F8: a page check that rolls runs on the staged operation path.**
2223:    `run_script` refuses any RNG change, so a check that rolls cannot run in
2224:    a script batch.
```

## 3. The interpreter and `PageContext` today

Root re-exports: `crates/crpg-script/src/lib.rs:22-35` (`bindings` 22–25, `campaign` 26, `interpreter` 27–31, `pages` 32–35).

### 3.1 `bindings.rs` (451 lines)

Public items and signatures:
- `pub const MAX_BINDING_PROPOSALS: usize = 32;` — `bindings.rs:40`.
- `pub type ActionHandler = for<'a> fn(&InvocationContext<'a>, &ActionCall) -> Result<Vec<CombatAction>, HandlerError>;` — `bindings.rs:48-49`.
- `pub struct InvocationContext<'a> { world: &'a World, actor: EntityId }` (fields private) — `bindings.rs:116-119`.
  - `pub fn world(&self) -> &'a World` — `bindings.rs:123`; reads the world through `&World` only; no mutator, RNG or host handle. Doctests: read compiles `bindings.rs:59-71`; mutation `compile_fail,E0596` `:75-87`; RNG draw `compile_fail,E0596` `:91-103`; forged context `compile_fail,E0451` `:107-115`.
  - `pub fn actor(&self) -> EntityId` — `bindings.rs:128`.
- `pub struct ActionBinding { pub signature: ActionSignature, pub handler: ActionHandler }` — `bindings.rs:137-142`; `Debug` `:144-151` prints signature only.
- `pub struct ActionBindings` (private fields `declarations`, `handlers`) — `bindings.rs:157-160`; `Debug` `:162-170` prints identity and bound ids.
  - `pub fn new(declarations: ActionSignatureStore, identity: ActionBundleIdentity, bindings: Vec<ActionBinding>) -> Result<Self, BindingError>` — `bindings.rs:323-327`; checks in order identity `:328-330`, count `:331-333`, duplicate `:334-342`, unknown `:343-349`, missing `:352-364`, signature `:365-371`; no `World`.
  - `pub fn declarations(&self) -> &ActionSignatureStore` — `bindings.rs:383`.
  - `pub fn contains(&self, action_id: &str) -> bool` — `bindings.rs:388`.
  - `pub fn dispatch(&self, world: &mut World, actor: EntityId, identity: &ActionBundleIdentity, call: &ActionCall) -> Result<Vec<Option<ActionOutcome>>, BindingError>` — `bindings.rs:409-415`. World steps: `declarations.validate_call` (no world) `:416-418`; `validate_action(world, &CombatAction::EndTurn { actor })` read-only `:419`; builds `InvocationContext { world: &*world, actor }` `:424-427`; calls handler `:428`; proposal bound `:429-431`; foreign-actor check `:432-437`; empty returns without clone `:438-440`; `let mut staged = world.clone()` `:441`; each proposal through `perform_action(&mut staged, proposal)` `:443-446`; publishes once `*world = staged` `:448`; any rejection drops the clone `:445`.
- `pub enum HandlerError { Refused, UnsupportedWait }` — `bindings.rs:176-182`; `Display` `:184-192`; `Error` `:194`.
- `pub enum BindingError` — `bindings.rs:203-252`; 12 variants: `BundleMismatch` 205, `TooManyBindings` 207, `DuplicateBinding { action_id }` 209–212, `UnknownBinding { action_id }` 214–217, `MissingBinding { action_id }` 219–222, `SignatureMismatch { action_id }` 225–228, `Call(SignatureError)` 230, `Actor(CombatError)` 232, `Handler(HandlerError)` 234, `ProposalLimit` 237, `ForeignActor { index }` 240–243, `Apply { index, error }` 246–251; `Display` `:254-274`; `Error` `:276-295`.

### 3.2 `pages.rs` (265 lines)

- `pub const MAX_PAGE_EFFECTS: usize = 32;` — `pages.rs:28`.
- `pub const PAGES_CALL_OPERATIONS: bool = false;` — `pages.rs:32`.
- `pub enum PageEffect { SetQuestState { quest: Ulid, state: Ulid } }` — `pages.rs:35-44`.
- `pub struct PageContext<'a> { world: &'a World }` (private field) — `pages.rs:48-51`.
  - `pub fn world(&self) -> &'a World` — `pages.rs:55`; returns the staged `&World`, read-only.
  - `pub(crate) fn new(world: &'a World) -> Self` — `pages.rs:62`; crate-visible only, the interpreter is the sole constructor (`interpreter.rs:1014`, `:1040`).
- `pub type EffectHandler = for<'a> fn(&PageContext<'a>, &ActionCall) -> Result<Vec<PageEffect>, HandlerError>;` — `pages.rs:69-70`.
- `pub type CheckHandler = for<'a> fn(&PageContext<'a>, &ActionCall) -> Result<bool, HandlerError>;` — `pages.rs:74`.
- `pub struct EffectBinding { pub signature: ActionSignature, pub handler: EffectHandler }` — `pages.rs:77-82`; `Debug` `:84-91`.
- `pub struct CheckBinding { pub signature: ActionSignature, pub handler: CheckHandler }` — `pages.rs:94-99`; `Debug` `:101-108`.
- `pub struct PageVocabulary` (private fields: `actions: ActionSignatureStore`, `checks: ActionSignatureStore`, `effect_handlers: BTreeMap<String, EffectHandler>`, `check_handlers: BTreeMap<String, CheckHandler>`) — `pages.rs:115-120`; `Debug` `:122-136` shows declared ids only.
  - `pub fn builtin() -> Self` — `pages.rs:194`; calls `new(Vec::new(), Vec::new())` `:195`.
  - `pub fn new(actions: Vec<EffectBinding>, checks: Vec<CheckBinding>) -> Result<Self, VocabularyError>` — `pages.rs:207-210`; action store = `page_actions()` + extras `:211-214`; check store = `page_checks()` + extras `:216-219`; handlers = `QUEST_SET → set_quest` + extras `:221-225`, `QUEST_IS → is_quest` + extras `:226-230`; no `World`.
  - `pub fn actions(&self) -> &ActionSignatureStore` — `pages.rs:241`.
  - `pub fn checks(&self) -> &ActionSignatureStore` — `pages.rs:246`.
  - `pub(crate) fn effect_handler(&self, action_id: &str) -> EffectHandler` — `pages.rs:251`.
  - `pub(crate) fn check_handler(&self, action_id: &str) -> CheckHandler` — `pages.rs:259`.
- `pub enum VocabularyError { Actions(SignatureError), Checks(SignatureError) }` — `pages.rs:140-145`; `Display` `:147-155`; `Error` `:157-164`.
- Private helpers: `object_ref(call, name) -> Result<Ulid, HandlerError>` `:167-172`; `set_quest(_context: &PageContext<'_>, call: &ActionCall) -> Result<Vec<PageEffect>, HandlerError>` `:175-183` (ignores the context, returns one `SetQuestState`); `is_quest(context: &PageContext<'_>, call: &ActionCall) -> Result<bool, HandlerError>` `:186-190`, reads `context.world().quest_state(quest)` at `:189`.

### 3.3 `campaign.rs` (141 lines)

- `pub fn campaign_placement_facts(campaign: &LoadedCampaign) -> Vec<PlacementFacts>` — `campaign.rs:38`; reads `LoadedCampaign.documents` key order only (`:41-56`, prefab tags `:61-73`), no `World`.
- `pub fn campaign_interpreter(campaign: &LoadedCampaign, vocabulary: PageVocabulary) -> Result<Interpreter, CampaignPagesError>` — `campaign.rs:84-87`; `SubjectIndex::new` `:88-89`; collects `Document::Triggers` graphs and `Document::Quest` quests `:91-99`; `Interpreter::new` `:101`; no `World`.
- `pub enum CampaignPagesError { DuplicatePlacement(DuplicatePlacement), Pages(Vec<PageProblem>) }` — `campaign.rs:106-112`; `Display` `:118-130`; `Error::source` `:135-139`.

### 3.4 `interpreter.rs` (1311 lines)

Constants and small types:
- `pub const MAX_NODE_DISPATCHES: u32 = 1024;` `interpreter.rs:29`; `pub const MAX_EXECUTION_UNITS: u32 = 100_000;` `:31`; `pub const MAX_SLICES_PER_ADVANCE: u32 = 256;` `:33`.
- `pub struct Limits { dispatches: u32, units: u32, slices: u32 }` `:40-44`; `pub const DEFAULT: Limits` `:48`; `pub fn lowered(dispatches: u32, units: u32, slices: u32) -> Option<Limits>` `:56`; `pub fn dispatches(self) -> u32` `:74`; `pub fn units(self) -> u32` `:79`; `pub fn slices(self) -> u32` `:84`.
- `pub struct PlacementFacts { pub placement: Ulid, pub prefab: Ulid, pub tags: Vec<String> }` `:92-99`.
- `pub struct SubjectIndex { by_placement: BTreeMap<Ulid, (Ulid, Vec<String>)> }` `:104-106`; `pub fn new(facts: Vec<PlacementFacts>) -> Result<Self, DuplicatePlacement>` `:127`.
- `pub struct DuplicatePlacement { pub placement: Ulid }` `:110-113`; `Display` `:117`.
- `pub enum ScriptEvent { Died { entity: EntityId, placement: Ulid }, QuestEntered { quest: Ulid, state: Ulid } }` `:169-184`.
  - `pub fn from_sim(event: &SimEvent, world: &World) -> Option<ScriptEvent>` `:190-193`; on `SimEvent::Died` reads `world.combatants().get(entity).map(placement)` `:194-196` then `world.creatures().get(entity).map(placement)` `:197-202`; `Spawned`/`Despawned` map to `None` `:208`; never reads `world.events()` (pinned by test `tests/interpreter.rs:1893`).
- `pub struct Interpreter { pages: Vec<Page>, quests: BTreeMap<Ulid, Quest>, subjects: SubjectIndex, vocabulary: PageVocabulary }` `:285-290`; `Debug` `:292-302` prints page ids and quest ids only. No `Clone`, no mutator.
  - `pub fn new(pages: Vec<EventGraph>, quests: &[Quest], subjects: SubjectIndex, vocabulary: PageVocabulary) -> Result<Self, Vec<PageProblem>>` `:675-680`; validates pages/quests/subjects/vocabulary (`:681-761`); no `World`.
  - `pub fn advance(&self, world: &mut World, events: &[ScriptEvent], limits: Limits) -> AdvanceReport` `:765-770`. World steps, step by step:
    1. `let due = world.due_continuations();` `:785` (read at the start of the call only, ascending `EntityId`; later raises are queued as events, not resumed in the same call).
    2. For each event in `events` and each matching page (ascending page id, `matching` `:845-853`): `run_fresh_slice(world, page_index, limits)` `:800-801`.
    3. For each due holder: `run_resume(world, holder, limits)` `:822-823`.
    - `run_fresh_slice` `:863-891`: `let mut staged = world.clone()` `:870`; `execute(&mut staged, page, page.start, None, limits)` `:871-872`; `Completed` → `*world = staged` `:874-875`; `Suspended` → `*world = staged` `:878-879`; `Faulted` → staged dropped, returns `Faulted(fault)` and empty held events `:887-889`.
    - `run_resume` `:894-969`: `world.continuations().get(holder)` `:900`; absent → `world.despawn(holder)` on the live world `:901` and `StaleContinuation` `:902-908`; page/node not a `wait` → `world.despawn(holder)` `:916` and `StaleContinuation` `:917-923`; `wait` with no `Port::Next` edge → `staged = world.clone()` `:928`, `staged.despawn(holder)` `:929`, `*world = staged` `:930`, `Completed` `:931`; otherwise `let mut staged = world.clone()` `:933`, `execute(&mut staged, page, start, Some(holder), limits)` `:934-935`; `Completed` → `staged.despawn(holder)` `:938`, `*world = staged` `:939`; `Suspended` → `*world = staged` `:946`; `Faulted` → `world.despawn(holder)` on the live world `:959`.
    - `execute` `:973-1131` on `staged: &mut World`: node dispatch/unit budgets `:986-1009`; `Check` → `PageContext::new(&*staged)` `:1014` and `vocabulary.check_handler(&call.action_id)(&context, call)` `:1015` (read-only); `Action` → `PageContext::new(&*staged)` `:1040` and `vocabulary.effect_handler(&call.action_id)(&context, call)` `:1041`; effect count > `MAX_PAGE_EFFECTS` faults `:1056-1063`; each effect charges one unit `:1065-1076` and calls `apply_effect(staged, effect, node_id)` `:1077`; `Wait` → `resumed` holder: `staged.set_continuation(holder, ScriptContinuation { graph, node, remaining: *ticks })` `:1100-1109`; fresh: `staged.spawn_continuation(ScriptContinuation { graph, node, remaining: *ticks })` `:1112-1116`.
    - `apply_effect` `:1135-1175`: `PageEffect::SetQuestState { quest, state }` → reads `staged.quest_state(quest)` `:1143`; refuses if `self.quests.get(&quest)` is `None` `:1144-1151`, if `state` is not a state of the quest `:1152-1159`, if `from == Some(state)` returns `Ok(None)` with no write `:1160-1162`, if `!rule.allows_move(from, state)` refuses `:1163-1170`; writes `staged.set_quest_state(quest, state)` `:1171`; returns `Ok(Some(ScriptEvent::QuestEntered { quest, state }))` `:1172`.
    - No other `World` access in production `interpreter.rs`: the `World` methods named are `due_continuations`, `continuations`, `despawn`, `spawn_continuation`, `set_continuation`, `quest_state`, `set_quest_state`, `combatants`, `creatures`, plus `clone` and whole-world assignment (`:785,900,901,916,929,938,959,1101,1112,1143,1171,194,199,870,875,879,928,930,933,939,946`). `world.events()` is never called (module doc `:8-9`).
- `pub struct PageProblem { pub object: Ulid, pub pointer: String, pub code: ProblemCode }` `:307-314`; `Display` `:372-382`; `Error::source` `:384-392`.
- `pub enum ProblemCode` `:318-349`, 15 variants: `DuplicateGraph` 320, `DuplicateQuest` 322, `DuplicateNode` 324, `MissingStart` 326, `UnsupportedTrigger` 328, `MissingSubject` 330, `UnknownPlacement` 332, `UnknownQuest` 334, `UnknownQuestState` 336, `UnsupportedNode` 338, `Call(SignatureError)` 340, `QuestMoveNeverAllowed` 342, `DanglingEdge` 344, `PortMismatch` 346, `DuplicatePort` 348.
- `pub struct AdvanceReport { pub slices: Vec<SliceReport>, pub raised: Vec<ScriptEvent>, pub skipped_firings: usize, pub deferred_resumes: usize }` `:396-405`.
- `pub struct SliceReport { pub graph: Ulid, pub cause: SliceCause, pub outcome: SliceOutcome, pub dispatches: u32, pub units: u32 }` `:409-420`.
- `pub enum SliceCause { Event { index: usize }, Resume { holder: EntityId } }` `:424-435`.
- `pub enum SliceOutcome { Completed, Suspended { holder: EntityId, remaining: u64 }, Faulted(Fault) }` `:439-451`.
- `pub enum Fault { Budget { node: Ulid, limit: BudgetLimit }, Handler { node: Ulid, error: HandlerError }, EffectLimit { node: Ulid }, QuestMoveRefused { node: Ulid, quest: Ulid, from: Option<Ulid>, to: Ulid }, StaleContinuation { holder: EntityId } }` `:455-491`; `Display` `:512-524`; `Error::source` `:526-534`.
- `pub enum BudgetLimit { NodeDispatches, ExecutionUnits }` `:495-500`; `Display` `:504-510`.

## 4. Page effects

### 4.1 The effect enum(s) verbatim

`crates/crpg-script/src/pages.rs:34-44`:

```rust
/// A world change a handler proposes; only the interpreter applies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageEffect {
    /// Move `quest` to `state` (R4(b)); the interpreter judges the move.
    SetQuestState {
        /// The quest to move.
        quest: Ulid,
        /// The state it enters.
        state: Ulid,
    },
}
```

`PageEffect::Operation`: not found in code. Search run: `grep -rn "PageEffect::Operation" .` returns only `docs/adr/0039-crpg-range-and-scope.md:700,1806,1815` and `docs/reviews/` drafts/contracts; no `.rs` file names it.

### 4.2 Every producer and consumer, every crate

Production producers:
- `set_quest` — `crates/crpg-script/src/pages.rs:175-183` (the only production constructor of `PageEffect::SetQuestState`; `PageVocabulary::new` installs it for `QUEST_SET` at `pages.rs:222`).
- `PageVocabulary::new` stores owner-supplied handlers returning `Vec<PageEffect>` — `pages.rs:69-70` (type), `:223-225` (extra bindings).

Production consumers:
- `Interpreter::apply_effect` — `crates/crpg-script/src/interpreter.rs:1135-1175` (matches the single `SetQuestState` arm `:1142`); called from `execute` at `:1077`.
- `EffectHandler` return type consumers: `PageVocabulary::effect_handler` `pages.rs:251-256`; call site `interpreter.rs:1041`.
- No other crate's `src/` names `PageEffect`, `EffectHandler` or `EffectBinding`: `grep -rnE "PageEffect|PageContext|PageVocabulary|EffectHandler|CheckHandler|EffectBinding|CheckBinding|PAGES_CALL_OPERATIONS" crates` matches production code only under `crates/crpg-script/src`; outside that crate it matches `crates/crpg-game/src` (`PageVocabulary`, `PAGES_CALL_OPERATIONS`, `campaign_interpreter`), `crates/crpg-server/src` (`Interpreter`, `Limits`, `ScriptEvent`), `crates/crpg-godot/src` (`Interpreter`, `Limits`, `campaign_interpreter`, `PageVocabulary`), tests, and `AGENTS.md` files; `PageEffect` and `PageContext` appear only in `crates/crpg-script` and `crates/crpg-game/tests/interpreter_build.rs:9-12,44-50`.

Tests (listed apart):
- `crates/crpg-script/tests/interpreter.rs`: handler definitions `test_many` `:110-125`, `test_no` `:126`, `test_raw` `:130-138`, `no_effects` `:140-145`, `always_true` `:147`, `test_order` returns two `SetQuestState` `:185-199`; `vocab_many_no` `:152-165`, `vocab_raw` `:167-183`, `vocab_order` `:202-211`; `a_handlers_effects_apply_in_order` `:2241-2278`.
- `crates/crpg-script/tests/interpreter_contract.rs`: `dummy_effect` `:145-150`, `dummy_check` `:152`, `many_handler` `:1348-1361`, `no_handler` `:1363`, `raw_handler` `:1367-1378`, vocab builders `:1416-1438`; `b1_handlers_read_and_write_quest_state` `:194`; `b1_reserved_ids_are_duplicate_action` `:157`.
- `crates/crpg-game/tests/interpreter_build.rs`: `no_effects` returns `Vec<PageEffect>` `:44-46`, `always` `:48-50`; used in `host_extras_extend_the_vocabulary` `:107-134`.
- `crates/crpg-server/tests/` and `crates/crpg-godot/`: no `PageEffect` mention (grep above).

### 4.3 How a page batch is staged, checked and committed

1. Host pass: `Host::run_page_pass` — `crates/crpg-server/src/host/pages.rs:85-117`. It returns `PassResult::NotRun` when unbound `:90-92` or when `events` is empty and (`trigger != Tick` or no due continuation) `:93-96`; records `before = history.last_sequence()` `:97`; calls `self.history.run_script(|world| bound.interpreter.advance(world, &events, bound.limits))` `:98-100`; on `Ok(report)` computes `journaled = last_sequence() > before` `:103` and pushes a `PageRun` (oldest dropped at `MAX_PAGE_RUNS`) `:104-113`; on `Err(_)` returns `HostError::Invariant("page pass refused by the history")` `:115`. `run_page_pass_range` converts journal `Died` envelopes to `ScriptEvent` via `ScriptEvent::from_sim` `:47-63`, `:67-78`.
2. `HistoryWorld::run_script<R>(script: impl FnOnce(&mut World) -> R) -> Result<R, HistoryError>` — `crates/crpg-sim/src/history/world.rs:308-350`:
   - `let mut staged = self.world.clone();` `:312`; `let result = script(&mut staged);` `:313`.
   - `let drained = staged.events_mut().drain();` `:314`. Every drained envelope payload must be `SimEvent::Spawned { entity }` or `SimEvent::Despawned { entity }`, else `Err(HistoryError::NotScriptChange)` `:315-323`.
   - `spawned` and `despawned` are sorted `:324-325` and compared to the ids live in `staged` only and `self.world` only (`live_staged_only` `:326-330`, `live_owned_only` `:331-336`); any mismatch is `NotScriptChange` `:337-339`.
   - `if !self.world.script_only_change(&staged) { return Err(HistoryError::NotScriptChange); }` `:340-342`.
   - `let tick = staged.tick();` `:343`; drained payloads translated to `HistoryEvent` via `translate_legacy` `:344-347`; `self.commit(staged, events, tick)?` `:348` (journal/commit refusal returned unchanged; nothing published); `Ok(result)` `:349`.
3. `World::script_only_change(&self, staged: &World) -> bool` — `crates/crpg-sim/src/world.rs:1453-1503`, `pub(crate)`. It destructures `World` with no `..` into `entities: _`, `transforms`, `timeline`, `events: _`, `rng`, `tick`, `combatants`, `combat`, `interners`, `area`, `creatures`, `movers`, `nav`, `continuations`, `dialogues`, `quests: _` `:1454-1474`; returns `false` if any of `transforms`, `timeline`, `rng`, `tick`, `combatants`, `combat`, `interners`, `area`, `creatures`, `movers`, `nav`, `dialogues` differs `:1475-1489`; requires every id live in `self` and not in `staged` to be in `self.continuations` `:1492-1496`, and every id live in `staged` and not in `self` to be in `staged.continuations` `:1497-1501`. Deliberately not compared: `entities`, `events`, `continuations` of ids live in both, `quests`, arena free list/generations (doc `:1447-1452`).
4. `HistoryWorld::commit` is the only writer of the journal and wrapped world (invariant 14, `crates/crpg-sim/AGENTS.md`; `history/world.rs:348` is the call).

### 4.4 What happens on an error in the second effect

- Effects of one `Action` node apply sequentially to the slice's `staged: &mut World` (`crates/crpg-script/src/interpreter.rs:1064-1089`). For each effect: one unit is charged `:1065-1076`, then `self.apply_effect(staged, effect, node_id)` `:1077`.
- If the second (or any later) effect returns `Err(fault)`, the loop returns `ExecutionEnd::Faulted(fault)` immediately `:1080-1087`. Earlier effects mutated only the local `staged` clone; `run_fresh_slice`'s `ExecutionEnd::Faulted` arm drops `staged` without assignment and returns `Vec::new()` for held events `:887-889`. In a resumed slice, `run_resume`'s `Faulted` arm drops `staged` and calls `world.despawn(holder)` on the live world `:958-966`. The slice's earlier raised `ScriptEvent`s are not added to `report.raised` and not queued (`:887-889`, `:958-966`; test `tests/interpreter.rs:2305-2339`).
- Existing test of a refused second node: `crates/crpg-script/tests/interpreter.rs:637-675` (`a_refused_move_discards_the_whole_slice`: node 101 sets Q2→S4, node 102's Q→S2 is refused, world unchanged, `raised` empty); contract twin `crates/crpg-script/tests/interpreter_contract.rs:1528`.
- `run_fresh_slice` fault path (`interpreter.rs:887-889`) leaves the live `World` untouched; `Host::run_page_pass` then sees `Ok(report)` (a `Faulted` slice is a report, not `Err`) (`host/pages.rs:101-113`). `HistoryError::NotScriptChange` occurs only if `advance` left a non-script change in `staged` after a committed assignment (`interpreter.rs:875`, `:879`, `:939`, `:946`).

## 5. The page guard

### 5.1 What a page may change today

A page slice can change only script state, as enforced on the staged `World` after `advance`:
- `quests`: `Interpreter::apply_effect`'s `SetQuestState` arm writes `staged.set_quest_state(quest, state)` `crates/crpg-script/src/interpreter.rs:1171` after checking `self.quests` and `rule.allows_move` `:1143-1170`.
- `continuations`: a `Wait` node writes `staged.set_continuation(holder, ..)` (resumed) `interpreter.rs:1100-1109` or `staged.spawn_continuation(..)` (fresh) `:1112-1116`.
- Entity spawn/despawn: only continuation holders, via `spawn_continuation` / `despawn` of a holder `interpreter.rs:901,916,929,938,959,1112`; `run_script` requires the drained queue to be exactly those `Spawned`/`Despawned` and to match the live-id differences `crates/crpg-sim/src/history/world.rs:314-339`.
- Refused: `transforms`, `timeline`, `rng`, `tick`, `combatants`, `combat`, `interners`, `area`, `creatures`, `movers`, `nav`, `dialogues` (`crates/crpg-sim/src/world.rs:1475-1489`), any id live in only one world without a continuation (`:1492-1501`), dialogue changes (`world.rs:1486`), any drained event other than `Spawned`/`Despawned` (`history/world.rs:317-323`). `raw Died` pushed into `events_mut` is refused (`tests/script_batch.rs:154-157`).
- The vocabulary gate: `Interpreter::new` validates each `Action`/`Check` call against `vocabulary.actions()` / `vocabulary.checks()` (`interpreter.rs:608-609`, `check_call` `:615-628`); `PageVocabulary::builtin()`/`new` populates those stores from `page_actions()`/`page_checks()` plus extras (`pages.rs:211-219`), i.e. only `quest.set` and `quest.is` by default (`pages.rs:194-195`).

### 5.2 Exact enforcing code

- `HistoryWorld::run_script` — `crates/crpg-sim/src/history/world.rs:308-350`:
  - drained payloads only `Spawned`/`Despawned` `:314-323`;
  - `spawned`/`despawned` sorted lists equal the ids live in only one world `:324-339`;
  - `if !self.world.script_only_change(&staged) { return Err(HistoryError::NotScriptChange); }` `:340-342`;
  - `self.commit(staged, events, tick)?` `:348`.
- `World::script_only_change` — `crates/crpg-sim/src/world.rs:1453-1503`: destructures `World` with no wildcard `:1454-1474`; compares `transforms`, `timeline`, `rng`, `tick`, `combatants`, `combat`, `interners`, `area`, `creatures`, `movers`, `nav`, `dialogues` `:1475-1489`; loop over `self.ids()` demanding `self.continuations.contains(id)` for ids absent from `staged` `:1492-1496`; loop over `staged.ids()` demanding `staged.continuations.contains(id)` for ids absent from `self` `:1497-1501`.
- `HistoryError::NotScriptChange` — `crates/crpg-sim/src/history/event.rs:209`; `Display` `"NotScriptChange at history"` `:226`; `source` none (`tests/script_batch.rs:180-184`).

### 5.3 Every test that pins the guard, per crate

`crates/crpg-script`:
- `tests/interpreter.rs:637` `a_refused_move_discards_the_whole_slice`; `:766` `a_fault_touches_only_its_slice`; `:800` `handler_errors_and_the_effect_limit`; `:885` `unknown_quest_and_stale_state_effects_are_refused`; `:1131` `a_faulted_resume_ends_its_continuation`; `:1177` `stale_continuations_are_removed_and_reported`; `:2241` `a_handlers_effects_apply_in_order`; `:2281` `a_refused_move_out_of_a_state_reports_that_state`; `:2305` `a_faulted_resume_drops_the_events_it_committed_before_the_fault`; `:2342` `a_resumed_wait_with_no_next_edge_completes_and_ends_its_holder`.
- `tests/interpreter_contract.rs:194` `b1_handlers_read_and_write_quest_state`; `:1528` `b7_a_refused_move_discards_the_whole_slice`; `:1573` `b7_unknown_quest_and_stale_state_are_refused`; `:1651` `b8_a_faulted_resume_ends_its_continuation`; `:1697` `b8_stale_continuations_are_removed_and_reported`; `:1908` `b10_e1_pages_run_checks_then_actions_in_order`.
- `tests/executable_set.rs:59-164` pins the accepted trigger/node set and built-in vocabulary ids `:149-161` and `PAGES_CALL_OPERATIONS` false `:163`.

`crates/crpg-sim`:
- `tests/script_batch.rs:91` `batches_equal_the_typed_methods`; `:136` `non_script_changes_are_refused`; `:192` `every_compared_field_is_refused`; `:246` `no_change_is_byte_identical`; `:256` `refused_commits_change_nothing`; helpers `assert_refused` `:54-62`.
- `tests/script_batch_contract.rs:94` `batch_journals_holders_in_drain_order_at_the_world_tick`; `:158` `zero_event_batch_commits_script_state_with_no_envelope`; `:178` `refuses_drained_payloads_that_are_not_holder_events`; `:194` `refuses_forged_duplicated_and_absent_holder_events`; `:240` `refuses_a_holder_spawned_and_despawned_in_one_batch`; `:256` `refuses_each_compared_field_reachable_from_a_plain_base`; `:295` `refuses_an_area_change`; `:305` `refuses_entities_without_continuations`; `:320` `refuses_encounter_changes`; `:350` `accepts_quests_and_continuations_of_ids_live_in_both_worlds`; `:396` `accepts_a_holder_spawn_and_a_holder_despawn`; `:431` `script_batches_match_the_typed_methods`; `:510` `not_script_change_displays_and_has_no_source`; `:526` `a_commit_refusal_is_returned_unchanged_and_commits_nothing`.
- `tests/scope_guard.rs:170` `at11_every_field_is_named_with_no_wildcard`: requires exactly 3 `let World {` in `world.rs` with no `..` naming all 16 fields `:66-91`, `:176-183`, and exactly 4 `let CampaignState {` in `campaign.rs` naming `variables` `:113-137`, `:184-193`.

`crates/crpg-server`:
- `tests/host_pages.rs:1315-1336` `pages_rs_names_no_fenced_token` and `tests/host_pages_contract.rs:1911-1932` `pages_rs_names_no_fenced_token`: the stripped text of `src/host/pages.rs` must contain `run_script` and none of `Instant`, `SystemTime`, `thread::`, `sleep`, `recv_timeout`, `UdpSocket`, `TcpListener`, `HashMap`, `HashSet`.
- No test in `crates/crpg-server/tests` or `src/host/tests` asserts `HistoryError::NotScriptChange` or `script_only_change`: `grep -rn "NotScriptChange\|script_only_change" crates/crpg-server/tests crates/crpg-godot crates/crpg-testkit` returned no matches.

`crates/crpg-godot`, `crates/crpg-testkit`: no test mentions `PageEffect`, `PageContext`, `script_only_change`, `run_script` or `NotScriptChange` (same grep; `run_script` occurrences in `crates/crpg-testkit/tests/support/headless.rs:758,1274` are the test harness's own helper method name, not `HistoryWorld::run_script`).

## 6. Operations in definitions and pages

### 6.1 `PAGES_CALL_OPERATIONS`

Definition — `crates/crpg-script/src/pages.rs:30-32` verbatim:

```rust
/// Whether a page action may call an operation (ADR-0039 A3.8). `false`
/// until F0i; `crpg-game`'s compile reads it (F0j-2).
pub const PAGES_CALL_OPERATIONS: bool = false;
```

Re-export — `crates/crpg-script/src/lib.rs:34`.

Every reader in code (`grep -rn "PAGES_CALL_OPERATIONS" .`):
- Production, `crates/crpg-game/src/compile.rs`: import `:12`; passed as the third argument at `:114` (`page_findings(&loaded, &operations, PAGES_CALL_OPERATIONS)`); received by `page_findings`'s `pages_call_operations: bool` parameter `crates/crpg-game/src/operations.rs:116-120`; used in `judge_call` `:240-262` at `:250` (`if !pages_call_operations { return Some(CallFault::NotAllowed); }`). This is the only production read.
- Test, `crates/crpg-script/tests/executable_set.rs`: import `:12`; `assert!(!std::hint::black_box(PAGES_CALL_OPERATIONS));` `:163`.
- Test, `crates/crpg-game/tests/operations.rs`: import `:18`; O3 `:452` `let flag = std::hint::black_box(PAGES_CALL_OPERATIONS);` (`page_calls_to_operations_wait_for_the_page_bridge` `:447-493`); O10 `:791` `if !std::hint::black_box(PAGES_CALL_OPERATIONS)` (`:774-806`).
- Docs mention it (`crates/crpg-script/AGENTS.md:21,146`; `crates/crpg-game/AGENTS.md:87`; `docs/architecture/crpg-game.md:166`; `docs/architecture/crpg-script.md:176`; ADR `:1247,1802,1806,1809,2146`). `crates/crpg-script/AGENTS.md:146` still says "`PAGES_CALL_OPERATIONS` is `false` and nothing reads it yet".

### 6.2 `crates/crpg-game/src/operations.rs` public items

- `pub enum OperationSource { Builtin, Declared { file: SourcePath, target: crpg_data::OperationTarget } }` — `operations.rs:17-27`.
- `pub struct OperationEntry` (private fields `signature: ActionSignature`, `source: OperationSource`) — `:31-34`.
  - `pub fn signature(&self) -> &ActionSignature` — `:38`.
  - `pub fn source(&self) -> &OperationSource` — `:42`.
- `pub struct OperationTable` (private field `entries: BTreeMap<String, OperationEntry>`) — `:50-52`.
  - `pub(crate) fn from_loaded(loaded: &LoadedCampaign) -> Self` — `:56-65` (crate-private).
  - `fn build<'a>(declared: impl IntoIterator<Item = (&'a SourcePath, &'a ActionsDocument)>) -> Self` — `:67-95` (private; built-ins first from `OperationRegistry::builtins()` `:71-80`, then declared operations in order first-wins `:81-93`).
  - `pub fn get(&self, id: &str) -> Option<&OperationEntry>` — `:97`.
  - `pub fn ids(&self) -> impl Iterator<Item = &str> + '_` — `:101`.
  - `pub fn declared_signatures(&self) -> Vec<ActionSignature>` — `:106`.
- `pub(crate) fn page_findings(loaded: &LoadedCampaign, operations: &OperationTable, pages_call_operations: bool) -> Vec<Diagnostic>` — `:116-120` (crate-private).
- Private items: `const VARIABLE_USE_CODE: DiagnosticCode = DiagnosticCode::UnsupportedVariableScope;` `:224`; `enum Step { Action, Check }` `:227-230`; `enum CallFault { Unknown, NotAllowed, CheckStep }` `:233-237`; `fn judge_call(operations: &OperationTable, step: Step, id: &str, pages_call_operations: bool) -> Option<CallFault>` `:240-262`; `fn unusable_variables(loaded: &LoadedCampaign) -> BTreeMap<String, VariableScope>` `:265-293`.
- Crate-root exports: `pub use operations::{OperationEntry, OperationSource, OperationTable};` `crates/crpg-game/src/lib.rs:25`; `GameDefinition::operations(&self) -> &OperationTable` `crates/crpg-game/src/definition.rs:214`. `page_findings` is not exported.
- Unit tests inside `operations.rs`: `#[cfg(test)] mod tests` `:295-402`, `judge_call_follows_reading_7` `:343-390` (calls `judge_call` with `false` at `:380` and `true` at `:385`), `build_with_no_documents_is_the_builtins` `:393-401`.

### 6.3 How `compile` checks a page's operation call

- Entry: `pub fn compile(files: &BTreeMap<SourcePath, Vec<u8>>, engine_version: &str) -> Result<Compiled, CompileError>` — `crates/crpg-game/src/compile.rs:85-88`.
- Stage 3 runs `crpg_data::validate` and `crpg_data::validate_runnable` `:99-107`; any error returns `CompileError::Invalid(findings)` before stage 4 `:102-107`.
- Stage 4 `:109-118`: builds `let operations = OperationTable::from_loaded(&loaded);` `:111`; `checks.extend(page_findings(&loaded, &operations, PAGES_CALL_OPERATIONS));` `:114`; if `!checks.is_empty()` extends `findings` and returns `Err(CompileError::Invalid(findings))` `:115-118`.
- `page_findings` `crates/crpg-game/src/operations.rs:116-221`: walks every `Document::Triggers` document and every graph/node `:123-133`; for `NodeBody::Action { call }` → `Step::Action`, `NodeBody::Check { call }` → `Step::Check` `:129-133`; calls `judge_call(operations, step, &call.action_id, pages_call_operations)` `:134-136`; maps each fault to a `Diagnostic` with `code: DiagnosticCode::UnknownAction`, `severity: Severity::Error`, pointer `/graphs/{g}/nodes/{j}/body/call/action_id` `:137-168` (messages `:138-159`); then walks every `DataValue::Text` in the call's arguments through nested `List`/`Map` values and reports `World`/`Graph` variable names as `DiagnosticCode::UnsupportedVariableScope` at `/graphs/{g}/nodes/{j}/body/call/args/<escaped key>` `:169-216` (map keys are not walked, test `tests/operations.rs:840-853`; `escape_segment` from `crate::compile` `:13`, test `:858-898`).
- `judge_call` `operations.rs:240-262`, in order:
  1. `id == QUEST_SET || id == QUEST_IS` → `None` `:246-248` (always accepted as page actions/checks);
  2. `operations.get(id).is_some()` → if `!pages_call_operations` → `Some(CallFault::NotAllowed)` `:249-252`; if `step == Step::Check` → `Some(CallFault::CheckStep)` `:253-255`; else `None` `:256`;
  3. `id_namespace(id).is_some_and(is_engine_namespace)` → `Some(CallFault::Unknown)` `:258-260`;
  4. otherwise `None` `:261` (package-namespace ids and declared page actions/checks are left to stage 3 / stage 5, test `tests/operations.rs:421-442` for stage 3).
- Stage 5 `compile.rs:120-123`: `campaign_interpreter(&loaded, PageVocabulary::builtin()).map_err(CompileError::Pages)?; drop(interpreter);`. `PageVocabulary::builtin()` has only `quest.set`/`quest.is` in its stores (`crates/crpg-script/src/pages.rs:211-219`, `:221-230`), and `Interpreter::new` validates every call against those stores (`crates/crpg-script/src/interpreter.rs:608-609`, `:622-628`), so at this base an operation id in a page is refused in stage 5 as `CampaignPagesError::Pages([PageProblem { code: ProblemCode::Call(SignatureError { code: UnknownAction, .. }), .. }])` (`tests/operations.rs:706-714`). O3's flag-open branch (`tests/operations.rs:480-492`) only asserts that the stage-4 `NotAllowed` message is absent; it does not require `compile` to succeed.
- Stage 4 `checks` are appended after `entry_findings` and `override_findings` in that order `compile.rs:112-114`; test `page_findings_follow_the_entry_findings` `tests/operations.rs:774-806`.

## 7. Operation path in `crpg-sim`

### 7.1 Verbatim signatures

`Campaign::apply_operation` — `crates/crpg-sim/src/campaign.rs:252-257`:

```rust
    pub fn apply_operation(
        &mut self,
        area: Option<Ulid>,
        registry: &OperationRegistry,
        operation: &Operation,
    ) -> Result<CampaignApplied, OperationRefusal> {
```

Body (`campaign.rs:258-272`): `registry.check(operation)?` `:258` (steps 1–2); area lookup `self.areas.get_mut(&area)` else `OperationRefusal::Precondition(HandlerRefusal::Rule(CAMPAIGN_UNKNOWN_AREA))` `:259-263`; `Entry::Travel` → `self.travel(area, operation, call).map(CampaignApplied::Travel)` `:264-268`; else `history.apply_checked(entry, call, operation, Some(&mut self.state)).map(CampaignApplied::Area)` `:269-271`. `CampaignApplied { Area(Applied), Travel(EntityId) }` `:311-316`.

`HistoryWorld::apply_operation` — `crates/crpg-sim/src/history/apply.rs:50-54`:

```rust
    pub fn apply_operation(
        &mut self,
        registry: &OperationRegistry,
        operation: &Operation,
    ) -> Result<Applied, OperationRefusal> {
```

Body (`apply.rs:55-56`): `let (entry, call) = registry.check(operation)?; self.apply_checked(entry, call, operation, None)`.

`HistoryWorld::apply_checked` — `crates/crpg-sim/src/history/apply.rs:63-69`:

```rust
    pub(crate) fn apply_checked(
        &mut self,
        entry: &Entry,
        call: String,
        operation: &Operation,
        campaign: Option<&mut CampaignState>,
    ) -> Result<Applied, OperationRefusal> {
```

Body (`apply.rs:70-138`): `Entry::Combat` → `apply_combat` and map `CombatStop` to `OperationRefusal` `:71-85`; `Entry::Travel` → `Precondition(Rule(AREA_NO_CAMPAIGN))` `:87-91`; step 4 `(handler.precondition)(&self.world, operation)` `:93`; clone `staged = self.world.clone()` `:94` and `staged_state = campaign.as_deref().cloned()` `:95`; build `OperationContext::with_campaign(&mut staged, staged_state.as_mut(), operation.actor, operation.target)` `:96-101`; step 5 `(handler.run)(&mut context, operation)` `:102`; `context.exhausted()` → `Budget` `:103-105`; `ran.map_err(OperationRefusal::Run)?` `:106`; step 6 first undeclared `Store` in `Store::ALL` order where `self.world.store_differs(&staged, store)` or (with campaign) `live.store_differs(next, store)` `:107-119`; step 7 drains staged events `:120-121`, pushes `HistoryEvent::Operation { id, actor, target, call }` `:123-128` then one translated event per drained envelope `:129-131`, `self.commit(staged, events, tick)` `:132`; campaign state copied back only after commit `:134-136`; returns `Ok(Applied::Done)` `:137`. Doc says steps 3 (authority) and 8 (publication) are the host's `:49`.

`OperationContext` public methods — `crates/crpg-sim/src/operation/context.rs:174-235`:

```rust
    pub fn actor(&self) -> EntityId
    pub fn target(&self) -> Option<EntityId>
    pub fn units_left(&self) -> u32
    pub fn read<R>(&mut self, read: impl FnOnce(&World) -> R) -> Result<R, HandlerRefusal>
    pub fn stage<R>(&mut self, change: impl FnOnce(&mut World) -> R) -> Result<R, HandlerRefusal>
    pub fn read_campaign<R>(
        &mut self,
        read: impl FnOnce(&CampaignState) -> R,
    ) -> Result<R, HandlerRefusal>
    pub fn stage_campaign<R>(
        &mut self,
        change: impl FnOnce(&mut CampaignState) -> R,
    ) -> Result<R, HandlerRefusal>
```

File:line: `actor` `:176`, `target` `:181`, `units_left` `:186`, `read` `:193`, `stage` `:202`, `read_campaign` `:211-214`, `stage_campaign` `:226-229`. Each of `read`/`stage`/`read_campaign`/`stage_campaign` calls `spend()` first (`:194`, `:203`, `:215`, `:230`); `spend` `:262-273` decrements `units_left` or sets `exhausted` and returns `HandlerRefusal::Budget`; `read_campaign`/`stage_campaign` return `HandlerRefusal::Rule(CAMPAIGN_ABSENT)` (`"campaign.absent"`, `:11`) when no campaign is attached `:216-219`, `:231-234`. Crate-private on `OperationContext`: `new(world: &'w mut World, actor: EntityId, target: Option<EntityId>) -> Self` `:145-154`; `with_campaign(world: &'w mut World, campaign: Option<&'w mut CampaignState>, actor: EntityId, target: Option<EntityId>) -> Self` `:157-166`; `exhausted(&self) -> bool` `:169-171`; `refresh_record_pools(&mut self, entity: EntityId, event: RefreshEvent) -> Result<u32, HandlerRefusal>` `:243-259`.

`OperationRegistry` public methods — `crates/crpg-sim/src/operation/registry.rs:83-225`:

```rust
    pub fn new(
        bundle: Ulid,
        signatures: Vec<ActionSignature>,
        handlers: Vec<HandlerBinding>,
    ) -> Result<Self, RegistryError>
    pub fn builtins() -> Self
    pub fn identity(&self) -> &ActionBundleIdentity
    pub fn signature(&self, id: &str) -> Option<&ActionSignature>
    pub fn ids(&self) -> impl Iterator<Item = &str> + '_
    pub fn admit(&self, operation: &Operation) -> Result<(), OperationRefusal>
    pub(crate) fn check(
        &self,
        operation: &Operation,
    ) -> Result<(&Entry, String), OperationRefusal>
```

File:line: `new` `:98-102`, `builtins` `:165-168`, `identity` `:171`, `signature` `:176`, `ids` `:181`, `admit` `:192-194`, `check` `:198-201` (`pub(crate)`). `Entry` is `pub(crate)` `:55-63` and returned by `check`.

### 7.2 Visibility outside `crpg-sim`

Re-exported at the crate root (`crates/crpg-sim/src/lib.rs:23-83`), hence visible to other crates:
- `Campaign`, `CampaignApplied`, `CampaignError`, `CampaignState`, `campaign_hash` — `lib.rs:41`; `HistoryWorld`, `HistoryError`, `HistoryEvent`, `HistoryEnvelope`, `history_hash`, `MAX_OPERATION_CALL_BYTES`, `HISTORY_VERSION` — `lib.rs:59-63`; `Applied`, `HandlerBinding`, `HandlerRefusal`, `Operation`, `OperationContext`, `OperationHandler`, `OperationRefusal`, `OperationRegistry`, `RegistryError`, `Scope`, `Store`, `StoreSet`, `TargetRule` — `lib.rs:70-74`; constants `AREA_TRAVEL`, `COMBAT_END_TURN`, `COMBAT_STOP`, `COMBAT_USE_ABILITY`, `MAX_OPERATION_UNITS`, `REST_TAKE` — `lib.rs:73`.
- `pub mod campaign` and `pub mod operation` are public modules `lib.rs:24,32`; `pub mod history` `lib.rs:30`.

Not visible outside `crpg-sim` (no re-export; `pub(crate)`/`pub(super)`/private):
- `HistoryWorld::apply_checked` `history/apply.rs:63`; `HistoryWorld::apply_travel` `apply.rs:145` (`pub(crate)`); `HistoryWorld::apply_combat` `apply.rs:180` (`pub(super)`); `CombatStop` `apply.rs:26` (`pub(super)`).
- `Campaign::travel` `campaign.rs:277` (private); `CAMPAIGN_UNKNOWN_AREA` `campaign.rs:18` (`pub(crate)`).
- `OperationRegistry::check` `operation/registry.rs:198`; `Entry` `registry.rs:55`; `OperationContext::{new, with_campaign, exhausted, refresh_record_pools}` `operation/context.rs:145,157,169,243`; `CAMPAIGN_ABSENT` `context.rs:11`.
- `operation/mod.rs:29-37`: `pub(crate) use builtins::{travel_destination, travel_refusal, AREA_NO_CAMPAIGN, AREA_SAME_AREA, AREA_UNKNOWN_DESTINATION, COMBAT_CHANGES}` and `pub(crate) use registry::Entry`.
- `crates/crpg-script` already has the `crpg-sim` path edge (`crates/crpg-script/Cargo.toml:11`), so the re-exported names above can be named from `crpg-script`; the crate-private items cannot.

## 8. Callers

Dependency edges to `crpg-script` outside its own crate: `crates/crpg-game/Cargo.toml:18`, `crates/crpg-server/Cargo.toml:38`, `crates/crpg-godot/Cargo.toml:20`. `grep -rn "crpg_script\|crpg-script" crates --include=*.rs` finds code only in those three crates (plus `crates/crpg-script` itself and doc comments in `crates/crpg-sim/src/lib.rs:9`, `crates/crpg-sim/src/continuation.rs:10`). No file under `crates/crpg-cli`, `crates/crpg-testkit`, `crates/crpg-data`, `crates/crpg-rules`, `crates/crpg-core`, `crates/crpg-ai`, `crates/crpg-net`, `crates/crpg-edit` or `crates/crpg-persist` names `crpg_script`.

### 8.1 `crpg-game` — production

- `crates/crpg-game/src/lib.rs:22`: `pub use crpg_script::CampaignPagesError;`.
- `crates/crpg-game/src/compile.rs:10-13`: imports `campaign_interpreter`, `campaign_placement_facts`, `CampaignPagesError`, `PageVocabulary`, `SubjectIndex`, `PAGES_CALL_OPERATIONS`. Uses: `CompileError::Pages(CampaignPagesError)` variant `:45`; `campaign_interpreter(&loaded, PageVocabulary::builtin()).map_err(CompileError::Pages)?` `:121-122`; `page_findings(&loaded, &operations, PAGES_CALL_OPERATIONS)` `:114`; `SubjectIndex::new(campaign_placement_facts(&loaded))` `:162`.
- `crates/crpg-game/src/definition.rs:9`: imports `Interpreter`, `PageProblem`, `PageVocabulary`, `SubjectIndex`. Uses: `PageSet.subjects: SubjectIndex` `:48`; `PageSet::new(.., subjects: SubjectIndex)` `:53`; `pub fn subjects(&self) -> &SubjectIndex` `:72`; `GameDefinition::build_interpreter(&self, vocabulary: PageVocabulary) -> Result<Interpreter, Vec<PageProblem>>` `:221-231`, calling `Interpreter::new(self.pages.pages().to_vec(), self.pages.quests(), self.pages.subjects().clone(), vocabulary)` `:225-230`.

### 8.2 `crpg-game` — tests

- `crates/crpg-game/tests/operations.rs:18`: imports `ProblemCode, PAGES_CALL_OPERATIONS`; uses `PAGES_CALL_OPERATIONS` `:452`, `:791`; `ProblemCode::Call(...)` `:707-714`, `:850`.
- `crates/crpg-game/tests/interpreter_build.rs:9-12`: imports `campaign_interpreter, AdvanceReport, CheckBinding, EffectBinding, HandlerError, Interpreter, Limits, PageContext, PageEffect, PageVocabulary, ScriptEvent`; handler definitions `:44-50`; tests B1–B4 `:52-147`: `build_interpreter` `:56-59,79-85,121-124,140-143`, `campaign_interpreter` `:60,88,125`, `PageVocabulary::new` `:108-118`, `advance` `:29`.
- `crates/crpg-game/tests/compile.rs:16-18`: imports `campaign_placement_facts, Interpreter, PageVocabulary, ProblemCode, SubjectIndex` plus `CampaignPagesError` from `crpg_game` `:15`; uses `SubjectIndex::new(campaign_placement_facts(..))` `:544`, `Interpreter::new(.., PageVocabulary::builtin())` `:546-550`, `CampaignPagesError::Pages(problems)` / `ProblemCode::Call` `:596-603`.
- `crates/crpg-game/tests/compile_contract.rs:23-25`: same imports; uses `SubjectIndex::new(campaign_placement_facts(&campaign))` `:614`, `Interpreter::new` `:617-621`, `CampaignPagesError::Pages(problems)` `:667`, `ProblemCode::Call(signature)` `:673`.

### 8.3 `crpg-server` — production

- `crates/crpg-server/src/host.rs:547`: `pub report: crpg_script::AdvanceReport` field on `PageRun`; `:1229-1230`: `Host::bind_event_pages(&mut self, interpreter: crpg_script::Interpreter, limits: crpg_script::Limits) -> Result<(), HostError>`.
- `crates/crpg-server/src/host/pages.rs:14`: `use crpg_script::{Interpreter, Limits, ScriptEvent};`; `BoundPages.interpreter: Interpreter` `:23`, `.limits: Limits` `:25`; `ScriptEvent::from_sim` `:58`; `bound.interpreter.advance(world, &events, bound.limits)` `:100`.

### 8.4 `crpg-server` — tests

- `crates/crpg-server/src/host/tests/g04_event_pages.rs` (`#[cfg(test)]` module): `crpg_script::Interpreter` `:58`, `PlacementFacts` `:61`, `Interpreter::new` `:66`, `SubjectIndex::new` `:69`, `PageVocabulary::builtin()` `:70`, `bind_event_pages(.., crpg_script::Limits::DEFAULT)` `:87,101,124,139`.
- `crates/crpg-server/tests/host_pages.rs:28-30`: imports `AdvanceReport, Fault, Interpreter, Limits, PageVocabulary, PlacementFacts, ScriptEvent, SliceCause, SliceOutcome, SliceReport, SubjectIndex`; helper `build` `:117-143`, outcome/event helpers `:213-280`, `bind_event_pages`/`Limits` uses from `:424` onward (e.g. `:424,460,479,541,607,622,645,679,717,762,813,854,877,910,928,955,962,970,975,986,1009,1049,1098`), fault fixtures `:825,877`.
- `crates/crpg-server/tests/host_pages_contract.rs:33-36`: imports `AdvanceReport as ScriptReport, Fault, Interpreter, Limits, PageVocabulary, PlacementFacts, ScriptEvent, SliceCause, SliceOutcome, SliceReport, SubjectIndex`; `facts` `:100-109`, `build` `:132-140`, `bind_event_pages` `:192` and inferred slices, `SliceReport` builders `:201-215`, `ScriptEvent` `:234-235`, `SliceOutcome`/`Fault` `:227-228,1147`, `Limits::lowered` `:1217`.
- `crates/crpg-server/tests/host_script_state.rs:20`: imports `Interpreter, Limits, PageVocabulary, SubjectIndex`; `Interpreter::new` `:322`, `SubjectIndex::new(Vec::new())` `:325`, `PageVocabulary::builtin()` `:326`, `bind_event_pages(interpreter, Limits::DEFAULT)` `:332`.

### 8.5 `crpg-godot` — production and tests

- `crates/crpg-godot/src/core/mod.rs:176`: `pages: crpg_script::Interpreter` field on `BridgeCore`; `:640` and `:752`: `host.bind_event_pages(prefix.pages, crpg_script::Limits::DEFAULT)`; `:932-935`: `crpg_script::campaign_interpreter(&loaded, crpg_script::PageVocabulary::builtin())`.
- `crates/crpg-godot/src/core/tests/pages.rs:11`: `use crpg_script::{campaign_interpreter, PageVocabulary};`; `:142`: `campaign_interpreter(&loaded, PageVocabulary::builtin()).is_ok()`.

## 9. Guards and goldens

### 9.1 Pinning and guard tests

- Executable-set and gate pin: `crates/crpg-script/tests/executable_set.rs:59-164` (`executable_set_matches_the_interpreter`): wildcard-free `classify` `:17-31` and `classify_node` `:35-46`; every trigger accepted iff in `EXECUTABLE_SET.triggers` `:60-103`; every node body accepted iff in `EXECUTABLE_SET.nodes` `:105-147`; `vocabulary.actions()` equals `EXECUTABLE_SET.actions` `:149-155` and `vocabulary.checks()` equals `EXECUTABLE_SET.checks` `:156-161`; `assert!(!std::hint::black_box(PAGES_CALL_OPERATIONS));` `:163`.
- `crpg-game` operation/page checks: `crates/crpg-game/src/operations.rs` unit test `judge_call_follows_reading_7` `:343-390` (expects `NotAllowed`/`CheckStep`/`Unknown` for rows with the gate shut and open), `build_with_no_documents_is_the_builtins` `:393-401`; contract tests O1–O14 `crates/crpg-game/tests/operations.rs:313-1022`, including O3 `:447-493` and O10 `:774-806` which branch on `PAGES_CALL_OPERATIONS` (`:452`, `:791`), O7 `:689-715` (stage-5 `ProblemCode::Call(UnknownAction)` for an unbound page action), and exact diagnostic message pins `:226-292`.
- `crpg-sim` A2.6 scope guard: `crates/crpg-sim/tests/scope_guard.rs:170-201` `at11_every_field_is_named_with_no_wildcard`; requires `World` declares 16 fields with `entities` first and `quests` last `:175-178`, `CampaignState` declares `["variables"]` `:180-181`, exactly 3 `let World {` destructures in `world.rs` with no `..` `:66-91`, exactly 4 `let CampaignState {` destructures in `campaign.rs` `:113-137`, and one destructure in each of `is_empty`, `store_differs`, `area_mut`, `travel` `:186-193`.
- `crpg-sim` script-batch suites: `crates/crpg-sim/tests/script_batch.rs:90-269` and `crates/crpg-sim/tests/script_batch_contract.rs:94-546` (test list in §5.3).
- `crpg-script` interpreter/campaign suites: `crates/crpg-script/tests/interpreter.rs:232-2369`, `interpreter_contract.rs:93-2236`, `campaign_pages.rs:180-395`, `campaign_pages_contract.rs:242-799` (e.g. `the_mvp_page_runs_on_the_right_placement_only` `:242`, `page_problems_refuse_the_build_with_every_problem` `:602`, `error_text_and_sources_follow_c3_for_constructed_values` `:740`); `crates/crpg-script/tests/audit_gaps.rs:546-761` and `tests/action_bindings.rs:645-1707` pin the synchronous binding slice.
- Source-walk guards:
  - `crates/crpg-sim/tests/source_walk.rs`: `the_real_tree_keeps_the_guards_honest` `:121-136`, `combat_production_imports_are_explicit` `:591`, `history_production_imports_are_explicit` `:627`; none names `crpg-script` (grep no matches).
  - `crates/crpg-game/tests/source_guard.rs:28-44` `no_io_in_the_crate` scans every `.rs` under `crates/crpg-game/src` for 7 forbidden tokens (`:7-15`); no `crpg-script` mention.
  - `crates/crpg-server/tests/run_source_rules.rs`: `source_scan_covers_the_tree` `:184-207` requires `host/pages.rs` in the walk `:190`; `host_production_children_import_explicitly` `:290-324` includes `host/pages.rs` `:306` and rejects glob `use` in production host children `:318`; `host_pages.rs:1315-1336` and `host_pages_contract.rs:1911-1932` require `src/host/pages.rs` (comment-stripped) to contain `run_script` and no fenced token.
  - `crates/crpg-server/tests/host_pages.rs:1315-1336` and `host_pages_contract.rs:1911-1932` are the two copies of the page-file source fence.
  - `crates/crpg-script/tests` has no source-walk guard file (`find crates/crpg-script/tests -type f` lists the files in §1 only).
- `crpg-godot` page tests: `crates/crpg-godot/src/core/tests/pages.rs:67` `the_pages_fixture_is_combat_basic_plus_pages`, `:148` `the_goblin_dies_and_the_quest_completes_in_play`, `:216` `refused_pages_refuse_the_open`, `:254` `a_campaign_without_pages_binds_an_empty_interpreter`.

### 9.2 `Debug` and `Display` pins

- `Debug` exact string: `crates/crpg-game/tests/interpreter_build.rs:144-147` asserts `format!("{interpreter:?}") == "Interpreter { pages: [], quests: [], .. }"` for an empty interpreter (the `Debug` impl is `crates/crpg-script/src/interpreter.rs:292-302`, `finish_non_exhaustive` `:301`). `tests/interpreter_build.rs:86` additionally compares `format!("{first:?}")` with `format!("{second:?}")` for two fresh interpreters.
- `Debug` comparison: `crates/crpg-script/tests/interpreter_contract.rs:1998` and `:2013` compare `format!("{..:?}")` of two reports (`AdvanceReport`/`SliceReport`/`SliceOutcome`/`Fault` derive `Debug` at `interpreter.rs:395,408,438,454`).
- `Debug` no-address pin: `crates/crpg-script/tests/action_bindings.rs:1704-1705` (`let rendered = format!("{bindings:?}");`) for `ActionBindings` (`bindings.rs:162-170`).
- Exact `PageVocabulary` or `PageEffect` `Debug` string pin: not found (`grep -rn "PageVocabulary {" crates --include=*.rs` matches only `src/pages.rs` and test function definitions; `grep -rn "PageEffect" crates/crpg-script/tests` matches only handler signatures/constructions).
- `Display` and `source` pins: `crates/crpg-script/tests/interpreter.rs:1969-2045` (`Fault`, `BudgetLimit`, `VocabularyError`, `DuplicatePlacement`, `PageProblem`); `crates/crpg-script/tests/interpreter.rs:180-183` (`NotScriptChange`); `crates/crpg-script/tests/campaign_pages_contract.rs:740-799`; `crates/crpg-script/tests/interpreter_contract.rs:2103` `b20_displays_and_sources`; `crates/crpg-script/tests/action_bindings.rs:1634` `errors_display_and_expose_sources_as_pinned`; `crates/crpg-script/tests/audit_gaps.rs:580,653,685`.

### 9.3 Goldens, fixtures and shape pins

- `crpg-sim` goldens: `crates/crpg-sim/tests/goldens/history_v1.{x86_64-pc-windows-msvc,x86_64-unknown-linux-gnu}.txt`, `history_v2.*`, `history_v3.*`, `movement_v1.*`, `surface_v1.*` (10 files), driven by `crates/crpg-sim/tests/history_golden.rs`, `history_v2_golden.rs`, `history_v3_golden.rs`, `movement_golden.rs`, `surface_golden.rs`; `crates/crpg-sim/tests/operation_golden.rs:51` `golden_schedules_run_through_operations`, `:74` `routed_runs_journal_no_operation_envelope`.
- `crpg-testkit` goldens and replays: `crates/crpg-testkit/goldens/{combat_basic,replay_basic,srd_lite}_rust-1.98.0_{x86_64-pc-windows-msvc,x86_64-unknown-linux-gnu}_test-default.golden` (6 files); `.replay` files `crates/crpg-testkit/fixtures/combat_basic.replay`, `combat_srd.replay`, `replay_basic.replay`; tests `crates/crpg-testkit/tests/replay_golden.rs`, `combat_replay.rs`, `replay.rs`, `srd_replay.rs`.
- No stored golden, fixture or `.replay` file contains `"quests"`: `grep -rn '"quests"' crates --include=*.rs --include=*.json --include=*.txt --include=*.golden --include=*.replay` matches only `crates/crpg-script/src/interpreter.rs:300` (Debug field name), `crates/crpg-sim/tests/continuation.rs:123,132,616,624,625,635,643,652`, `crates/crpg-sim/tests/continuation_contract.rs:184,186,672,686,707`, and `crates/crpg-sim/tests/scope_guard.rs:178`.
- World JSON shape pins: `crates/crpg-sim/tests/continuation.rs:123` (`assert_eq!(keys(&world), with_key("quests"))`), `:132`; `crates/crpg-sim/tests/continuation_contract.rs:184,186,672,686,707`; `crates/crpg-sim/tests/scope_guard.rs:176-178`.
- History version gated by `HistoryEvent::Operation`: `pub const HISTORY_VERSION: u32 = 4;` at `crates/crpg-sim/src/history.rs:66`, re-exported `crates/crpg-sim/src/lib.rs:60`; tests pin the literal 4 at `crates/crpg-sim/tests/history_join.rs:822`, `history_v2.rs:623`, `history_v2_contract.rs:468`, `history_v3_golden.rs:112`, `movement_turn.rs:1138`, `movement_turn_contract.rs:647`, `operation_apply_contract.rs:424-425,774`, `operation_event.rs:292`, `operation_event_contract.rs:263`.
- Code golden/contract tests that pin commit bytes without a stored file: `crates/crpg-sim/tests/script_batch.rs:64-72` (`assert_same` compares `history_hash`, `read_after`, wrapper bytes), `script_batch_contract.rs:78-92`; `crates/crpg-script/tests/interpreter.rs:30-39` (`snapshot`: bytes + `state_hash`), `interpreter_contract.rs:1961-2019` (save/load and byte equality); `crates/crpg-server/tests/host_pages.rs:420-474`, `:597-712` (host page pass, save/load, replay); `crates/crpg-server/tests/host_pages_contract.rs:935-1100`.

## 10. Risks

- F0c-2a's staged-state type is absent at base: no staged type or campaign quest API in `crates/crpg-sim/src/campaign.rs:167-307`; the `area_mut` comment says F0c-2a replaces the script-site destructure (`crates/crpg-sim/src/campaign.rs:226-229`).
- `PAGES_CALL_OPERATIONS` is pinned `false` by `crates/crpg-script/tests/executable_set.rs:163`; setting it `true` fails that assertion.
- The built-in vocabulary is pinned to `EXECUTABLE_SET.actions/checks` (`quest.set`, `quest.is`) at `crates/crpg-script/tests/executable_set.rs:149-161`; adding operation ids to the page vocabulary trips it while `crpg-data` (another crate) still holds the set (`crates/crpg-script/AGENTS.md:146`).
- Stage 5 `compile` builds `PageVocabulary::builtin()` (`crates/crpg-game/src/compile.rs:121-122`) and `Interpreter::new` rejects any call outside that vocabulary's signature store (`crates/crpg-script/src/interpreter.rs:608-609,622-628`), so a page operation call accepted by stage 4 under the flag still fails stage 5 (test `crates/crpg-game/tests/operations.rs:706-714`; O3's flag-open branch asserts only absence of the stage-4 message `:480-492`).
- `PageVocabulary::new` builds its action/check stores from `page_actions()`/`page_checks()` plus extras (`crates/crpg-script/src/pages.rs:211-219`); it has no operation-registry input or operation handler map.
- The page guard rejects any non-script change at commit: `World::script_only_change` compares 12 stores and holder-only live differences (`crates/crpg-sim/src/world.rs:1453-1503`) and `run_script` returns `NotScriptChange` (`crates/crpg-sim/src/history/world.rs:340-342`), which the host maps to `HostError::Invariant("page pass refused by the history")` (`crates/crpg-server/src/host/pages.rs:115`).
- `HistoryWorld::apply_checked` journals `HistoryEvent::Operation` plus drained legacy events itself (`crates/crpg-sim/src/history/apply.rs:120-133`), while `run_script` accepts only drained `Spawned`/`Despawned` (`crates/crpg-sim/src/history/world.rs:314-323`) and commits its own event list (`:344-348`); the two journaling paths are separate.
- `apply_checked` is `pub(crate)` (`crates/crpg-sim/src/history/apply.rs:63`); `HistoryWorld::apply_operation` passes `None` for campaign state (`apply.rs:50-56`); only `Campaign::apply_operation` passes `Some(&mut self.state)` (`crates/crpg-sim/src/campaign.rs:252-271`).
- `OperationContext::{new, with_campaign, exhausted}` are `pub(crate)` (`crates/crpg-sim/src/operation/context.rs:145,157,169`); only the seven public methods `:176-235` and the re-exported types (`crates/crpg-sim/src/lib.rs:70-74`) are nameable from `crpg-script`.
- `PageContext` carries only `&'a World` (`crates/crpg-script/src/pages.rs:49-51`) and `world()` returns `&'a World` (`:55`); there is no campaign-state field or accessor on it.
- `run_script` refuses any RNG change (`crates/crpg-sim/src/world.rs:1477`); the D89 note says a rolling page check cannot run in a script batch (`docs/adr/0039-crpg-range-and-scope.md:2222-2224`).
- `World::script_only_change` and the A2.6 scope guard pin `World`'s 16 fields and exactly 3 `let World {` destructures in `world.rs` (`crates/crpg-sim/tests/scope_guard.rs:66-91,170-201`); a new field or destructure edits that test.
- `Interpreter::advance` reports a faulted slice as `Ok(AdvanceReport)` with `SliceOutcome::Faulted` and empty `raised` (`crates/crpg-script/src/interpreter.rs:887-889`; `crates/crpg-server/src/host/pages.rs:101-113`), so AT5b's "applies neither" is observable as a `Faulted` report, not an `Err` (tests `crates/crpg-script/tests/interpreter.rs:637-659,2305-2339`).
- Empty-interpreter `Debug` is pinned to exactly `"Interpreter { pages: [], quests: [], .. }"` (`crates/crpg-game/tests/interpreter_build.rs:144-147`) against the hand-written impl (`crates/crpg-script/src/interpreter.rs:292-302`); `Interpreter` derives no `Clone` (`interpreter.rs:285-290`).
- `crates/crpg-script/AGENTS.md:146` still states `PAGES_CALL_OPERATIONS` is `false` and nothing reads it, while `crates/crpg-game/src/compile.rs:12,114` reads it.
- `crates/crpg-godot/AGENTS.md:99` limits the approved `crpg-script` edge to `campaign_interpreter`, `PageVocabulary` and `Limits`, while `crates/crpg-godot/src/core/mod.rs:176` names `crpg_script::Interpreter` as a struct field; the same type is reachable as `campaign_interpreter`'s return type (`crates/crpg-script/src/campaign.rs:84-87`).
- `HistoryWorld::run_script` stages one clone of the area `World` (`crates/crpg-sim/src/history/world.rs:312`), `Interpreter` clones per slice (`crates/crpg-script/src/interpreter.rs:870,933`) and `apply_checked` clones again (`crates/crpg-sim/src/history/apply.rs:94`); page commit happens once at slice end (`crates/crpg-script/src/interpreter.rs:875,879,939,946`).

## Agent log

- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T190-facts · Recorded the exact base-commit facts for the F0c-2b and F0i `crpg-script` contracts (ADR-0039 rows, interpreter surface, page effects, page guard, operation path and callers) with file:line citations and no recommendations.
