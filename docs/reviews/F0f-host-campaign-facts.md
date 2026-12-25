# T200-facts — F0f "Host holds the Campaign" fact pack

## 1. Header

- Base commit: `038dcbd52b5bf2983303bc065b4bde3d51e17db4` (`git rev-parse HEAD`).
- Date: 2026-12-25 (UTC).
- `wc -l` of every file under `crates/crpg-server/src/` (recursive, `find ... -name "*.rs" | sort | xargs wc -l`):

```text
   491 crates/crpg-server/src/capture.rs
   821 crates/crpg-server/src/checkpoint.rs
  1309 crates/crpg-server/src/host.rs
   474 crates/crpg-server/src/host/accept.rs
   846 crates/crpg-server/src/host/admission.rs
   495 crates/crpg-server/src/host/ai.rs
   315 crates/crpg-server/src/host/approach.rs
   513 crates/crpg-server/src/host/bindings.rs
   124 crates/crpg-server/src/host/delivery.rs
   273 crates/crpg-server/src/host/frames.rs
   162 crates/crpg-server/src/host/grants.rs
   543 crates/crpg-server/src/host/lane1.rs
   202 crates/crpg-server/src/host/movement.rs
   110 crates/crpg-server/src/host/operation.rs
   368 crates/crpg-server/src/host/ops.rs
   292 crates/crpg-server/src/host/pacing.rs
   118 crates/crpg-server/src/host/pages.rs
   273 crates/crpg-server/src/host/peer_view.rs
   140 crates/crpg-server/src/host/read.rs
   159 crates/crpg-server/src/host/receipts.rs
   518 crates/crpg-server/src/host/reconnect.rs
   110 crates/crpg-server/src/host/records.rs
   926 crates/crpg-server/src/host/replication.rs
   206 crates/crpg-server/src/host/resolve.rs
    53 crates/crpg-server/src/host/tests/g00_basics.rs
   228 crates/crpg-server/src/host/tests/g01_session_defence.rs
    60 crates/crpg-server/src/host/tests/g02_read_api.rs
   401 crates/crpg-server/src/host/tests/g03_host_records.rs
   286 crates/crpg-server/src/host/tests/g04_event_pages.rs
   631 crates/crpg-server/src/host/tests/g05_v3_outbox.rs
   215 crates/crpg-server/src/host/tests/g06_v3_survivors.rs
   481 crates/crpg-server/src/host/tests/g07_v3_codes_fencing.rs
   303 crates/crpg-server/src/host/tests/g08_v3_review_survivors.rs
    91 crates/crpg-server/src/host/tests/g09_throttle.rs
   536 crates/crpg-server/src/host/tests/g10_throttle_survivors.rs
   317 crates/crpg-server/src/host/tests/g11_move_gaps.rs
    95 crates/crpg-server/src/host/tests/g12_plan_v4_stage.rs
   328 crates/crpg-server/src/host/tests/g13_plan_v4_survivors.rs
   366 crates/crpg-server/src/host/tests/g14_samples_egress.rs
   278 crates/crpg-server/src/host/tests/g15_move_survivors.rs
   133 crates/crpg-server/src/host/tests/g16_grace_a.rs
   308 crates/crpg-server/src/host/tests/g17_grace_b.rs
   557 crates/crpg-server/src/host/tests/g18_move_round_survivors.rs
   204 crates/crpg-server/src/host/tests/g19_lane1_reset.rs
   106 crates/crpg-server/src/host/tests/g20_accepted_evidence.rs
   641 crates/crpg-server/src/host/tests/g21_operation_entry.rs
   735 crates/crpg-server/src/host/tests/g22_operation_entry_contract.rs
   198 crates/crpg-server/src/host/tests/g23_intent_vocabulary.rs
   582 crates/crpg-server/src/host/tests/g24_intent_vocabulary_contract.rs
    76 crates/crpg-server/src/host/tests/mod.rs
   180 crates/crpg-server/src/host/transfer.rs
   522 crates/crpg-server/src/host_v3.rs
   355 crates/crpg-server/src/host_v4.rs
    52 crates/crpg-server/src/lib.rs
   953 crates/crpg-server/src/main.rs
   132 crates/crpg-server/src/nav.rs
  4105 crates/crpg-server/src/quic.rs
  1222 crates/crpg-server/src/run.rs
   242 crates/crpg-server/src/runner.rs
   301 crates/crpg-server/src/save.rs
 26061 total
```

## 2. What the ADR asks

Verbatim from `docs/adr/0039-crpg-range-and-scope.md`.

Row F0f (`docs/adr/0039-crpg-range-and-scope.md:1815`):

> `| F0f | **Host holds the `Campaign`** (A2.3–A2.5, A1.7): save section, authority-hash composition, quests read through the campaign API (quest move, step 3); the page pass stages campaign state and routes `PageEffect::Operation` through A1.3 with one commit per page. AT5, AT5b (host half), AT9b, AT10 (host) | C, S | `crpg-server` | A.6, A.7 | F0l, F0c-2b, F0i |`

A1.7 (`docs/adr/0039-crpg-range-and-scope.md:699-720`):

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

A2.3 (`docs/adr/0039-crpg-range-and-scope.md:825-849`):

```text
825: A2.3 **The owner is the spec's `Campaign` object.** Campaign scope lives in
826: one `Campaign` value in `crpg-sim`. Spec §2.4 names it ("cross-area effects
827: go through a message queue on the `Campaign` object"), and `World`'s own
828: documentation says it does not exist yet (SP10 amends §2.4).
829: - It holds the campaign-scope state and the host's area `HistoryWorld`s,
830:   each with its own journal. The host holds one `Campaign` where it now
831:   holds one `HistoryWorld` (`host.rs:1000`).
832: - Campaign state is never a field of an area `World`.
833: - **Journal.** A campaign-scope change made by an operation is journaled by
834:   that operation's `HistoryEvent::Operation` (A1.6), in the journal of the
835:   actor's area, in the same commit as the area changes. A change a page
836:   makes (today a quest move) is journaled as today: replay re-derives page
837:   results from the area's events, and today's quest moves commit no event
838:   (`history.rs:722–740`). There is no campaign journal and no cross-area
839:   sequence (`area.rs`, `transfer_history_entity`'s documentation).
840: - **Capture.** Capture records keep their per-journal `history_start` and
841:   `history_end` (`capture.rs:146–150`). While the host holds one loaded
842:   area (F0f), the capture stream is today's. F11, which loads a second area,
843:   names how a travel changes the capture stream before it may land.
844: - **Atomicity.** A refused or failed commit changes neither the area nor the
845:   campaign. Test (AT26): an operation that stages a change to an area store
846:   and to a campaign variable, and then fails the declared-change check,
847:   leaves both byte-identical.
848: - The first step may hold exactly one loaded area. Several loaded at once
849:   come with F11.
```

A2.4 (`docs/adr/0039-crpg-range-and-scope.md:851-870`):

```text
851: A2.4 **Survives unload, reload and travel.** Travel is an operation,
852: `area.travel`, over `transfer_history_entity` (`crpg-sim/src/area.rs:219`).
853: Campaign state does not move on travel, because no area holds it. An
854: unloaded area's state is kept in the `Campaign` and in the save, and a
855: reload restores it (an opened chest stays open). The transfer preflight
856: still refuses a holder of a continuation or an open dialogue.
857: 
858: `transfer_entity` allocates a new destination `EntityId` (`area.rs:196–205`;
859: ADR-0020). So `area.travel` returns the new id in its result; the roster
860: does not change, because it is keyed by placement id (A2.1); and the host
861: re-keys the traveller's control, disclosure and fact grants and its offered
862: operations in the same commit as the transfer.
863: 
864: Tests: AT9a (sim): a two-area campaign sets a campaign variable (and, from
865: F0c-2d, a quest state) in area A, travels to B, unloads A, checkpoints and
866: loads; both read back in B, and A's state is back when A reloads; the
867: authority hash differs from a run without the set and is equal across two
868: runs. AT9b (host, one loaded area): save and load with the campaign section
869: keep the variable and quest. AT9c (host travel, F11): a controlled entity
870: travels and the same seat still controls it, under its new `EntityId`.
```

