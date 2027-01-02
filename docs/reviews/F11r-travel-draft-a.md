# F11r travel draft A: the first playable travel contract

Draft only; not approved. Written at base `9ebce719` (2027-01-02), assuming T200a/T200b and the sibling T204r rest slice (`task/T204r-contract`) are built. Line numbers are at this base; where a fact is T200's, it is cited from `tasks/T200.md`. Nothing was run.

## Readings

1. **F11's listed needs** (`docs/adr/0039-crpg-range-and-scope.md:1836`: F4, T068, F0c-2d).
   - **F4 (run-time variables): not needed.** `area.travel` takes one parameter `to` (builtins.rs:199–208; registry.rs:64,73); `Campaign::travel` checks the held map and reads `CampaignState { variables: _ }` (campaign.rs:411–417); `apply_travel` commits one `Operation` then `preflight` + `transfer_history_entity` (history/apply.rs:232–260). No rule or predicate reads a variable on this path. F4 is for variable-gated travel.
   - **T068 (play from the editor): not needed.** The demo opens through `apps/client` scenes and `crpg-godot` (Walk.gd:1–17), not an editor.
   - **F0c-2d (quest storage move): not needed for the travel, but its absence shows once two areas exist.** `Campaign::quests`/`quest_state` refuse `SeveralAreas` with more than one area (campaign.rs:283–291,356–360), which T200c maps to a `HELD` panic (tasks/T200.md:222–226). Reading 5 and A-5 answer without it.
   - **No `crpg-sim` edit needed.** `Campaign::insert_area` (campaign.rs:237), `travel` (campaign.rs:402), `apply_travel` (history/apply.rs:232) and `transfer_history_entity` (area.rs:224) exist; no host calls them (`rg -n 'insert_area|\.travel\(' crates/crpg-server/src crates/crpg-godot/src` matched nothing). No unload/remove exists (`rg -n 'remove_area|unload_area' crates/crpg-sim/src` empty).
   - Assumed landed first: T200a/b (host holds `Campaign`, `held`, `with_area`, `area_key`), T204r1/r2 (v5 session + `Operation`), T204r4 (`with_fight_release`), T204r6 (`open_v5_walk`, `Rest.tscn`).

2. **What the sim does today.** `area.travel` is `Entry::Travel`, `TargetRule::Forbidden`, required `to: ObjectRef` (builtins.rs:199–208; registry.rs:64,73). `apply_operation` dispatches to `travel` (campaign.rs:371–396): destination must be held (`area.unknown_destination`) and another area (`area.same_area`) (campaign.rs:406–417); `HistoryWorld::apply_travel` commits `HistoryEvent::Operation{id:"area.travel", actor, target:None, call}` in the source journal, runs `transfer_history_entity`, and publishes both wrappers only on success (history/apply.rs:232–260). Source gets `Despawned`, destination `Spawned` (meta, transform, creature, mover without route) (area.rs:224–269); result is the new destination `EntityId` (campaign.rs:436–440). Preflight order: unbound, same area, absent, combatant, scheduled, invalid transform, placement in use, script state (area.rs:117–160), rules in builtins.rs:169–195. Each wrapper has its own journal; no cross-area sequence (area.rs:224–227). Authority hash is `campaign_hash` over state and every area wrapper (campaign.rs:675–690).

3. **T200's single-area assumption.** `held()` = first area, `area_key()` = its key, `with_area` mutates it (tasks/T200.md:124–129,283–290). Everything assuming it: `host.rs` (field, constructors, `area()`, `restore`, hash); `host/{accept,admission,ai,approach,bindings,bootstrap,lane1,movement,operation,ops,pacing,pages,read,reconnect,replication}.rs` (every `self.history` site at base, e.g. pacing.rs:128,213,244; ops.rs:41,111; pages.rs:53,93; movement.rs:28–66; read.rs:20–126; replication.rs:82,201,301,469,603); `host_v3.rs:278–474`; `host_v4.rs`; `checkpoint.rs` (one `history`); `bootstrap.rs` (`prepare` one area 134–165, `install` one mesh 417–449, `derive_seats` 183–230); `movement.rs` (`nav: Option<HostNav>`, host.rs:1104); `Campaign::quests`; `authority_hash` already covers all areas. F11 replaces host-level one-area accessors with per-session area plus a home area; `held`/`with_area` remain only where the home area is meant (startup/attach), never in peer-scoped paths.