A2.5 (`docs/adr/0039-crpg-range-and-scope.md:872-915`):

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
894:      No `#[deprecated]` attribute is used (it would fail `-D warnings` in the
895:      readers); the old accessors are documented as transitional.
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

Acceptance rows (`docs/adr/0039-crpg-range-and-scope.md:1940-1948`):

```text
1940: | AT5 | A page `rest.take` and a player `rest.take` from one state give one authority hash | A1.7 | F0f |
1941: | AT5b | A page whose second operation is refused applies neither; a page-called operation outside its declared set is `NotAllowedChange` | A1.7 | F0i (script), F0f (host) |
1946: | AT9b | Host save and load with the campaign section, one loaded area, keep the variable and the quest | A2.3, A2.5 | F0f |
1948: | AT10 | A campaign with no campaign-scope state keeps every golden, save and authority hash byte-identical | A2.5 | F0c-1, F0f |
```

Line ~2228 (`docs/adr/0039-crpg-range-and-scope.md:2228`):

```text
2228: - F0c-1 (T184): the campaign does not mark areas loaded or unloaded (D95, T184 Decision 1 A); which areas run is the server's choice, made in F0f and F11 and recomputed after every load.
```

T184 "Manager edits this contract implies" for F0f (`tasks/T184.md:1495-1498`, `:1505-1507`, `:1509-1526`):

```text
1495: - F0f's contract: wrap the host's (possibly unbound) history with
1496:   `Campaign::new`; `authority_hash` is `campaign_hash`; map
1497:   `CampaignApplied`; decide the save section's shape for unloaded areas
1498:   (draft b Q15).
1505: - If Decision 1 is B: T184b gains `load`, `unload`, `is_loaded` and the
1506:   refusal `campaign.area_unloaded`, and D6 tests a real unload; F0f and F11
1507:   call them.
1509: ## Decisions for the user
1510: 1. **Should the simulation itself record which areas are "loaded"?**
1511:    The campaign keeps the saved state of every area the party has been to,
1512:    so an opened chest stays open when you come back. Separately, the server
1513:    only runs some areas at a time; those are "loaded". The question is
1514:    whether the campaign object should also carry a loaded or unloaded mark
1515:    for each area. Option A: no. The campaign simply keeps every area, and
1516:    which ones run is the server's choice (worked out again after every load
1517:    from where the party stands, so it never needs saving). The test of
1518:    "unload area A" checks that A is no longer run and stays exactly as it
1519:    was. This is the smaller change, and the server tasks (F0f, F11) decide
1520:    loading where they decide everything else about running areas. Option B:
1521:    the campaign marks each area loaded or unloaded and refuses to run or
1522:    change an unloaded one until it is loaded again; after loading a save, no
1523:    area is loaded until the server says which. That guards against a server
1524:    bug that runs a parked area, but adds load and unload calls the server
1525:    must make at the right moments, one more refusal, and a rule for what is
1526:    loaded after a save is read. **Recommendation:** A.
```

## 3. The host's history today

`Host` and its doc comment (`crates/crpg-server/src/host.rs:1050-1107`), verbatim:

```rust
/// The serial authoritative host: one privately owned `HistoryWorld` plus
/// bounded admission, capture, and delivery ledgers.
///
/// Neither `Clone` nor `Copy`; every method is a trusted authority/adapter
/// API, never a client object.
#[derive(Debug)]
pub struct Host {
    config: HostConfig,
    history: HistoryWorld,
    /// The one operation registry (A1.2): built in `assemble`, never changed,
    /// never saved.
    registry: OperationRegistry,
    closed: bool,
    last_now_ms: u64,
    next_handle: u64,
    sessions: BTreeMap<PeerHandle, Session>,
    /// Disconnected sessions held through their grace (T025b G-3): each holds
    /// one `MAX_PEERS` slot and no egress. A graced handle is not bound.
    graces: BTreeMap<PeerHandle, Grace>,
    ingress: VecDeque<StagedCommand>,
    ingress_bytes: usize,
    egress_bytes: usize,
    executions: u64,
    last_combat_error: Option<CombatError>,
    captures: VecDeque<CaptureEntry>,
    capture_lens: VecDeque<usize>,
    capture_bytes: usize,
    capture_acknowledged: u64,
    last_capture: u64,
    ingress_caps: QueueCaps,
    egress_caps: QueueCaps,
    rates: RateCaps,
    settings: HostSettings,
    paused: Option<PauseReason>,
    timer: Option<TurnTimer>,
    timer_epoch: u64,
    /// The bound navigation mesh (T037a); `None` before a binding and after a
    /// restore (Reading 3).
    nav: Option<HostNav>,
    /// The AI driver's turn-based decision count (T153 Reading 5); host
    /// state, never checkpointed.
    ai_turn: Option<ai::AiTurn>,
    /// Whether the engagement rule has started a real-time fight in this
    /// host's lifetime (T165a S-2); host state, never checkpointed.
    engaged: bool,
    /// The admitted real-time approaches by actor (T166b B-3/B-5); host
    /// state, never checkpointed, empty after a restore.
    approaches: BTreeMap<EntityId, Approach>,
    /// The host-wide lane-1 admission order (T037d Reading 13): the next slot
    /// to admit takes it and it never repeats.
    next_move_order: u64,
    /// The bound campaign pages and their limits (T168 B-1); host state,
    /// never saved, `None` after a restore.
    pages: Option<pages::BoundPages>,
    /// The kept page-pass reports (T168 B-3), oldest first; host state,
    /// never saved.
    page_runs: VecDeque<PageRun>,
}
```

Fields, constructors, accessors and methods that hold, borrow, mutate or replace the history:

| Item | Signature / role | File:line |
|---|---|---|
| `Host::history` field | `history: HistoryWorld` | `crates/crpg-server/src/host.rs:1058` |
| `Host::new` | `pub fn new(seed: u64, config: HostConfig, now_ms: u64) -> Result<Self, HostError>`; builds `HistoryWorld::new(seed)` | `crates/crpg-server/src/host.rs:1112-1114` (`HistoryWorld::new` at `crates/crpg-sim/src/history/world.rs:33`) |
| `Host::from_history` | `pub fn from_history(history: HistoryWorld, config: HostConfig, now_ms: u64) -> Result<Self, HostError>`; refuses non-empty journal with `PendingHistory` | `crates/crpg-server/src/host.rs:1119-1128` |
| `Host::assemble` | `fn assemble(config: HostConfig, history: HistoryWorld, now_ms: u64) -> Self`; installs `history` | `crates/crpg-server/src/host.rs:1130-1133` |
| `Host::restore` | `pub(crate) fn restore(config: HostConfig, history: HistoryWorld, captures: Vec<CaptureEntry>, capture_acknowledged: u64, now_ms: u64) -> Self` | `crates/crpg-server/src/host.rs:1168-1175` |
| `Host::server_tick` | `pub fn server_tick(&self) -> u64`; reads `self.history.world().tick().get()` | `crates/crpg-server/src/host.rs:1209-1211` |
| `Host::authority_hash` | `pub fn authority_hash(&self) -> [u8; 32]`; calls `history_hash(&self.history)` | `crates/crpg-server/src/host.rs:1220-1222` |
| `Host::quest_state` | `pub fn quest_state(&self, quest: Ulid) -> Option<Ulid>`; `self.history.world().quest_state(quest)` | `crates/crpg-server/src/host.rs:1254-1256` |
| `Host::quest_count` | `pub fn quest_count(&self) -> usize`; `self.history.world().quests().len()` | `crates/crpg-server/src/host.rs:1260-1262` |
| `Host::history` accessor | `pub(crate) fn history(&self) -> &HistoryWorld` | `crates/crpg-server/src/host.rs:1276-1278` |
| `Host::save_checkpoint` | `pub fn save_checkpoint(&self) -> Result<Vec<u8>, CheckpointError>`; `checkpoint::encode(self)` | `crates/crpg-server/src/host/ops.rs:338-340` |
| checkpoint read of history | `history: host.history()` in both encode shapes | `crates/crpg-server/src/checkpoint.rs:151`, `:161` |
| checkpoint restore into host | `Host::restore(..., parsed.history, ...)` | `crates/crpg-server/src/checkpoint.rs:215-224` |