4. **Where a second area's World comes from.** Server bootstrap has `GameDefinition` (`campaign()` definition.rs:145, `area_bounds()` :194) and `Host::start` builds the entry `HistoryWorld::new_in_area` (bootstrap.rs:282–340; history/world.rs:46). The Godot embedding does not use `GameDefinition`: it loads `LoadedCampaign` and builds its own world (core/mod.rs:899–990, `HistoryWorld::new(seed)` :957). So the server owns a host method to install an authored area + exits; each front end supplies worlds built from its loaded data. A new area starts empty (`new_in_area(seed, area)`); the traveller is spawned by the transfer (area.rs:224–269); no authored placement is materialised in B by this slice (Part D gives B no placements).

5. **What runs in an area with no player.** Chosen: **nothing — it is frozen.** `Host::advance` ticks only occupied areas (at least one bound session), ascending area key; pages, AI (`host/ai.rs`), approach, lane-1 and timers run only there. `server_tick` advances once per `advance`; a frozen area's `World` tick and journal stay still. Simplest honest answer for one client and deterministic without a scheduler. `Host::tick` (ops.rs:31) becomes per occupied area; one-area tests unchanged.

6. **Client delivery, no new wire byte.** Travel sends the peer a fresh snapshot through the existing `0x82` transfer under the **same epoch**: `stage_snapshot` (replication.rs:44–143) with `CancelReason::Superseded` (protocol_transfer.rs:183–203); `SnapshotCause` is private (host.rs:741–757) so a private `Travel` cause maps to `Superseded`. Clients already apply `ReplicaUpdateV4/V5::Snapshot` (client_v4.rs:394–402; replica_v4.rs:133–140; replica_v3.rs:185–235), clearing positions and keeping the epoch. NetIds continue from `session.next_net` (host.rs:802 `install_map`, bindings.rs:125–140), so `ReusedEntityId` (replica_v3.rs:202–208) cannot fire. No area id is on the v5 wire (HostFacts has rights/auto-pause/timer only, protocol_v3.rs:267–280); the client knows its own destination, and the bridge reads the session area read-only for drawing (Open question 5).

7. **Second seat left behind.** A session is fixed to its bind area. A seat in A not controlling the traveller keeps epoch, map and area; it gets normal deltas for the source `Operation` and `Despawned`, and its traveller row disappears via existing despawn projection (peer_view.rs:44–108). A stays occupied and keeps ticking.

8. **Refusals and leaks.** Order as v5 `Operation` (T204r2 Reading 5): registry (1/2), forbidden target (5), authority (6), steps 4–7 (7/8/9). Hidden, uncontrolled and absent actors all give code 6 with equal bytes (T204r2 V-4). A destination not held and one authored but not an exit of the source both give the same rule `area.unknown_destination`, so existence cannot be probed. During any active encounter in the source area, travel is refused `area.in_combat` before the sim, so combatant and non-combatant get the same refusal.

9. **Demo and data.** New campaign `campaigns/demo/travel/` beside the existing ones (copy of `walk`, which has no encounter; Walk.gd:1–17), so no existing campaign, lock, golden or digest moves (`runnable.rs:1379–1380` and `crpg-testkit/tests/game_definition.rs:20–21` list campaigns explicitly). Area data has `bounds` and `neighbours` only (document.rs:111–133; `Bounds` types.rs:290). **No blocked cells exist**: `rg -n 'blocked' crates/crpg-data crates/crpg-game crates/crpg-godot apps/client` has no data/client match; the client draws bounds only.

10. **One-party, one-traveller limit.** One `area.travel` moves exactly its actor; no group follow, no unload/reload, no time cost. P3 has one player seat plus the existing NPC seat; only the player's first controlled actor travels. Full F11 keeps party travel, page/trigger travel, variable-gated exits, unload/reload, editor play, quest storage move, obstacles, world map/time (F17).

## Parts

One part = one crate (or the data package) and one worker run. S = touches a schema, save, hash, capture or golden.

| Part | Crate / area | Scope | S | Depends on |
|---|---|---|---|---|
| P1 | `crpg-server` | multi-area host: session area, area worlds/nav, frozen empty areas, quest read, checkpoint v4, capture area fields (A-1..A-8) | **S** | T200a/b, T204r2 |
| P2 | `crpg-server` | travel through the entry: new id, re-key, fresh snapshot, refusals, capture across travel, hash/save (T-1..T-9) | **S** | P1, T204r4 |
| P3 | `crpg-godot` + `apps/client` | bridge `travel`, area/bounds reads, `controlled` refresh, `Travel.tscn`/`Travel.gd`, test (G-1..G-5) | no | P2, T204r6, D |
| P4 | `campaigns/demo/travel`, crpg-data test | second demo campaign with two areas, no existing asset moves (D-1..D-2) | no | — |

Order: P4 and P1 start together (different files); P2 after P1; P3 last. P1/P2 are sequential in `crpg-server`; P4 may finish anytime before P3's Godot test. Docs signed in each commit.

## Interface (Rust)

```rust
// crates/crpg-server/src/host.rs
pub struct Host {
    campaign: crpg_sim::Campaign,
    home: Ulid,                       // entry area (A3.4); restored single-area host's area
    exits: BTreeMap<Ulid, Vec<Ulid>>, // authored Area.neighbours; host state, never saved
    nav: BTreeMap<Ulid, HostNav>,     // one mesh per area; bind_area_bounds keeps binding home
    // every other field unchanged
}
struct Session { area: Option<Ulid>, /* set at bind to home; moved by travel; rest unchanged */ }
impl Host {
    /// One authored area (bootstrap start/attach and the Godot bridge).
    /// Refuses closed, duplicate key or unbound world with HostError::Invariant.
    /// Zero events, no publication.
    pub fn add_area(&mut self, area: HistoryWorld, exits: Vec<Ulid>) -> Result<(), HostError>;
    /// Read-only presentation query: the session's area (P3, G-4).
    pub fn session_area(&self, peer: PeerHandle) -> Result<Option<Ulid>, HostError>;
    pub fn area_keys(&self) -> Vec<Ulid>;
}
enum Accepted { /* existing */ Travel { actor: EntityId, destination: Ulid, new_actor: EntityId } }
const NO_EXIT_RULE: &str = "area.unknown_destination"; // reused for no-exit too
const IN_COMBAT_RULE: &str = "area.in_combat";

// crates/crpg-server/src/checkpoint.rs
pub const CHECKPOINT_VERSION_AREAS: u32 = 4; // written only when campaign holds >1 area

// crates/crpg-server/src/capture.rs (new fields omitted when None: one-area bytes unchanged)
pub struct CapturedRecord { /* existing */ pub area: Option<Ulid>, pub destination: Option<CapturedTravel> }
pub struct CapturedTravel { pub area: Ulid, pub history_start: u64, pub history_end: u64, pub events: Vec<HistoryEnvelope> }
pub struct HostRecord { /* existing */ pub area: Option<Ulid> }
```

```text
# crates/crpg-godot/src/shell.rs (GDScript, P3)
open_v5_walk(...) -> int            # from T204r6, unchanged; now loads all authored areas
travel(destination: String) -> int  # BadArgument on bad/unknown text; else sends one v5 Operation
area_id() -> String                 # current session area, "" before open
exits() -> PackedStringArray        # authored neighbours of the current area
area_bounds() -> PackedInt64Array   # [min x,y,z, max x,y,z] raw Fx16_16, from Area.bounds
```

`Campaign::apply_operation` and its `Travel(EntityId)` result do not change.

## Behaviour

### P1 — multi-area host (`crpg-server`, S)

- **A-1 Area worlds.** `Host::start` (bootstrap.rs:282) calls `add_area` for every area with bounds in the definition, ascending key; `home` is `definition.entry().area` (definition.rs:42); the entry world is built as today (opening encounter, creature records, acknowledged journal) and other areas are `HistoryWorld::new_in_area(seed, area)` with their `Area.neighbours` as exits. `Host::attach` adds any definition area missing from a restored campaign the same way. `add_area` refuses a duplicate key or unbound world and changes no journal.
- **A-2 Session area.** Every session has `area: Option<Ulid>` set to `home` at bind (bindings.rs:31–100). Peer-scoped reads/writes resolve the world by that area: `read.rs` (`legal_intents`, `legal_orders`, `replica_id`), `host_v3.rs` `read_world`/`key_of`, replication snapshots/pages/projections, movement, approach, admission, accept, `grants.rs` lookup. `Host::area()` returns `home`.
- **A-3 Per-area navigation.** `nav` holds one `HostNav` per area; bounds are baked at start/attach for every area; `host_route`/`plan_route` use the actor's session area mesh; a failed bake refuses start/attach with existing `MissingBounds`/`NavBake`. `bind_area_bounds` still binds `home` (existing one-area tests and Godot embedding unchanged).
- **A-4 Frozen empty areas.** `Host::tick` and `Host::advance` (pacing.rs:99–145) process each occupied area ascending: lane-1, approach, timer, tick, pages, AI, engagement, publications. An area with no session is byte-identical before/after any number of advances (journal, world, ticks). `server_tick` increments once per advance.
- **A-5 Quest reads.** `Host::quest_state`/`quest_count` (host.rs:1272–1281) read `home`'s `World.quest_state`/`quests` directly; no `Campaign::quests` call, so a two-area host never panics on `SeveralAreas`. One-area answers unchanged.
- **A-6 Checkpoint v4.** Encoding (checkpoint.rs:131–172, as T200b amends): a one-area Campaign saves today's v1/v2/v3 bytes. More than one area writes version 4 with fields `version, incarnation, protocol, server_tick, campaign, captured, host_records, capture_acknowledged`, `campaign` the `Campaign` JSON (`{state, areas}` ascending, campaign.rs:637–671). Reading accepts 1–4; v4 requires `campaign`, refuses `history` as unknown, and refuses empty `areas` (`Malformed`); `PendingIngress`/`TooLarge` order and every v1–v3 rule/diagnostic unchanged. `Host::restore` gets the restored `Campaign`; existing gate and checks run on every area's tick.
- **A-7 Capture area tags.** `CapturedRecord`/`HostRecord` carry `area` when the host holds more than one area; `None` serializes nothing, so every existing capture/checkpoint byte is unchanged. Ranges belong to that area's journal.
- **A-8 Hash and save/load.** `authority_hash()` stays `campaign_hash(&campaign)` (every area); a v4 save/load round-trips campaign, captures, records and hash; one-area saves load and re-save unchanged.