Mutations of the history are made directly through the private `history` field from `impl Host` in `host.rs` and `host/*.rs`; there is no `&mut HistoryWorld` accessor. Search `grep -rn "fn history_mut\|&mut self\.history" crates/crpg-server/src` returned no matches.

## 4. Every path that applies something

All simulation mutations are transactional in `HistoryWorld` (`commit` at `crates/crpg-sim/src/history/world.rs:767`; a refusal leaves the wrapper unchanged, per the typed methods). After a sim commit the host records the range and acknowledges; a post-commit failure is not undone (`crates/crpg-server/src/host/accept.rs:32-35`, `crates/crpg-server/src/host/ops.rs:304-309`).

### Player intent (lane 0)

- `Host::ingest` (`crates/crpg-server/src/host/admission.rs:47-91`) only stages bytes; no history call.
- `Host::pump` (`admission.rs:97-138`) calls `admit` (`admission.rs:107` -> `:251`).
- `admit` resolution/validation reads the world; accepted work:
  - `Intent::Operation` (`admission.rs:499-522`) -> `Host::enter_operation(OperationAuthority::Peer(peer), operation)` (`admission.rs:501-502`) -> `HistoryWorld::apply_operation` (`crates/crpg-server/src/host/operation.rs:68`) -> `HistoryWorld::apply_operation` (`crates/crpg-sim/src/history/apply.rs:50`) -> `apply_checked` (`apply.rs:63`) -> commit.
  - `Intent::Mode` (`admission.rs:525`) -> `HistoryWorld::request_mode` (`crates/crpg-sim/src/history/world.rs:658`).
  - `Intent::Move` (`admission.rs:546-548`) -> `HistoryWorld::perform_move` (`crates/crpg-sim/src/history/world.rs:128`).
  - `Intent::Pause`/`Unpause` (`admission.rs:579-595`) make no history call.
- Accepted work then goes through `Host::commit_accepted` (`admission.rs:597` -> `crates/crpg-server/src/host/accept.rs:36-77`), which reads `last_sequence` (`accept.rs:44`), builds capture, reads events, then calls `HistoryWorld::acknowledge` (`accept.rs:55-58`).
- Rollback: validation (`validate_action`/`validate_move`/`plan_route`, `admission.rs:362-430`) runs before any history call; `HistoryWorld` stages a clone and commits nothing on refusal; `block` (`Step::Blocked`) is returned before mutation; after a successful commit nothing is undone (`accept.rs:32-35`).

### Operation entry (trusted host)

- `Host::enter_operation` (`crates/crpg-server/src/host/operation.rs:48-80`) runs registry `admit` (`:54-55`), authority check (`:58-65`), then `self.history.apply_operation(&self.registry, operation)` (`:68`). No reservation, no tail.
- Callers: trusted host action (`host/ops.rs:80-82`), player `Intent::Operation` (`host/admission.rs:501-502`), approach standing `Stop` (`host/admission.rs:459-462`).
- Rollback: `HistoryWorld::apply_operation` -> `apply_checked` (`history/apply.rs:63-138`) runs preconditions on the live world, runs the handler on a staged clone, compares declared stores (`:107-119`), builds events, and calls `commit` (`:132`); any refusal returns before `commit` and leaves the wrapper byte-identical. The campaign-aware `Campaign::apply_operation` (`crates/crpg-sim/src/campaign.rs:252-272`) is not called anywhere in `crates/crpg-server/src/` or `crates/crpg-godot/src/` (search `grep -rnw "Campaign\|CampaignApplied\|campaign_hash"` found no code references).

### Combat

- Host actions: `Host::host_action` (`host/ops.rs:62-67`) -> `run_host_action` (`ops.rs:70-89`) -> `enter_operation(OperationAuthority::Server, &action.to_operation())` (`ops.rs:80-82`) -> `HistoryWorld::apply_operation` (`host/operation.rs:68`) -> `apply_checked` (`history/apply.rs:63`) -> `apply_combat` (`apply.rs:180-204`) -> `perform_action_tracked` (`apply.rs:187`) -> `self.commit` (`apply.rs:201`).
- Peer combat: `Intent::Operation` path above; the combat action is carried by `Resolved::combat` (`admission.rs:357-360`) and enters through `enter_operation`.
- `HistoryWorld::perform_action` (`crates/crpg-sim/src/history/world.rs:616`) is not called in production; `g21` pins no `.perform_action(` in any scanned production file and only `host/operation.rs` calls `.apply_operation(` (`crates/crpg-server/src/host/tests/g21_operation_entry.rs:590-640`).
- Rollback: `apply_combat` validates on the live world (`apply.rs:184`), stages a clone (`:185`), checks `COMBAT_CHANGES` (`apply.rs:188-190`), commits only on success (`:201-202`).

### Movement

- Lane-1 moves/halts: `Host::advance` (`host/pacing.rs:106`) -> `decide_move_window` (`host/lane1.rs:303-339`) -> `decide_move_outcome` (`lane1.rs:388-458`) -> `history.set_route` (`lane1.rs:418`) or `history.clear_route` (`lane1.rs:440`); zero-event commits, no capture record.
- Lane-1 admission `Host::ingest_move` (`lane1.rs:43-213`) causes no history write until `advance`.
- Trusted movement: `Host::bind_nav_mesh` (`host/movement.rs:28-59`) -> `history.bind_nav` (`movement.rs:35`), then `history.place` per off-mesh mover (`movement.rs:48-50`); `bind_area_bounds` (`movement.rs:66-76`) calls `bind_nav_mesh`; `place` (`movement.rs:91-100`) -> `history.place` (`:95`); `move_to` (`movement.rs:111-125`) -> `history.set_route` (`:120`); `halt` (`movement.rs:132-141`) -> `history.clear_route` (`:136`); `host_move` (`movement.rs:156-181`) -> `history.perform_move` (`:174`) then `complete_host_op` (`:179`).
- Rollback: `HistoryWorld::bind_nav` (`history/world.rs:74-85`), `place` (`:87-98`), `set_route` (`:100-113`), `clear_route` (`:115-126`), `perform_move` (`:128-151`) each clone, run the free function, map failure to `HistoryError::Move`/`Combat`, and commit nothing on failure. In `bind_nav_mesh`, `bind_nav` commits before the per-mover `place` loop; a later `place` error returns `Invariant` after earlier commits (`host/movement.rs:33-52`).

### Page batch

- Reached only from the two operation tails: `Host::complete_host_op` (`host/ops.rs:221-232`) calls `run_page_pass_range` (`pages.rs:67-78`) before `finish_host_operation`; `Host::commit_accepted` (`host/accept.rs:50-74`) reads page events then calls `run_page_pass` after acknowledgement.
- `run_page_pass_range` reads `last_sequence` (`pages.rs:75`) and `page_events` (`pages.rs:47-63`, which calls `read_events` at `pages.rs:52`); `run_page_pass` reads due continuations (`pages.rs:93`), `last_sequence` (`pages.rs:97`), then calls `self.history.run_script(|world| bound.interpreter.advance(world, &events, bound.limits))` (`pages.rs:98-100`) -> `HistoryWorld::run_script` (`crates/crpg-sim/src/history/world.rs:308-350`).
- The closure receives `&mut World` only, not campaign state (`pages.rs:98-100`); `crpg-script` `PageContext` holds only `&'a World` (`crates/crpg-script/src/pages.rs:49-64`), and the interpreter clones the world into one staged `World` per slice (`crates/crpg-script/src/interpreter.rs:870`, `:928`, `:933`) and applies quest effects there (`interpreter.rs:1143`, `:1171`). `PAGES_CALL_OPERATIONS = false` at `crates/crpg-script/src/pages.rs:32`; `PageEffect` at `crates/crpg-script/src/pages.rs:36`.
- Rollback: `run_script` runs the closure on a clone and refuses (`NotScriptChange`) if legacy events are not `Spawned`/`Despawned`, if live-id differences disagree, or if `script_only_change` is false (`history/world.rs:308-350`); `commit` refusal commits nothing. `Host` maps `Err` to `HostError::Invariant("page pass refused by the history")` (`pages.rs:115`), after which the already-committed operation stands. A journaling pass gets its own tail record (`accept.rs:68-74`; `ops.rs:226-231`).

### AI

- `Host::drive_ai` (`host/ai.rs:85-177`) -> `drive_turn_based` (`ai.rs:180-228`) or `drive_real_time` (`ai.rs:232-263`) -> `apply` (`ai.rs:266-288`): `Decision::Act` -> `host_action` (`ai.rs:269`, path above), `Decision::Move` real-time -> `move_to` (`ai.rs:272`, path above), turn-based -> `host_move` (`ai.rs:274`), `Decision::Halt` -> `halt` (`ai.rs:277`), `Decision::Hold` -> no history call. `crpg_ai::decide` reads `self.history.world()` (`ai.rs:216`, `:252`).
- Approach step: `advance` (`pacing.rs:109`) -> `approach_step` (`host/approach.rs:228-314`) -> `halt` (`approach.rs:289`), `host_action` (`approach.rs:291`), `move_to` (`approach.rs:306`).
- Rollback: the callee's own transactional rules; `apply` turns any `HostError` into `AiStep::Refused` with nothing further (`ai.rs:280-287`).

### Tick

- `Host::tick` (`host/ops.rs:31-49`) -> `reserve_host_record` when real-time or pages bound (`ops.rs:37-39`) -> `history.tick` (`ops.rs:41-43`) -> `HistoryWorld::tick` (`history/world.rs:433-435`) -> `tick_with_movement` (`history/world.rs:441-483`) -> commit; then `complete_host_op(HostOp::Tick, before)` (`ops.rs:46`), which runs the page pass and `acknowledge` (`ops.rs:329-332`).
- `Host::advance` (`host/pacing.rs:98-137`) runs `decide_move_window`, `approach_step`, `expire_timer` (`pacing.rs:111`) -> `run_host_action(HostOp::TurnTimer, &EndTurn)` (`pacing.rs:282`), then `tick()` (`pacing.rs:122`), then `engagement_due` -> `request_mode_op(TurnBased)` (`pacing.rs:126-128`).
- Rollback: tick failure commits nothing (`history/world.rs:441-483` doc + clone/commit); after commit, `complete_host_op` failure does not undo the tick.

### Spawn or despawn

- No Host production method calls `HistoryWorld::spawn`, `despawn`, `spawn_continuation`, `register_creature`, `start_encounter*`, `join_encounter`, `leave_encounter` or `end_encounter` directly. Search `grep -rn "\.spawn(\|\.despawn(\|spawn_continuation\|register_creature\|start_encounter\|join_encounter\|leave_encounter\|end_encounter" crates/crpg-server/src --include=*.rs | grep -v /tests/` returns only `runner.rs:125` (`std::thread::Builder::spawn`, not a history call).
- Such changes can occur only inside the page pass's `run_script` closure (`host/pages.rs:98-100`, through `bound.interpreter.advance`) or inside an operation handler run by `apply_checked` (`history/apply.rs:99-108`). `Host::place` (`host/movement.rs:91-100`) places an existing mover, not a spawn.
- Rollback: both carriers are transactional (`history/world.rs:308-350` for `run_script`; `history/apply.rs:100-138` for operations).

## 5. Save and load

Save types (`crates/crpg-server/src/save.rs`), verbatim:

```rust
/// Trusted campaign identity supplied by the embedding (spec §8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveIdentity {
    /// The campaign's stable authored id (`Campaign.id`).
    pub campaign_id: Ulid,
    /// The campaign's published version text, 1..=64 bytes of `0-9 A-Z a-z . + -`.
    pub campaign_version: String,
}

/// A host restored from a save, plus the engine version that wrote it.
#[derive(Debug)]
pub struct LoadedSave {
    /// The restored host: fresh sessions under the new incarnation (T022 §7).
    pub host: Host,
    /// The saving build's `ENGINE_VERSION`. Recorded, never enforced.
    pub engine_version: String,
}
```

(`save.rs:87-103`.) `SaveError` (`save.rs:105-131`), verbatim:

```rust
/// Every save-adapter failure. First failure wins (§4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// A `SaveIdentity` campaign version is empty, longer than
    /// `MAX_VERSION_TEXT_BYTES`, or outside the version alphabet.
    InvalidIdentity,
    /// The payload would exceed (encode) or exceeds (decode) `crpg_persist::MAX_PAYLOAD_BYTES`.
    TooLarge {
        /// Header plus checkpoint length (encode), or the payload length (decode).
        len: usize,
    },
    /// The header is truncated, or a length or text field is out of range.
    Malformed,
    /// Payload offsets 0..4 hold a version other than `HOST_SAVE_VERSION`.
    UnsupportedVersion {
        /// The rejected version.
        version: u32,
    },
    /// The saved campaign id differs from the expected one.
    CampaignMismatch,
    /// The saved campaign version text differs from the expected one.
    CampaignVersionMismatch,
    /// `Host::save_checkpoint` or `checkpoint::load_checkpoint` failed.
    Checkpoint(CheckpointError),
    /// `crpg_persist::save_file` or `load_file` failed.
    Persist(FileError),
}
```

Version constants and pins:

- `HOST_SAVE_VERSION: u32 = 1` (`save.rs:43`), with `HOST_SAVE_KIND` `HOSTCKPT` (`save.rs:38-41`), `ENGINE_VERSION` (`save.rs:45`), `HOST_SAVE_FIXED_BYTES = 22` (`save.rs:49`), `MAX_HOST_SAVE_HEADER_BYTES` (`save.rs:51`). Pinned by `assert_eq!(HOST_SAVE_VERSION, 1)` at `crates/crpg-server/tests/host_save.rs:1347`; hand-built v1 headers and version refusals at `host_save.rs:950-983` (0, 2, `u32::MAX` -> `UnsupportedVersion`).
- `CHECKPOINT_VERSION: u32 = 1` and `CHECKPOINT_VERSION_HOST_RECORDS: u32 = 2` (`checkpoint.rs:54`, `:56`). Pinned at `crates/crpg-server/tests/host_records.rs:487-488` and `crates/crpg-server/tests/host_records_contract.rs:438-439`. Version text pins at `host_records.rs:478`, `:502-503`, `:575`, `:589`; `host_records_contract.rs:800-816`, `:1151-1182`.
- `MAX_CHECKPOINT_BYTES = 16 * 1024 * 1024` (`checkpoint.rs:58`). `HISTORY_VERSION = 4` in the sim (`crates/crpg-sim/src/history.rs:66`) with wrapper versions 1–3 still read (`history.rs:66-72`).

Writer and reader:

- Host save payload writer `encode_host_save(identity, checkpoint)` (`save.rs:165-192`); header layout documented at `save.rs:3-26`; reader `decode_host_save(payload, expected, new_incarnation, now_ms)` (`save.rs:196-269`).
- File adapter `save_host_file` (`save.rs:272-284`) calls `host.save_checkpoint()` (`save.rs:278`) -> `Host::save_checkpoint` (`host/ops.rs:338-340`) -> `crate::checkpoint::encode(host)` (`checkpoint.rs:131-172`). Reader `load_host_file` (`save.rs:287-301`) -> `crpg_persist::load_file` (`save.rs:298`) -> `decode_host_save` (`save.rs:300`) -> `load_checkpoint` (`save.rs:262`).
- Checkpoint encoder `encode` (`checkpoint.rs:131-172`) emits compact JSON in field order `version`, `incarnation`, `protocol`, `server_tick`, `history: &HistoryWorld` (`checkpoint.rs:107-115` and `:119-128`), `captured`, optional `host_records`, `capture_acknowledged`; it reads `host.history()` at `checkpoint.rs:151` / `:161` and splits `CaptureEntry::Command`/`Host` at `:137-142`.
- Checkpoint reader `load_checkpoint(bytes, new_incarnation, now_ms)` (`checkpoint.rs:176-225`) and `load_checkpoint_from_reader` (`checkpoint.rs:230-244`). Decoder `CheckpointSeed`/`CheckpointVisitor` (`checkpoint.rs:485-587`) accepts keys `version`, `incarnation`, `protocol`, `server_tick`, `history` (`HistorySeed`, `checkpoint.rs:593-599`, which deserializes `HistoryWorld` directly), `captured`, `host_records`, `capture_acknowledged`; then checks `pending_len == 0` (`:205-207`), `server_tick == history.world().tick()` (`:208-210`), capture validation (`:211`, `validate_captures` `:259-320`), incarnation strictly greater (`:212-214`), and constructs `Host::restore` (`:215-224`).
- Embedded binary uses `load_host_file` at `crates/crpg-server/src/main.rs:763` and `save_host_file` at `main.rs:564`.
- `Checked/Deserialized HistoryWorld` (`crates/crpg-sim/src/history/de.rs:1048`) carries the save's history; its own shape and validation live in sim.