### P2 — travel on the host (`crpg-server`, S)

- **T-1 Entry.** `enter_operation` (operation.rs:48–84) maps `Ok(CampaignApplied::Travel(id))` to `Accepted::Travel { actor, destination, new_actor }` instead of panicking; the peer commit runs through `commit_accepted` as today, so the source journal holds `Operation{id:"area.travel"}` then `Despawned` and the destination journal holds `Spawned` (history/apply.rs:232–260).
- **T-2 Same-commit re-key.** Before any frame of this step is published, for every session bound to the source area whose control contains `actor`: control entry becomes `new_actor`; the matching disclosure grant (`grants.entities`, grants.rs:83) and fact grant (`facts.entities`) entries are re-keyed with the same flags; `session.area` becomes the destination; the map is rebuilt from the destination world with NetIds continuing from `session.next_net`; reverse map, interest and fact views are rebuilt for the destination. Other sessions are not re-keyed.
- **T-3 Fresh snapshot.** Each re-keyed session is staged a fresh snapshot via `stage_snapshot` under its existing epoch (same epoch, new transfer id, `Cancel(Superseded)` if one was in flight; no new wire value); its unacknowledged log is replaced as that function does. The cached v5 answer for the travel frame survives; the wire step re-queues the cached `OperationResult` after the snapshot (T204r2 V-8 path), so the client sees snapshot then result.
- **T-4 Left-behind seat.** A source-area session not controlling `actor` keeps area, epoch and map; it receives the source delta (`Operation`, `Despawned`) normally and its replica removes the traveller row.
- **T-5 Pages and AI.** No page pass, AI decision, approach or timer runs in an area left with no session; the destination becomes occupied and its pages/AI start the next `advance`. Pages remain the one bound interpreter and host registry; each pass runs on the occupied area's world and stages campaign state (T200c).
- **T-6 Refusals.** In order: a target on `area.travel` -> code 5; missing/wrong `to` -> code 3; unknown id -> 1/2; actor hidden/uncontrolled/absent -> code 6, equal bytes; then host checks before the sim: active encounter in the source -> `Precondition(Rule("area.in_combat"))`; destination not held or not in the source's exits -> `Precondition(Rule("area.unknown_destination"))`; same area -> `Precondition(Rule("area.same_area"))`; then sim preflight rules (area.rs:117–160, builtins.rs:169–195). A refusal leaves campaign, both journals, captures, session area/control/grants/map and delivered frames unchanged.
- **T-7 No leak through refusals.** Hidden and unauthored destinations give identical status bytes; hidden and visible uncontrolled actors give identical bytes; changing an uncontrolled creature between two refused calls moves no byte.
- **T-8 Capture across travel.** The accepted travel writes one `CapturedRecord` with `area` = source, range covering `Operation` and `Despawned`, and `destination` = `{area: dest, range, events: [Spawned]}`; later records carry their journal's `area`. Reads/acks and v4 checkpoints keep it.
- **T-9 Replay, hash, save.** Two hosts with the same seed and travel input produce equal area journals, captures and `authority_hash` (different from the no-travel control because both worlds changed). A v4 checkpoint after travel loads with equal campaign, hash and captures and re-saves equal apart from the incarnation. No journal-to-world replay entry point exists (`rg -n 'fn replay' crates/crpg-sim/src/history*` empty); "replay of a travel" is this two-journal determinism (Open question 7).