How an older save is handled:

- Host save header: offsets 0..4 are the frozen version prefix; any version other than `HOST_SAVE_VERSION` is refused as `UnsupportedVersion` before any other field is parsed (`save.rs:17-20`, `save.rs:211-220`).
- Checkpoint: version 1 and version 2 are both accepted (`checkpoint.rs:528-531`). Version 1 has no `host_records` key and loads as version 2 with an empty host list (`checkpoint.rs:12-21`, `:566-575`); version 2 requires the key (`:568-574`). A version-1 checkpoint with `host_records` present is rejected as an unknown field (`checkpoint.rs:571-573`). An empty version-2 list writes back as version 1 (`checkpoint.rs:143-166`; tests `host_records.rs:498-504`, `host_records_contract.rs:1348-1375`). Unknown version is recorded in `Flags::version` and returned as `UnsupportedVersion` (`checkpoint.rs:528-530`, `:195-196`).
- Older wrapper versions inside `HistoryWorld` (1, 2 and 3 read; 4 written) are handled in `crates/crpg-sim/src/history.rs:66-72` and `crates/crpg-sim/src/history/de.rs:1048`; `HISTORY_VERSION` pin test at `crates/crpg-sim/tests/history_v3_golden.rs:112`.
- The header's campaign id/version are identity checks only (`save.rs:19-20`, `:251-259`); the engine version is recorded, never enforced (`save.rs:263-268`; test `host_save.rs:781-799`).

Every test or golden save file:

- The one checked-in server authority fixture is `crates/crpg-server/tests/fixtures/three_combatants.json` (included at `crates/crpg-server/tests/host_capture.rs:58`, `tests/host_legal.rs:17`, `tests/host_records_contract.rs:41`, `tests/support/mod.rs:9`, `tests/support/quic_host_rig.rs:44`, `src/host/ai.rs:303`; described in `crates/crpg-server/tests/host_capture.rs:17-20`). It is a serialized `HistoryWorld`, not a file-save envelope.
- No stored `.save`, `.golden` save, or checkpoint golden file exists under `crates/`: `find crates -type f \( -name "*.json" -o -name "*.golden" -o -name "*.save" -o -name "*.bin" \)` returned the fixture/JSON/golden lists, none a host save/checkpoint golden. Tests write saves only under `CARGO_TARGET_TMPDIR/crpg-server/...` (`host_save.rs:26-27`; `host_script_state.rs:13`; `dedicated_smoke.rs:103`, `:698`; `host_pages.rs:384-410`).
- Byte-shape pins live in tests, not files: `host_records.rs:478-504`, `:789-896`, `:942-959`; `host_records_contract.rs:785-816` (`expected_v1`), `:1151-1182`, `:1348-1398`; `host_save.rs:758-780` (hand-built header layout), `:829-850`, `:950-1048`; `host_pages.rs:1240-1280` (capture/history ranges); `host_pages_contract.rs:708-710`, `:935-960`, `:1025-1087`, `:1320`.
- Sim goldens that pin `HistoryWorld` bytes/hashes (trip if history serialization changes): `crates/crpg-sim/tests/goldens/history_v1.*`, `history_v2.*`, `history_v3.*`, `movement_v1.*`, `surface_v1.*`, plus `crates/crpg-testkit/goldens/*.golden`.

## 6. Hashes

`Host::authority_hash` (`crates/crpg-server/src/host.rs:1220-1222`):

```rust
    pub fn authority_hash(&self) -> [u8; 32] {
        history_hash(&self.history)
    }
```

`history_hash` (`crates/crpg-sim/src/history.rs:127-139`) inputs, in order:

1. For every `(entity, transform)` in `world.world.transforms().iter()` (`history.rs:128`), assert `position` and `velocity` values are finite (`:129-135`); panic message at `:130-133`.
2. `serde_json::to_vec(world)` on the whole `HistoryWorld` (`:136-137`) — the canonical wrapper fields in declaration order `version`, `world`, `acknowledged`, `next_seq`, `pending` (`history.rs:102-115`; doc `:119-126`: complete canonical wrapper, pending history and acknowledgement state, no exclusions).
3. `blake3::hash(&bytes).into()` (`:138`).

`Campaign::campaign_hash` (`crates/crpg-sim/src/campaign.rs:368-392`) hashes, in order: finite check over all held areas' transforms (`:369-378`); if `state` is not empty, `{"state":` + state JSON + `}` (`:380-385`); then each area wrapper's JSON in ascending key order (`:386-390`); BLAKE3 (`:391`). It is not called by any server or godot source (`grep -rnw "campaign_hash"` found no matches in `crates/crpg-server/src` or `crates/crpg-godot/src`).

No stored golden contains an `authority_hash`: `grep -rn "authority_hash" crates/crpg-testkit/goldens crates/crpg-sim/tests/goldens` returned no matches. Tests pin it relationally or against a mirror (`history_hash` of a test-owned `HistoryWorld`) in:

- `crates/crpg-godot/src/core/tests.rs`: 331, 336, 357, 515, 605
- `crates/crpg-server/src/host/tests/g03_host_records.rs`: 251, 254, 293, 302, 325, 332, 338
- `crates/crpg-server/src/host/tests/g04_event_pages.rs`: 90, 93, 250, 267
- `crates/crpg-server/src/host/tests/g07_v3_codes_fencing.rs`: 359, 426
- `crates/crpg-server/src/host/tests/g21_operation_entry.rs`: 56, 360, 387, 413, 453, 573
- `crates/crpg-server/src/host/tests/g22_operation_entry_contract.rs`: 22, 470, 512, 551, 599
- `crates/crpg-server/tests/host_ai.rs`: 8, 260, 272, 377, 579, 1158, 1174, 1183
- `crates/crpg-server/tests/host_ai_contract.rs`: 249, 335, 339, 562, 1027, 1066, 1111, 1119, 1127, 1208
- `crates/crpg-server/tests/host_approach_rt.rs`: 11, 389, 524, 532
- `crates/crpg-server/tests/host_approach_tb.rs`: 377, 544, 552, 1037, 1043
- `crates/crpg-server/tests/host_capture.rs`: 9, 561, 603, 1395, 1939, 1962, 1986, 1987, 2056, 2416
- `crates/crpg-server/tests/host_engage.rs`: 11, 186, 235
- `crates/crpg-server/tests/host_lane1.rs`: 299, 435, 443, 456, 1023, 1026, 2780
- `crates/crpg-server/tests/host_legal.rs`: 304, 311, 455, 473, 490
- `crates/crpg-server/tests/host_nav.rs`: 165, 177, 279, 398, 1189, 1218, 1236
- `crates/crpg-server/tests/host_ops.rs`: 262, 295, 411, 414, 424, 434, 458, 467, 481, 490, 612, 620, 770, 1009, 1011, 1014, 1017, 1044, 1047
- `crates/crpg-server/tests/host_pages.rs`: 619, 629, 632, 651, 663, 684, 707, 721, 953, 958
- `crates/crpg-server/tests/host_pages_contract.rs`: 546, 974, 982, 1006, 1010, 1020, 1037, 1044, 1072, 1077, 1081, 1104, 1450, 1457, 1487, 1489, 1793, 1797, 1900
- `crates/crpg-server/tests/host_pause.rs`: 291, 324, 405, 413, 521, 553, 1132
- `crates/crpg-server/tests/host_quic.rs`: 9, 252, 373, 482, 653, 670, 688, 1124, 1127, 1134, 1137, 1155, 1158, 2417
- `crates/crpg-server/tests/host_quic_move.rs`: 1290, 2648, 2653, 2659, 2668, 2669
- `crates/crpg-server/tests/host_quic_transfer.rs`: 1623, 1734
- `crates/crpg-server/tests/host_reconnect.rs`: 316, 1212
- `crates/crpg-server/tests/host_reconnect_contract.rs`: 259
- `crates/crpg-server/tests/host_reconnect_v4.rs`: 815
- `crates/crpg-server/tests/host_records.rs`: 200, 490, 505, 952, 1053, 1056, 1119
- `crates/crpg-server/tests/host_records_contract.rs`: 319, 620, 638, 776, 1011, 1047, 1282, 1363, 1474, 1483, 1523, 1762, 1767, 1787, 1791
- `crates/crpg-server/tests/host_rt_fight.rs`: 10, 233, 287, 353, 719, 722
- `crates/crpg-server/tests/host_save.rs`: 13, 456, 477, 478, 509, 528, 549, 550, 552, 634, 717, 721, 726, 733, 736, 742, 747, 749, 776, 798, 871, 1045, 1047, 1087, 1101, 1201, 1245
- `crates/crpg-server/tests/host_script_state.rs`: 145, 146, 155, 161, 243, 244, 272, 273
- `crates/crpg-server/tests/host_transfer.rs`: 725
- `crates/crpg-server/tests/host_v3_publish.rs`: 296, 447
- `crates/crpg-server/tests/host_v3_session.rs`: 146, 354
- `crates/crpg-server/tests/host_v3_timing.rs`: 195
- `crates/crpg-server/tests/host_v4_move.rs`: 220, 351, 359, 721
- `crates/crpg-server/tests/host_v4_session.rs`: 200, 565, 573
- `crates/crpg-server/tests/run_dedicated.rs`: 263, 375, 397, 398, 419, 420
- `crates/crpg-server/tests/run_intake_observer.rs`: 503, 511, 513, 525
- `crates/crpg-server/tests/run_loop.rs`: 535, 536, 557, 558, 1191, 1192, 1271, 1272, 1298, 1299, 1302, 1303, 1371, 1372, 1388, 1389, 1392, 1393, 1470, 1480, 1481, 1516, 1517, 2169, 2170
- `crates/crpg-server/tests/run_loop_contract.rs`: 497, 522, 523
- `crates/crpg-server/tests/run_loop_v4.rs`: 397, 398
- `crates/crpg-server/tests/run_runner.rs`: 256, 261, 484, 489
- `crates/crpg-server/tests/support/quic_host_rig.rs`: 484
- `crates/crpg-testkit/tests/headless_harness.rs`: 670, 1681
- `crates/crpg-testkit/tests/host_malicious.rs`: 232, 234
- `crates/crpg-testkit/tests/host_movement.rs`: 377, 753, 765, 935, 953
- `crates/crpg-testkit/tests/support/headless.rs`: 325, 1380, 1382

## 7. Quest reads

Production code in `crates/crpg-server/src/` (tests excluded):

- `crates/crpg-server/src/host.rs:1254-1256`: `pub fn quest_state(&self, quest: Ulid) -> Option<Ulid> { self.history.world().quest_state(quest) }` — reads `World::quest_state` (`crates/crpg-sim/src/world.rs:1302-1307`).
- `crates/crpg-server/src/host.rs:1260-1262`: `pub fn quest_count(&self) -> usize { self.history.world().quests().len() }` — reads `World::quests` (`crates/crpg-sim/src/world.rs:1297-1299`).
- `crates/crpg-server/src/main.rs:768`: `let quests = host.quest_count();` and `:769-774`: refuses start unless `--unbound-pages` when `quests > 0`.
- No other quest-state read in production: `grep -rnw "quest\|quests\|quest_state\|quest_count\|set_quest_state\|remove_quest" crates/crpg-server/src --include=*.rs | grep -v /tests/` returns only comments in `host/pages.rs:4`, `:22` and the lines above. `host/pages.rs` itself does not read quest state; the interpreter receives `&mut World` in `run_script` (`host/pages.rs:98-100`).

Production code in `crates/crpg-godot/src/`: no quest-state read found. `grep -rnw "quest\|quests\|quest_state\|quest_count\|set_quest_state\|remove_quest" crates/crpg-godot/src --include=*.rs | grep -v /tests/ | grep -v tests.rs` returned no matches. Tests apart, the reads are `crates/crpg-godot/src/core/tests/pages.rs:194-197`, `:257` and `crates/crpg-godot/src/core/authority/v4/tests/pages.rs:33`.

Quest writes in production: `HistoryWorld::set_quest_state` (`crates/crpg-sim/src/history/world.rs:283-293`) and `remove_quest` (`:295-306`) are reached in the host only through the page pass's `run_script` closure (`host/pages.rs:98-100`), which accepts any script-state change on the staged `World`.

## 8. Capture and replay

What the capture stream records (`crates/crpg-server/src/capture.rs`):

- `CapturedRecord` (`capture.rs:137-160`): `capture_seq`, `epoch`, `lane`, `seq`, `history_start` (exclusive), `history_end` (inclusive), `outcome: Option<CapturedOutcome>` (symbolic fields only: actor, target, ability, outcome text, damage; `capture.rs:81-93`), `processed_tick`, `events: Vec<HistoryEnvelope>` (clone of the exact history range), `views` (`CapturedView`: epoch, health entries, optional turn; `capture.rs:124-132`).
- `HostRecord` (`capture.rs:178-192`): `capture_seq`, `op: HostOp` (`Tick`/`Action`/`TurnTimer`; `capture.rs:166-173`), `history_start`, `history_end`, `processed_tick`, `events`.
- `CaptureEntry` (`capture.rs:196-201`) is `Command(CapturedRecord)` or `Host(HostRecord)`; bounds at `capture.rs:35-64` (`MAX_CAPTURE_RECORDS = 4096`, `MAX_CAPTURE_BYTES = 8 MiB`, `MAX_CAPTURE_RECORD_BYTES = 16 KiB`, `MAX_NEW_EVENTS_PER_COMMAND = 3`, `MAX_NEW_EVENTS_PER_COMMAND_RT = 4`, `MAX_HOST_RECORD_EVENTS = 4096`, `MAX_HOST_RECORD_BYTES`).
- The capture doc (`capture.rs:3-21`) says a record is appended after `HistoryWorld::perform_action`; in the current host the sim entry is `HistoryWorld::apply_operation` (`host/operation.rs:68`) for operations/combat, plus `tick`/`request_mode`/`perform_move`/`set_route`/`clear_route`/`place`/`bind_nav`/`run_script`.

Where history is read for capture:

- Accepted command: `Host::commit_accepted` reads `self.history.last_sequence()` (`host/accept.rs:44`); `capture_accepted` reads `self.history.read_after(before, MAX_HISTORY_PAGE)` (`accept.rs:101-104`), checks count (`:105-107`), builds captured outcome from events (`:108`), reads `self.history.world()` (`:109`), and stores `history_start: before, history_end: after, events` in `CapturedRecord` (`:192-203`). `accepted_room` checks `self.history.pending_len()` (`accept.rs:320`).
- Host operation: `finish_host_operation` reads `last_sequence()` (`host/ops.rs:242`); `read_host_record` (`ops.rs:284-302`) calls `read_events(before, after)` (`ops.rs:257-279` loop over `self.history.read_after(cursor, MAX_HISTORY_PAGE)` at `:269-272`), builds `HostRecord`; `finish_host_op` reads events again (`ops.rs:316-317`), appends `CaptureEntry::Host`, then acknowledges (`ops.rs:329-332`).
- Page events: `page_events` reads `self.read_events(before, after)` (`host/pages.rs:52`) and `self.history.world()` (`:53`); `run_page_pass_range` reads `last_sequence` (`pages.rs:75`); `run_page_pass` reads due continuations (`pages.rs:93`) and `last_sequence` (`pages.rs:97`, `:103`).
- Before-sequence markers for ranges: `host/admission.rs:440`, `host/movement.rs:173`, `host/ops.rs:40`, `:79`, `:107`.
- Auto-pause reads history envelopes from the range: `host/pacing.rs:211` `self.history.read_after(cursor, MAX_HISTORY_PAGE)`.
- Checkpoint validation reads `parsed.history.last_sequence()` (`checkpoint.rs:261`) and checks each record's `history_start`/`history_end` against `last_history`, event count, contiguity and adjacency (`checkpoint.rs:259-306`, `:342-350`, `:393-403`); `server_tick == parsed.history.world().tick().get()` (`:208-210`).
- Capture entries are persisted in the checkpoint JSON (`checkpoint.rs:107-128`, `:137-142`); replay is re-running captured history/page state, tested at `crates/crpg-server/tests/host_pages.rs:670` and `host_pages_contract.rs:975-982`, `:1064-1090`; host-record replay at `host_ops.rs:757`. There is no campaign journal or cross-area capture coding at this base (`docs/adr/0039-crpg-range-and-scope.md:833-843`).

## 9. `Campaign` today

Every public item of `crates/crpg-sim/src/campaign.rs`, signature and line:

- `pub struct CampaignState` (`campaign.rs:29-37`; `#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]` at `:27-28`, `#[serde(deny_unknown_fields)]` `:28`).
  - `pub fn new() -> Self` (`:41-43`).
  - `pub fn is_empty(&self) -> bool` (`:46-49`).
  - `pub fn variable(&self, name: &str) -> Option<&DataValue>` (`:52-54`).
  - `pub fn variables(&self) -> &BTreeMap<String, DataValue>` (`:57-59`).
  - `pub fn set_variable(&mut self, name: &str, value: DataValue) -> Option<DataValue>` (`:62-64`).
  - `pub fn remove_variable(&mut self, name: &str) -> Option<DataValue>` (`:67-69`).
- `pub struct Campaign` (`campaign.rs:132-138`; `#[derive(Debug, Clone, PartialEq)]` `:132`).
  - `pub fn new(area: HistoryWorld) -> Self` (`:169-176`).
  - `pub fn restore(state: CampaignState, areas: Vec<HistoryWorld>) -> Result<Self, CampaignError>` (`:180-195`).
  - `pub fn insert_area(&mut self, area: HistoryWorld) -> Result<(), CampaignError>` (`:198-205`).
  - `pub fn state(&self) -> &CampaignState` (`:208-210`).
  - `pub fn area(&self, area: Option<Ulid>) -> Option<&HistoryWorld>` (`:213-215`).
  - `pub fn area_mut<R>(&mut self, area: Option<Ulid>, change: impl FnOnce(&mut HistoryWorld) -> R) -> Option<R>` (`:221-238`).
  - `pub fn areas(&self) -> impl Iterator<Item = &HistoryWorld> + '_` (`:241-243`).
  - `pub fn apply_operation(&mut self, area: Option<Ulid>, registry: &OperationRegistry, operation: &Operation) -> Result<CampaignApplied, OperationRefusal>` (`:252-272`).
- `pub enum CampaignError` (`campaign.rs:141-152`): `NoArea` (`:144`), `AreaOrder` (`:146`), `DuplicateArea { area: Option<Ulid> }` (`:148-151`); `Display` (`:154-163`), `std::error::Error` (`:165`).
- `pub enum CampaignApplied` (`campaign.rs:311-316`): `Area(Applied)` (`:313`), `Travel(EntityId)` (`:315`).
- `impl Serialize for Campaign` (`campaign.rs:344-352`) and `impl<'de> Deserialize<'de> for Campaign` (`:354-359`) — wire shape `CampaignOut`/`CampaignIn` (`:318-342`; `state` omitted when empty via `no_state` `:328-331`).
- `pub fn campaign_hash(campaign: &Campaign) -> [u8; 32]` (`campaign.rs:368-392`).

Crate-private in the same file (not public): `store_differs` (`campaign.rs:73-93`), `CAMPAIGN_UNKNOWN_AREA` (`:18`), `ascending_variables` (`:98-127`). No campaign-level quest API exists in `crates/crpg-sim/src/campaign.rs` or `crates/crpg-sim/src/campaign/` at this base: search `grep -rnw "quest\|quest_state\|quests\|set_quest_state" crates/crpg-sim/src/campaign.rs crates/crpg-sim/src/campaign` returned no matches.

## 10. Callers and guards

Crates with a `crpg-server` manifest edge: `crates/crpg-server/Cargo.toml`, `crates/crpg-godot/Cargo.toml:21`, `crates/crpg-testkit/Cargo.toml:34`. `crpg-cli` and `crpg-game` have no edge.

Code that constructs a `Host`:

- Production in `crpg-server`: `Host::restore` at `checkpoint.rs:215` (called by `load_checkpoint` `:176` and `load_checkpoint_from_reader` `:230`, reached from `save::decode_host_save` `save.rs:262` and `save::load_host_file` `save.rs:300`); binary start calls `load_host_file` at `main.rs:763`. `Host::new` (`host.rs:1112`) and `Host::from_history` (`host.rs:1119`) are public constructors with no production call inside `crpg-server`; in-crate constructors in `quic.rs` tests (`:2998`, `:3260`, `:3407`, `:3597`, `:3828`) and `run.rs` tests (`:1114`) are inside the test modules (`quic.rs:2950`, `run.rs:965`).
- Production in `crpg-godot`: `Host::from_history` at `crates/crpg-godot/src/core/mod.rs:628` and `:740`; tests at `crates/crpg-godot/src/core/authority/tests.rs:68` (`from_history`) and `:233` (`Host::new`).
- `crpg-testkit` tests: `Host::from_history` at `tests/support/headless.rs:307` (also used by `tests/host_malicious.rs` through `headless::start`), `tests/host_movement.rs:332`.
- `crpg-server` tests: fixture helpers `tests/support/mod.rs:139` (returns `HistoryWorld`), `tests/support/quic_host_rig.rs:535` (`Host::from_history`), plus direct `Host::from_history`/`Host::new` calls listed by `grep -rn "Host::from_history\|Host::new" crates/crpg-server/tests` in `host_ai.rs:299,1089`, `host_ai_contract.rs:264,1039`, `host_approach_rt.rs:301`, `host_approach_tb.rs:307`, `host_capture.rs:461,1943,2454,2458,2469`, `host_engage.rs:118`, `host_lane1.rs:219`, `host_legal.rs:126,215,231,...`, `host_nav.rs:204`, `host_ops.rs:149,457,627,855`, `host_pages.rs:99,951`, `host_pages_contract.rs:93,1031,1036,1417,1459,1584`, `host_pause.rs`, `host_reconnect.rs:200`, `host_reconnect_contract.rs:174`, `host_records.rs`, `host_script_state.rs:195,260,289`, `host_transfer.rs:610`, `audit_gaps.rs:87,126`, `dedicated_smoke.rs:696`, `server_binary.rs:137`, `run_dedicated.rs:68`, and host unit groups `src/host/tests/g01_session_defence.rs:53`, `g02_read_api.rs:41`, `g03_host_records.rs:32`, `g11_move_gaps.rs:39`, `g13_plan_v4_survivors.rs:99`, `g18_move_round_survivors.rs:23`, `g20_accepted_evidence.rs:73`, `g21_operation_entry.rs:151`, `g22_operation_entry_contract.rs:135`, `g24_intent_vocabulary_contract.rs:425`.

Code that reads a host's history:

- Internal: `Host::history()` (`host.rs:1276-1278`) is `pub(crate)` and its only callers are `checkpoint.rs:151` and `:161` (search `grep -rn "\.history()" crates` found only these). All other in-crate reads are via the private field `self.history` (grep output in §3/§4).
- External crates read only public methods: `authority_hash` (tests listed in §6), `quest_state`/`quest_count` (tests in §7; `main.rs:768`), `save_checkpoint`, `server_tick`.