### P3 — bridge and demo scene (`crpg-godot`, apps/client)

- **G-1 Load all areas.** `open_v5_walk` (T204r6 G-1) builds the entry world as today plus `HistoryWorld::new_in_area` for every other authored area, then calls `Host::add_area` for each with its `Area.neighbours` as exits, before binding the player. One-area campaigns (every existing demo) produce the same host bytes.
- **G-2 Travel request.** `travel(dest)` returns `BadArgument` for empty/unknown text, else sends one v5 `Operation{id:"area.travel", args:{"to": ObjectRef(dest)}}` over the link; it changes no local state and never applies travel itself.
- **G-3 Client state after the answer.** The existing v5 receiver applies the fresh snapshot (same epoch); the view rebuilds. `controlled()` is recomputed from the view's placement texts against the player's authored placement ids (no authority read); positions reset to snapshot rows. A refusal leaves view and `controlled()` unchanged and returns the status code.
- **G-4 Drawing from data.** `area_id()` reads the session area from `Host` read-only for presentation (`Host::session_area`); `exits()`/`area_bounds()` come from the bridge's `LoadedCampaign` (`Area.bounds`, `Area.neighbours`, document.rs:111–133), never authoritative state. `Travel.gd` sizes/centres floor and camera from `area_bounds()` when `area_id()` changes. No blocked-cell data exists; none drawn.
- **G-5 Scene.** `apps/client/scenes/Travel.tscn`, `apps/client/scripts/Travel.gd` copy `Walk.tscn`/`Walk.gd` over `campaigns/demo/travel`; a Travel button sends `travel(exits()[0])`; the label shows result code and area name. `Adventure.*`, `Walk.*`, `Rest.*` unchanged.

### P4 — second demo campaign (data)