Source-walk and structural guards:

- `crates/crpg-server/tests/run_source_rules.rs`: walks every `.rs` under `src/` (`:58-91`, `:152-179`), requires the eleven legacy files plus `lib.rs`, `host/ai.rs`, `host/pages.rs` (`:184-207`), requires `host.rs` to end with `#[cfg(test)] mod tests;` (`:211-245`), requires all host child files present (`:249-285`), and rejects any glob `use` in production `host/` children (`:287-375`).
- `crates/crpg-server/src/host/tests/g21_operation_entry.rs:590-640`: scans 34 server production files; asserts no `.perform_action(` and that only `host/operation.rs` contains `.apply_operation(`.
- `crates/crpg-server/tests/host_pages.rs:1315-1335` and `host_pages_contract.rs:1907-1930`: scan `src/host/pages.rs` (comments stripped); assert it contains `run_script` and names none of `Instant`, `SystemTime`, `thread::`, `sleep`, `recv_timeout`, `UdpSocket`, `TcpListener`, `HashMap`, `HashSet`.
- `crates/crpg-server/tests/run_loop.rs:1027-1050`: scans `src/run.rs` for the same tokens plus `.recv()`, `.send(`, `crpg_ai`.
- `crates/crpg-sim/tests/scope_guard.rs`: source guard over `src/` struct declarations and the A2.6 destructures (`CampaignState` in `campaign.rs`, `World` in `world.rs`) requiring no wildcard and every field named. `crates/crpg-sim/tests/source_walk.rs` and `crates/crpg-sim/tests/support/source_walk.rs` guard history/combat production imports.
- `crates/crpg-godot/tests/source_rules.rs:102`, `source_rules_v4.rs:43`, `source_rules_smooth.rs:44`: ban `crpg_server` in lower core files and require it in `authority` (`source_rules.rs:155`, `source_rules_smooth.rs:62`, `source_rules_v4.rs:51`).
- `crates/crpg-server/src/host/tests/g23_intent_vocabulary.rs`, `g24_intent_vocabulary_contract.rs`: exhaustive `Intent` vocabulary / no-wildcard pins.

`Debug` pins:

- `crates/crpg-server/tests/host_reconnect.rs:630-632`: `let debug = format!("{:?}", rig.host); assert!(debug.contains("ResumeProof(<redacted>)")); assert!(!debug.contains("165, 165"));` — `Host` derives `Debug` (`host.rs:1055`), so every field's `Debug` is in that string. No other `Debug` assertion on `Host` found (`grep -rn "format!(\"{:?}\", .*host\|Debug.*Host" crates`).

Goldens/fixtures a change here would trip:

- `crates/crpg-server/tests/fixtures/three_combatants.json` (loaded through `HistoryWorld` serde; pin note at `tests/support/quic_host_rig.rs:504` is a server-certificate pin, not the fixture).
- `crates/crpg-server/tests/host_records.rs` / `host_records_contract.rs` byte-shape pins (§5), `host_save.rs` header-layout pins, `host_pages.rs`/`host_pages_contract.rs` checkpoint-byte and replay pins.
- Sim goldens under `crates/crpg-sim/tests/goldens/` (`history_v1`, `history_v2`, `history_v3`, `movement_v1`, `surface_v1` per target) and the `crpg-testkit` target goldens under `crates/crpg-testkit/goldens/` (checked by `crates/crpg-testkit/tests/replay_golden.rs:20-35`, `combat_replay.rs`, `harness.rs`).

## 11. Risks

- Concrete `HistoryWorld` field rather than `Campaign`: `crates/crpg-server/src/host.rs:1058`; ADR asks one `Campaign` where one `HistoryWorld` is held (`docs/adr/0039-crpg-range-and-scope.md:829-831`).
- Constructor/restore signatures take `HistoryWorld` directly: `crates/crpg-server/src/host.rs:1112-1128`, `:1168-1175`.
- Checkpoint shape stores `history: &HistoryWorld` with no campaign section: `crates/crpg-server/src/checkpoint.rs:112`, `:124`, `:151`, `:161`.
- `authority_hash` is `history_hash` only; `campaign_hash` is unused in server/godot: `crates/crpg-server/src/host.rs:1220-1222`, `crates/crpg-sim/src/campaign.rs:368`.
- Quest reads still go through `World`: `crates/crpg-server/src/host.rs:1255`, `:1261`; no campaign quest API at base (`crates/crpg-sim/src/campaign.rs`, search found no `quest` symbols).
- `Host::quest_count` is used by the dedicated binary's stopgap guard: `crates/crpg-server/src/main.rs:768-775` (guard removed by F0l per `docs/adr/0039-crpg-range-and-scope.md:1791`, `:1811`).
- Page pass calls `HistoryWorld::run_script` with a `&mut World` closure only: `crates/crpg-server/src/host/pages.rs:98-100`, `crates/crpg-sim/src/history/world.rs:308-312`; `Campaign::area_mut`'s A2.6 script-site destructure waits for F0c-2a (`crates/crpg-sim/src/campaign.rs:226-229`).
- Page pass runs in only two operation tails; a new commit path reaches no pass: `crates/crpg-server/src/host/ops.rs:226`, `crates/crpg-server/src/host/accept.rs:65`.
- Capture validation requires contiguous history ranges covering `(acknowledged, last]`, so any journaled change must have a capture/host record: `crates/crpg-server/src/checkpoint.rs:250-306`.
- Post-commit failures are not rolled back: `crates/crpg-server/src/host/accept.rs:32-35`, `crates/crpg-server/src/host/ops.rs:304-309`; `bind_nav_mesh` commits `bind_nav` before its per-mover `place` loop (`crates/crpg-server/src/host/movement.rs:33-52`).
- `Host::new` wraps an unbound `HistoryWorld` (area `None`), which `Campaign::new` keys under `None`: `crates/crpg-server/src/host.rs:1112-1113`, `crates/crpg-sim/src/campaign.rs:169-175`.
- `save` header is a frozen 4-byte version prefix and `HOST_SAVE_VERSION = 1` is pinned: `crates/crpg-server/src/save.rs:17-20`, `:43`, `crates/crpg-server/tests/host_save.rs:1347`.
- Checkpoint versions 1/2 and their byte shapes are pinned: `crates/crpg-server/src/checkpoint.rs:54-56`, `crates/crpg-server/tests/host_records.rs:487-488`, `crates/crpg-server/tests/host_records_contract.rs:438-439`.
- `server_tick` must equal `history.world().tick()` on load: `crates/crpg-server/src/checkpoint.rs:208-210`.
- `Host` derives `Debug` and a reconnect test reads the whole `Debug` string: `crates/crpg-server/src/host.rs:1055`, `crates/crpg-server/tests/host_reconnect.rs:630-632`.
- `run_script` refuses any non-script change; a page operation cannot ride it unchanged: `crates/crpg-sim/src/history/world.rs:308-350`; `PAGES_CALL_OPERATIONS` is `false`: `crates/crpg-script/src/pages.rs:32`.
- `apply_operation` is called only from `host/operation.rs` and `.perform_action(` is banned in production by a source test: `crates/crpg-server/src/host/tests/g21_operation_entry.rs:590-640`.
- No stored server save/checkpoint golden exists; sim/testkit goldens pin `HistoryWorld` bytes/hashes: `crates/crpg-sim/tests/goldens/`, `crates/crpg-testkit/goldens/`, `crates/crpg-testkit/tests/replay_golden.rs:20-35`.
- `host/pages.rs` and `run.rs` have fenced-token source tests: `crates/crpg-server/tests/host_pages.rs:1315-1335`, `crates/crpg-server/tests/run_source_rules.rs:211-329`.

## Agent log

- 2026-12-25 (UTC) · deepseek-v4.1-flash + T200-facts · Wrote the F0f host-campaign fact pack from the base commit's source and ADR-0039, citing every cell.