- **D-1 Content.** `campaigns/demo/travel/` is a byte copy of `campaigns/demo/walk/` with: `campaign.json` `slug: travel-demo`, `name: fixture.travel-demo`; `worlds/world.json` `areas: [0D, 0R]`; new `areas/0R/area.json` (bounds equal to start's, `neighbours: [0D]`) and `areas/0R/placements.json` with no placements (`{"area":"…0R","placements":[]}`); start `neighbours: [0R]`; locale gains `fixture.travel-demo`, `fixture.area-start`, `fixture.area-second`. Existing campaigns' locks unchanged; the new campaign has its own lock per the loader.
- **D-2 Nothing moves.** `crpgc validate campaigns/demo/travel` exits 0 with no finding; `crates/crpg-data/tests/travel_demo.rs` loads it, finds two areas with bounds and both neighbours. No existing campaign, golden, digest or lock moves.

## Errors and limits

`OperationResult.status` is `OperationStatus::Refused { code: RefusalCode::X, reason }`
(protocol_v5.rs:133–174, 249–280; codec_v5.rs:461–482); reason is present only on
codes 7/8 (`may_carry_reason`).

| Value | Raised by |
|---|---|
| `Refused { Authority (6), None }` | actor not controlled, hidden or absent (T-6) |
| `Refused { Target (5), None }` | `area.travel` with a target |
| `Refused { Arguments (3), None }` | missing or non-ObjectRef `to` |
| `Refused { Precondition (7), Some("area.in_combat") }` | active encounter in the source area |
| `Refused { Precondition (7), Some("area.unknown_destination") }` | unknown, unheld or not-an-exit destination |
| `Refused { Precondition (7), Some("area.same_area") }` | destination is the actor's own area |
| sim preflight rules | `area.absent_entity`, `area.combat_participant`, `area.scheduled_entity`, `area.unbound_source`, `area.unbound_destination`, `area.invalid_transform`, `area.placement_in_use`, `area.script_state` |
| `HostError::Invariant` | `add_area` duplicate key or unbound world |
| `CheckpointError::{Malformed, AuthorityInvalid, UnsupportedVersion}` | v4 key rules (existing variants only) |
| `BridgeCode::BadArgument` | `travel` with empty/unknown destination text |

Limits: one actor per travel, no party follow; authored neighbours only; no unload/reload; no blocked cells; no time cost; no new wire byte; no page action on travel. Hidden facts never change a refusal: unknown and hidden destinations share one rule/status, hidden and uncontrolled actors share code 6.

## Tests

Unit, new `crates/crpg-server/src/host/tests/g57_travel.rs` (two-area fixture `TWO`: BASIC plus area `u(20)` with `D`'s bounds, `D.neighbours=[u(20)]`, `u(20).neighbours=[D]`; `S2 = Host::start(&TWO, 7, CFG, 0, MP)`):
- **`start_loads_every_authored_area`** (A-1): `area_keys() == vec![u(20), u(13)]`; both journals start empty; second `add_area` of `u(20)` → `Err(Invariant("area already held"))`.
- **`session_area_is_home_at_bind`** (A-2): bound v5 peer has `session_area(peer) == Some(u(13))`; `legal_intents`/`replica_id` unchanged on one-area `S`.
- **`second_area_has_its_own_nav`** (A-3): `u(20)` bounds `[0,131072,65536]..[131072,196608,131072]`; after travel a move in `u(20)` stays inside its bounds; `bind_area_bounds` still binds `home`.
- **`empty_area_is_frozen`** (A-4): `S2`, 10 `advance`s → `u(20)` world/tick/journal and its hash input equal before/after; moving the player to `u(20)` then 10 advances leaves `D` frozen.
- **`quest_reads_answer_on_two_areas`** (A-5): `quest_state(u(70)) == None`, `quest_count() == home World quests len` on `S2`; no panic.
- **`v4_checkpoint_round_trips_two_areas`** (A-6, A-8): after travel save starts `{"version":4,` with key order version, incarnation, protocol, server_tick, campaign, captured, host_records, capture_acknowledged and no `history`; load at incarnation 2 equals campaign and hash; one-area `S` still saves `{"version":1,` (or v2/v3).
- **`capture_area_is_absent_for_one_area`** (A-7): one-area capture JSON has no `"area"`/`"destination"`; two-area travel record has both.
- **`travel_refusals_change_nothing`** (T-6, T-7): on `S2` with a bound v5 peer, `snap` equal before/after each; `OperationResult.status` exact: target → `Refused { Target, None }`; missing `to` → `Refused { Arguments, None }`; `u(99)` and authored-but-not-exit `u(13)` (third area) → identical `Refused { Precondition, Some("area.unknown_destination") }`; uncontrolled creature → `Refused { Authority, None }` whose encoded frame bytes equal the hidden actor's; active fight → `Refused { Precondition, Some("area.in_combat") }`.
- **`travel_rekeys_control_and_grants`** (T-1, T-2): peer controlling `eid(1)` in `D`; travel to `u(20)`: `session_area == Some(u(20))`, old id gone from control, new id present, disclosure/fact grants name only the new id with equal flags, source journal `[Operation{area.travel}, Despawned]`, destination `[Spawned]`, `replica_id(peer, new_actor)` > every earlier NetId.
- **`travel_sends_one_fresh_snapshot_same_epoch`** (T-3): after travel frames are one `0x82` transfer then the cached `OperationResult` (Applied) for the travel seq; `epoch(peer)` unchanged; snapshot body has the new hero row and no source row.
- **`left_behind_seat_sees_despawn_only`** (T-4): second v5 peer in `D` controlling `eid(2)`: after peer1 travels, peer2's area stays `Some(u(13))`, epoch unchanged, no snapshot, deltas contain `Despawned` for the traveller only.
- **`pages_and_ai_skip_empty_area`** (T-5): pages due in `D` after the player leaves do not journal; pages due in `u(20)` run the next `advance`.
- **`capture_keeps_both_journals`** (T-8): record `area == D`, events `[Operation{id:"area.travel"}, Despawned(old)]`, `destination == {area:u(20), events:[Spawned(new)]}`; ranges match each journal.
- **`travel_hash_save_and_determinism`** (T-9): two `S2` hosts with the same input → equal `authority_hash`, journals, captures; differs from untravelled control; v4 save then `load_checkpoint` → equal campaign/hash/captures.

Integration, new `crates/crpg-server/tests/host_travel.rs`: **`v4_pin_moves_to_five`** (`[0,4,5,99]` becomes `[0,5,6,99]`; version 4 without `campaign` is `Malformed`), **`v4_load_save_bytes`** (round-trip apart from incarnation).

Godot Rust, new `crates/crpg-godot/src/core/authority/v4/tests/travel_v5.rs`:
- **`g1_open_loads_two_areas`** (G-1): open `campaigns/demo/travel` → `session_area == Some(0D)`; `campaigns/demo/walk` source bytes unchanged.
- **`g2_travel_request_bytes`** (G-2): `travel("…0R")` sends exact `codec_v5` `Operation` bytes; `travel("bad") == BadArgument` and sends nothing.
- **`g3_snapshot_moves_controlled`** (G-3): after the applied travel snapshot, controlled NetId is the new hero row, old NetId absent, epoch equal; a refused travel leaves view equal.
- **`g4_area_data_reads`** (G-4): `area_id()/exits()/area_bounds()` equal authored documents of the current area before and after travel.

GDScript, new `apps/client/tests/travel.gd` (`Godot4 --headless --path apps/client -s res://tests/travel.gd`, exit codes as `adventure.gd:8–9`): **`G5 travel_scene`** (G-5): open `Travel.tscn`, press Travel once → `area_id()` is `…0R`, controlled hero stands inside new bounds, label shows applied result; press again with no exit → stays.

Data, new `crates/crpg-data/tests/travel_demo.rs`: **`travel_demo_validates_and_links`** (D-1, D-2): load/validate `campaigns/demo/travel` clean, two areas, start neighbour `…0R`, second neighbour `…0D`, second placements empty; `walk` bytes unchanged.

Every Behaviour item has a test: A-1/`start_loads`, A-2/`session_area`, A-3/`second_area_nav`, A-4/`empty_area_frozen`, A-5/`quest_reads`, A-6/`v4_checkpoint`, A-7/`capture_area`, A-8/`travel_hash_save`, T-1/T-2/`travel_rekeys`, T-3/`fresh_snapshot`, T-4/`left_behind`, T-5/`pages_and_ai`, T-6/T-7/`travel_refusals`, T-8/`capture_both`, T-9/`travel_hash_save`, G-1..G-4 in Rust, G-5 in `travel.gd`, D-1/D-2 in `travel_demo.rs`.

## Existing tests that change

Only version pins and one source-scan list; no assertion is weakened. At this base
the supported versions are 1–2 and the unknown-version test value is 3; T200b
(tasks/T200.md:508–517) makes it 3–4 and value 4; this slice makes it 1–4 and
value 5 (so same assertions, only the literal moves):
- `crates/crpg-server/tests/host_records_contract.rs:1141` list
  `[0u32, 3, 4, 99]` → `[0u32, 5, 6, 99]`; :1186–1203 two `version: 3` pins → `5`.
- `crates/crpg-server/tests/host_capture.rs:2605`, `host_records.rs:891`,
  `host_save.rs:1183` `version: 3` → `5`; `host_save.rs:968` `[0, 3, u32::MAX]` →
  `[0, 5, u32::MAX]`; `host_save.rs:982` `version: 3` → `5`.
  Claim kept: an unknown version wins over every other fault; version 4 gets its
  own tests.
- `crates/crpg-server/src/host/tests/g21_operation_entry.rs:591–641` scanned array
  gains `("host/travel.rs", ..)` and `("host/areas.rs", ..)`; length is the
  post-T200a count plus new entries; both assertions stay.
- T200 one-area tests stay valid unchanged: BASIC has one area;
  `travel_is_refused_in_a_one_area_host` (T200b B3) still gets
  `area.unknown_destination`; `constructors_hold_one_area_with_empty_state`
  (T200a A2) still holds for `new`/`from_history`.
- `crates/crpg-server/AGENTS.md` trap "**One loaded area (T200)**" is replaced
  (docs, not a test).

## Owns

**P1 (`crpg-server`, S):** `crates/crpg-server/src/host.rs`, `crates/crpg-server/src/host/areas.rs` (new), `src/host/bootstrap.rs`, `src/host/bindings.rs`, `src/host/grants.rs`, `src/host/movement.rs`, `src/host/read.rs`, `src/host/replication.rs`, `src/host/peer_view.rs`, `src/host/accept.rs`, `src/host/admission.rs`, `src/host/pacing.rs`, `src/host/pages.rs`, `src/host/ai.rs`, `src/host/approach.rs`, `src/host/ops.rs`, `src/host/lane1.rs`, `src/host/reconnect.rs`, `src/host/operation.rs`, `src/host_v3.rs`, `src/host_v4.rs`, `src/capture.rs`, `src/checkpoint.rs`, `src/save.rs` (doc only), `src/host/tests/mod.rs`, `src/host/tests/g57_travel.rs` (new), `src/host/tests/g21_operation_entry.rs` (array), `tests/host_records_contract.rs`, `tests/host_records.rs`, `tests/host_capture.rs`, `tests/host_save.rs`, `tests/host_travel.rs` (new), `docs/architecture/crpg-server.md`, `crates/crpg-server/AGENTS.md`.

**P2 (`crpg-server`, S):** `src/host/travel.rs` (new), `src/host.rs`, `src/host/operation.rs`, `src/host/accept.rs`, `src/host/bindings.rs`, `src/host/replication.rs`, `src/host/grants.rs`, `src/capture.rs`, `src/host/tests/g57_travel.rs`, `tests/host_travel.rs`, `docs/architecture/crpg-server.md`, `crates/crpg-server/AGENTS.md`.

**P3 (`crpg-godot`, apps/client):** `crates/crpg-godot/src/shell.rs`, `crates/crpg-godot/src/core/mod.rs`, `crates/crpg-godot/src/core/authority.rs`, `crates/crpg-godot/src/core/client_v4.rs`, `crates/crpg-godot/src/core/authority/v4/tests/travel_v5.rs` (new), `apps/client/scenes/Travel.tscn` (new), `apps/client/scripts/Travel.gd` (new), `apps/client/tests/travel.gd` (new), `docs/architecture/crpg-godot.md`, `crates/crpg-godot/AGENTS.md`.

**P4 (data):** `campaigns/demo/travel/**` (new), `crates/crpg-data/tests/travel_demo.rs` (new).

## What must not change

Every byte of v1–v5 wire, `0x81`, `0x82`, `0x91`, `0xA1`; every existing campaign, golden, lock and digest; one-area capture/checkpoint bytes (v1/v2/v3, no `area` fields); every existing test expectation except the five version pins above; capture schema for one-area hosts; `crpg-contracts`, `rust-toolchain.toml`, `Cargo.toml`/`Cargo.lock`; no new dependency or `ALLOWED` edge; HashMap/HashSet and float bans; `unsafe` only in `crpg-godot`; only `crpg-godot` depends on Godot; no single-player shortcut (travel is a v5 `Operation`; the bridge only reads session area and authored data for drawing); sim `area.travel` semantics; `Adventure.*`, `Walk.*`, `Rest.*`; `crpg-net`, `crpg-script`, `crpg-sim`, `crpg-game`, `crpg-data` source.

## Out of scope

Full F11: F4 variables and variable-gated rules, page/trigger travel actions, unload/reload, T068 editor play, F0c-2d quest storage move, blocked cells/obstacles/nav meshes from data, travel time/clock (F17), party travel/followers, area-scoped AI beyond frozen worlds, simultaneous travellers. Also T203b–e offers/PreviewAnswer, QUIC v5, T205, saving a v5 session.

## Open questions for the architect

1. **Exit rule.** A: authored `Area.neighbours` is the exit list; unknown and not-an-exit share `area.unknown_destination` (pick — no leak, existing data). B: any held area is a destination (less data work, weaker no-exit refusal).
2. **Empty-area model.** A: freeze unoccupied areas, tick occupied ones ascending (pick — simplest deterministic). B: tick all areas every advance (pages/AI run everywhere, noisier determinism).
3. **Checkpoint v4 shape.** A: v4 replaces `history` with whole `Campaign` under `campaign` (pick — reuses `Campaign::restore`). B: v4 keeps v3 keys and adds an `areas` key beside `campaign` state.
4. **Capture travel evidence.** A: optional `area` on both record kinds plus `destination` on the command record (pick — one record, both journals). B: a second host record with `HostOp::Travel` (bigger enum/schema change).
5. **(User)** **In-process area read for drawing.** A: bridge reads the session's current area read-only for presentation, like T204r2's temporary option read (pick — no wire byte, temporary deviation removed by T205/F0m-3). B: put an area id on the wire (new wire byte, against the prefer-none rule).
6. **Quest reads before F0c-2d.** A: host quest reads answer the home area (pick — small, matches one-area answers, no panic). B: wait for F0c-2d before F11.
7. **Replay of a travel.** A: prove determinism by equal journals/captures/hashes from two runs and define replay as per-area journal application (pick). B: block on a sim replay API that does not exist today.
8. **Area seed.** A: reuse the host seed for every area's `new_in_area` (pick — no new sim API). B: derive a per-area seed from host seed + area.
9. **Result vs snapshot ordering.** A: stage the fresh snapshot, then re-queue the cached `OperationResult` (pick — client sees new area then the applied answer). B: keep the result before the snapshot by deferring snapshot staging to the next `advance`.

## Agent log
- 2027-01-02 (UTC) · opencode/deepseek-v4.1-flash-free + F11r-draft-a · Drafted the smallest playable travel contract from the D114 decisions, T200, T204r and the code at 9ebce719.
