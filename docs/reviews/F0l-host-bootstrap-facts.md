# F0l host bootstrap — fact pack

## 1. Header

- Base commit (`git rev-parse HEAD`): `19d65704d7262c0c5b0d2f66051964bc8eeccda9`.
- Date: 2026-12-25 (UTC).
- `wc -l` of every file under `crates/crpg-server/src/` and `crates/crpg-game/src/` (`find crates/crpg-server/src crates/crpg-game/src -type f | sort | xargs wc -l`):

```text
    395 crates/crpg-game/src/compile.rs
    232 crates/crpg-game/src/definition.rs
    233 crates/crpg-game/src/digest.rs
     32 crates/crpg-game/src/lib.rs
    402 crates/crpg-game/src/operations.rs
    201 crates/crpg-game/src/placed.rs
    102 crates/crpg-game/src/presentation.rs
     55 crates/crpg-game/src/relations.rs
    110 crates/crpg-game/src/seats.rs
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
  27823 total
```

## 2. What the ADR asks


### Row F0l


`docs/adr/0039-crpg-range-and-scope.md:1811-1811`
```text
1811: | F0l | **Host bootstrap** (A3.4, A3.5, A3.7, A3.9): `start` at `Campaign.entry` and `attach` (interpreter build, bounds and nav, preset, the operation registry); grants from the seat plan; the one AI driver moved in; the digest in a new save header form; the dedicated binary on a campaign directory, walked with A3.1's limits, with `serve` lifted into the library; F0x removed; `game_parity`. AT12c, AT15, AT16 (server half), AT23, AT24 (server half), AT30 | C, S | `crpg-server` | 15.1, 15.2 | F0e, F0j-2, F0k, F0r |
```

### Decisions


`docs/adr/0039-crpg-range-and-scope.md:1102-1145`
```text
1102: A3.4 **Start and attach.** `crpg-server` builds a host from a definition in
1103: two ways and no other:
1104: - `start`: a fresh host at the definition's entry (R3 F2). The host loads
1105:   `entry.area`, places the seat plan's members (A3.5) and uses
1106:   `entry.spawn`'s transform as the spawn point. Encounters start by their
1107:   `engage` triggers or a page. To keep today's opening, an encounter in the
1108:   entry area whose `engage` is absent starts at `start`; if there are
1109:   several, the first in document order starts, and validation warns
1110:   (`several_start_encounters`, F0q). "The first encounter in the campaign"
1111:   (`crpg-godot/src/core/authority.rs:691`) is retired. F0l's contract lists
1112:   any shipped campaign whose opening changes and any golden that moves
1113:   (H-golden);
1114: - `attach`: on a fresh or a restored host, binds the page interpreter, the
1115:   area bounds and nav, the settings preset (A3.7) and the operation
1116:   registry (A1.2).
1117: 
1118: `attach` is required after every restore: `Host::restore` leaves pages
1119: unbound (`host.rs:1100–1125`), and T168 assigned the rebind to the embedding
1120: (`tasks/T168.md:243–247`). A host whose definition has pages refuses
1121: operations until it is attached; it never drops pages silently.
1122: 
1123: **The interpreter** (F-13). `crpg_script::Interpreter` is not `Clone`
1124: (`interpreter.rs:285`) and `Host::bind_event_pages` takes it by value
1125: (`host.rs:1165–1169`). So the definition does not lend one interpreter:
1126: `attach` asks the definition for a fresh one, built by one `crpg-game`
1127: function from the compiled page set and the host's X3 extras. The build is
1128: deterministic and parses or validates no document; every fault it could
1129: raise was raised by `compile`. `bind_event_pages` keeps its signature. "No
1130: host compiles pages" means no host parses or validates content.
1131: 
1132: **The digest in the save** (F-14). The save identity header is a fixed
1133: layout (`crpg-server/src/save.rs:50–60`, `HOST_SAVE_FIXED_BYTES = 22`), so
1134: the digest is a header change: a new header form that carries the digest,
1135: with today's form still read. `attach` refuses a definition whose digest
1136: differs from the save's (R1 F2). A save with no digest (written before F0l)
1137: is accepted, reported once, and stamped with the attaching definition's
1138: digest on its next write (confirmed, D86 "A defaults").
1139: 
1140: Tests: AT15 (save, restore, attach and continue gives the same authority
1141: hash as an uninterrupted run; the same restore without `attach` refuses its
1142: first operation; `attach` with an edited authoritative document is refused,
1143: with an edited locale file accepted; a save with no digest attaches and is
1144: stamped). AT30: two campaigns differing only in `entry` start in different
1145: areas.
```

`docs/adr/0039-crpg-range-and-scope.md:1147-1182`
```text
1147: A3.5 **Seats from content** (F-02). The seat plan has a data source:
1148: - **Data.** F0p adds an optional `players` list to the campaign document,
1149:   additive at `crpg.campaign/1` (D32c): each entry is a player slot with a
1150:   slug id and the placement ids it controls. `validate` checks that each id
1151:   names a creature placement and that no placement is in two slots.
1152: - **Default when absent** (every campaign today): one slot controlling the
1153:   seat encounter's participants on the side of its first participant in
1154:   document order, which is the embedded host's default today
1155:   (`crpg-godot/src/core/mod.rs:995–1030`) without its display-text side
1156:   choice. Validation warns `implicit_seat_plan`. The seat encounter is the
1157:   entry area's start encounter (A3.4) or, when it has none because every
1158:   encounter there has `engage`, the first encounter in the entry area in
1159:   document order (NEW-3). So `campaigns/demo/adventure`, whose one
1160:   encounter has a proximity `engage`, keeps today's grants.
1161: - **No default** when the entry area has no encounter at all (a dialogue-led
1162:   campaign, 4.9): `players` is then required, and `crpg_data::validate`
1163:   refuses its absence as `missing_seat_plan` at `/players` of the campaign
1164:   document. Every shipped campaign has one area holding its encounter, so
1165:   none is refused; F0p's contract re-checks that list.
1166: - **Grants.** After `start`, the server derives the control, disclosure and
1167:   fact grants from the seat plan. No host reads hand-typed runtime
1168:   `EntityId` files (`crpg-server/src/main.rs:181–195`; R1 F3). The
1169:   dedicated binary takes a campaign directory, and either starts fresh or
1170:   loads a save and attaches.
1171: - **One precedence rule with the roster** (A2.1, GD4). The seat plan is the
1172:   authored *initial* party: at `start` the campaign roster is initialised
1173:   from it, keyed by placement id. From then on the roster is the only truth
1174:   for who is in the party; seats map slots to roster members, and the seat
1175:   plan is not read again. Until F10 adds the roster, the seat plan is read
1176:   at `start` and at `attach` and is the party.
1177: 
1178: Test (AT23): two seat plans over one campaign give two different grant
1179: sets; a campaign with no `players` gets today's grants, including one whose
1180: only entry-area encounter has `engage`; a campaign whose entry area has no
1181: encounter and no `players` is refused with `missing_seat_plan`; no host
1182: reads a runtime id file.
```

`docs/adr/0039-crpg-range-and-scope.md:1216-1229`
```text
1216: A3.7 **One AI driver and one settings rule.**
1217: - One server-side AI driver (the decision call, the pacer and the gate;
1218:   today `ServerAiHook` and `AiPacer` in
1219:   `crpg-godot/src/core/authority/v4.rs:119–239`) lives in `crpg-server`.
1220:   Both hostings install it with the same pacing rule.
1221: - The bridge's own NPC rule leaves `crpg-godot` (R1 F4).
1222: - The settings preset (`single_player` or `multiplayer`, `host.rs:513`,
1223:   `:524`) follows the host kind and the definition. `attach` re-applies it,
1224:   so a restore keeps it (R1 F5).
1225: - `crpgc play` stays a sim demo, and its docs say so (R1 F9).
1226: 
1227: Test (AT24): an embedded single-player host saved, restored and attached
1228: still has the `single_player` preset; the embedded and the dedicated
1229: hosting pace one real-time AI turn identically under one manual clock.
```

`docs/adr/0039-crpg-range-and-scope.md:1287-1301`
```text
1287: A3.9 **Host parity** (`game_parity`, R1 §4.3).
1288: - Fixture: one campaign with a death page, a quest and two factions,
1289:   compiled to one definition.
1290: - Host E runs on `LocalHost`, host D on `QuicHosting` over loopback. Each is
1291:   built through `start`, with the same injected manual clock, the same
1292:   seat plan and the same scripted command sequence.
1293: - Both end with the same `Host::authority_hash`, quest state and kept page
1294:   runs.
1295: - Controls that must fail: D restored without `attach`; D with a different
1296:   AI pacer in real time; a changed faction relation.
1297: - A `crpg-godot` test opens the embedding with the manual clock and compares
1298:   its hash with a stored value for the same fixture and seed. That value is
1299:   a per-target golden (ADR-0012: each target generates its own and they are
1300:   never compared across targets), reviewed as H-golden. The `crpg-godot`
1301:   half runs on the targets where that crate builds its tests (F-24).
```

### Acceptance rows


`docs/adr/0039-crpg-range-and-scope.md:1952-1952`
```text
1952: | AT12c | Host start refuses the AT12a and AT12b campaigns with the same codes | A3.8 | F0l |
```

`docs/adr/0039-crpg-range-and-scope.md:1955-1956`
```text
1955: | AT15 | Save, restore, attach and continue equals an uninterrupted run; without `attach` the first operation is refused; `attach` with an edited authoritative document is refused and with an edited locale accepted; a save with no digest attaches and is stamped | A3.4 | F0l |
1956: | AT16 | `game_parity`: embedded and dedicated hostings end with one authority hash, quest state and page runs; the three controls fail; the `crpg-godot` half matches its per-target golden (H-golden) | A3.9 | F0l, F0m-1 |
```

`docs/adr/0039-crpg-range-and-scope.md:1963-1964`
```text
1963: | AT23 | Two seat plans over one campaign give two different grant sets; no `players` gives today's grants, also when the only entry-area encounter has `engage`; no encounter in the entry area and no `players` is `missing_seat_plan`, while the same campaign with a `players` list validates and grants from it; no host reads a runtime id file | A3.5 | F0p, F0l |
1964: | AT24 | A single-player host saved, restored and attached keeps its preset; both hostings pace one real-time AI turn identically under one manual clock | A3.7 | F0l, F0m-2 |
```

`docs/adr/0039-crpg-range-and-scope.md:1970-1970`
```text
1970: | AT30 | Two campaigns differing only in `entry` start in different areas | A3.4 | F0l |
```

### Manager edits this contract implies


From `tasks/T183.md` (`Manager edits this contract implies (not made here)`):


`tasks/T183.md:1031-1057`
```text
1031: ## Manager edits this contract implies (not made here)
1032: - `tasks/BACKLOG.md`: **replace** the two existing rows `T183a` (`crpg-sim`)
1033:   and `T183b` (`crpg-ai`) (`tasks/BACKLOG.md:488–489`), whose split this
1034:   contract changes (its T183b is a `crpg-sim` part and the AI part is
1035:   T183c), with rows T183a, T183l, T183g, T183o, T183n, T183p, T183t (the six
1036:   marked "companion: one unit with T183a, same worker and session"), T183b
1037:   and T183f (each "only if Decision 1/2 is A"), T183c, T183d, e.g.
1038:   `| T183a | next | — | ADR-0039 F0r part a: Hostility, spec and definition carriage, opposed (crpg-sim; kind C, S) |`.
1039: - `crates/crpg-data/src/runnable.rs:307`: the `/relations` row's owner "F0r"
1040:   becomes "F0l", the row whose host first starts an encounter from the
1041:   definition (a `crpg-data` edit for that row, not F0r's).
1042:   2026-12-24 note: done by T211 (D94).
1043: - A new small `crpg-data` row for D91 Q2 A's duplicate-relation check, with
1044:   its own contract (code, pointer, snapshot). `tasks/T193.md:1015` names F0r
1045:   as that check's owner; Reading 15 moves it, so that manager-edit line
1046:   gains a dated note pointing to the new row.
1047:   2026-12-24 note: that row is T211 (D94), done on the batch; the T193.md note was added in S140.
1048: - F0l's contract: the AI driver takes `crpg_ai::Sides::of_encounter(world)`;
1049:   `ai_sides` and the operator file's `sides` go; encounters start from
1050:   `GameDefinition::spec_tables()` so relations arrive (if Decision 2 is B,
1051:   F0l also does T183f's fill).
1052: - If Decision 1 is A: a dated note on ADR-0029 Amendment 1 S-A4 that a fight
1053:   lasts while two living combatants stand on opposed sides (ADR-0039 A3.6,
1054:   T183b).
1055: - ADR-0039 A3.6's cites (`combat.rs:244–249`, `:339–347`) are
1056:   `crates/crpg-sim/src/combat/definition.rs:169–201` (already listed by
1057:   T193's manager edits).
```

From `tasks/T184.md`:


`tasks/T184.md:1485-1507`
```text
1485: ## Manager edits this contract implies (not made here)
1486: - `tasks/BACKLOG.md`: replace row `T184` (`:499`) with rows T184a–T184e,
1487:   e.g. `| T184a | next | — | ADR-0039 F0c-1 part a: Store::CampaignVariables, CampaignState (crpg-sim; kind C) |`,
1488:   T184b–d marked S.
1489: - A small `crpg-data` row: the three `NotExecutedRow`s whose status is
1490:   "campaign variables have no store yet", owner `F0c-1`
1491:   (`crates/crpg-data/src/runnable.rs:152–172`, pinned at
1492:   `crates/crpg-data/tests/runnable.rs:1293–1295`), become "campaign
1493:   variables are not read or written until var.set" with owner `F4`, once
1494:   T184 lands.
1495: - F0f's contract: wrap the host's (possibly unbound) history with
1496:   `Campaign::new`; `authority_hash` is `campaign_hash`; map
1497:   `CampaignApplied`; decide the save section's shape for unloaded areas
1498:   (draft b Q15).
1499: - F0c-2a's contract: its staged-state type builds on
1500:   `OperationContext::with_campaign`, and its campaign script batch replaces
1501:   the `Campaign::area_mut` script-site destructure with a staged comparison
1502:   that names every campaign field (Reading 18).
1503: - F4's contract: `var.set` needs a campaign-aware step 4 (Reading 9) and
1504:   the A2.7 value bounds (Reading 19).
1505: - If Decision 1 is B: T184b gains `load`, `unload`, `is_loaded` and the
1506:   refusal `campaign.area_unloaded`, and D6 tests a real unload; F0f and F11
1507:   call them.
```

From `tasks/T194.md`:


`tasks/T194.md:897-924`
```text
897: ## Manager edits this contract implies (not made here)
898: - `tasks/BACKLOG.md`: rows T194a and T194b (one unit, same worker and
899:   session; only if Decision 1 is A), T194c, T194d, OpenCode DeepSeek Flash,
900:   one batch; e.g. `| T194c | next | — | ADR-0039 F0j-2 part c: operation
901:   table and compile's page-call and variable checks (crpg-game; kind C) |`.
902: - ADR-0039 dated notes: A2.2's "use" is Reading 11's definition until an
903:   expression row extends it; under Decision 1 A, row F0j-2's crate cell
904:   gains "`crpg-data`, `crpg-edit` (the code and its hint)".
905: - **F0i's contract**: make stage 5 and the per-host build accept an
906:   action-step call stage 4 accepted, inside `crpg-script` (Reading 15);
907:   decide whether compile checks a page-called operation's arguments and, if
908:   so, schedule that `crpg-game` step (Reading 10); update the
909:   `executable_set.rs:163` pin. T194c's O3 and O10 already read the constant.
910: - **F0l's contract**: build the registry from `declared_signatures()` and a
911:   bundle id of its choosing; decide what a host does with a declared
912:   operation that no handler serves, since `OperationRegistry::new` refuses
913:   it (`SignatureWithoutHandler`, `registry.rs:138–142`), and whether
914:   `compile` should refuse more operations than the registry allows
915:   (`TooManyOperations`, `registry.rs:100–102`) so the fault surfaces at
916:   compile; call `build_interpreter` at every `attach`.
917: - **F13's contract**: compare each registered handler's `TargetRule` with
918:   `OperationSource::Declared.target`.
919: - **F0n's contract**: AT12b's "page that sets a `Graph` variable" can use
920:   O6's shape; once F4 lands, `var.set` gives the use finding and no unknown
921:   finding.
922: - **The row that first runs `condition`/`branch` expressions** (F8's E3 or
923:   earlier), and **F15** if standalone graphs become runnable: extend
924:   `page_findings`' use check to what they make reachable.
```

From `tasks/T195.md`:


`tasks/T195.md:700-708`
```text
700: ## Manager edits this contract implies (not made here)
701: - `tasks/BACKLOG.md`: rows T195a, T195b, T195c as one batch after T182e, e.g.
702:   `| T195a | next | — | ADR-0039 F0e part a: Accepted evidence (crpg-server; kind C, S) |`.
703: - T182's "Manager edits" item that F0e sizes the capture caps for
704:   `Operation` events moves to F0h (Decision 2).
705: - The `on_rest` `not_executed` row's owner becomes F0h or F0i, whichever first
706:   makes `rest.take` reachable.
707: - ADR-0039 A1.5 cites `host.rs:2507–2512` for the synthetic `Stop`; it is
708:   `host/admission.rs:486–493` since F0d-2. A dated note, no other change.
```

## 3. How a host is built today

### Constructors and configuration methods of `Host`

Constructors (all in `crates/crpg-server/src/host.rs`):

- `pub fn new(seed: u64, config: HostConfig, now_ms: u64) -> Result<Self, HostError>` — `host.rs:1112`; calls `Self::assemble(config, HistoryWorld::new(seed), now_ms)` (`:1113`).
- `pub fn from_history(history: HistoryWorld, config: HostConfig, now_ms: u64) -> Result<Self, HostError>` — `host.rs:1119`; refuses non-empty sim journal with `HostError::PendingHistory` (`:1124`), then `Self::assemble` (`:1127`).
- `fn assemble(config: HostConfig, history: HistoryWorld, now_ms: u64) -> Self` (private) — `host.rs:1130`; initializes `registry: OperationRegistry::builtins()` (`:1134`), `settings: HostSettings::multiplayer()` (`:1153`), `nav: None` (`:1157`), `pages: None` (`:1162`).
- `pub(crate) fn restore(config: HostConfig, history: HistoryWorld, captures: Vec<CaptureEntry>, capture_acknowledged: u64, now_ms: u64) -> Self` — `host.rs:1168`; calls `Self::assemble` (`:1175`), sets `paused = Some(PauseReason::Restore)` (`:1177`); called only from `checkpoint::load_checkpoint` (`crates/crpg-server/src/checkpoint.rs:215`).

`HostConfig` is `{ pub protocol: ProtocolSelection, pub incarnation: u64 }` (`host.rs:150-156`).

`with_*` methods on `Host`: **not found** (`grep -rn "pub fn with_" crates/crpg-server/src/` returns only `HostLoop::with_period` at `crates/crpg-server/src/run.rs:140`).

`set_*` methods on `Host`:

- `pub fn set_settings(&mut self, settings: HostSettings, now_ms: u64) -> Result<(), HostError>` — `crates/crpg-server/src/host/pacing.rs:34`.
- `pub fn set_position_withheld(&mut self, peer: PeerHandle, withheld: Vec<EntityId>) -> Result<(), HostError>` — `crates/crpg-server/src/host/bindings.rs:261`.
- `pub fn set_fact_grants(&mut self, peer: PeerHandle, facts: FactGrants, now_ms: u64) -> Result<(), HostError>` — `bindings.rs:317`.
- `pub fn set_pause_rights(&mut self, peer: PeerHandle, rights: PauseRights, now_ms: u64) -> Result<(), HostError>` — `bindings.rs:335`.
- `pub fn set_grants(&mut self, peer: PeerHandle, grants: DisclosureGrants, now_ms: u64) -> Result<(), HostError>` — `bindings.rs:393`.
- `pub fn set_control(&mut self, peer: PeerHandle, control: ControlGrant, now_ms: u64) -> Result<(), HostError>` — `bindings.rs:496`.

Other startup state-setting methods called in the orders below:

- `pub fn bind_peer(&mut self, control: ControlGrant, grants: DisclosureGrants, now_ms: u64) -> Result<PeerHandle, HostError>` — `bindings.rs:31`.
- `pub fn bind_snapshot_peer(&mut self, control: ControlGrant, grants: DisclosureGrants, now_ms: u64) -> Result<PeerHandle, HostError>` — `bindings.rs:44`.
- `pub fn bind_v3_peer(&mut self, control: ControlGrant, grants: DisclosureGrants, facts: FactGrants, rights: PauseRights, now_ms: u64) -> Result<PeerHandle, HostError>` — `bindings.rs:161`.
- `pub fn bind_v4_peer(&mut self, control: ControlGrant, grants: DisclosureGrants, facts: FactGrants, rights: PauseRights, now_ms: u64) -> Result<PeerHandle, HostError>` — `bindings.rs:205`.
- `pub fn bind_area_bounds(&mut self, min: [Fx16_16; 3], max: [Fx16_16; 3]) -> Result<NavBinding, HostError>` — `crates/crpg-server/src/host/movement.rs:66`; bakes and calls `bind_nav_mesh` (`:75`).
- `pub fn bind_nav_mesh(&mut self, mesh: crpg_nav::NavMesh) -> Result<NavBinding, HostError>` — `movement.rs:28`.
- `pub fn bind_event_pages(&mut self, interpreter: crpg_script::Interpreter, limits: crpg_script::Limits) -> Result<(), HostError>` — `host.rs:1227`.
- `pub fn settings(&self) -> HostSettings` — `host/pacing.rs:23`.
- `pub fn unpause(&mut self, now_ms: u64) -> Result<(), HostError>` — `host/pacing.rs:75`.

`HostSettings::single_player()` (`host.rs:487`), `HostSettings::multiplayer()` (`host.rs:498`), `Default` (`:509`), `SINGLE_PLAYER_AUTO_PAUSE_BITS = 0x19` (`:465`).

`Host::start` and `Host::attach`: **not found** (`grep -rn "fn attach\|fn start(" crates/crpg-server/src` returns only `main.rs:147` Log::attach, `quic.rs:968` QuicHost::start, `run.rs:362` LocalHost::attach, none on `Host`).

### Call sites and the order they run

**Server binary (`crates/crpg-server/src/main.rs` only; no `Host::new` / `Host::from_history`).** `serve` gets the host from `load_host_file(&save, &identity, incarnation, START_MS)` at `main.rs:763` (`checkpoint::load_checkpoint` → `Host::restore` at `checkpoint.rs:215` → `Host::assemble`). Order in `serve`: `load_host_file` (`main.rs:763`) → `host.quest_count()` (`main.rs:768`) → optionally `host.bind_area_bounds(corner(area.min), corner(area.max))` (`main.rs:781`, values from config `area`, `main.rs:779-780`) → `host.unpause(START_MS)` (`main.rs:786`) → `QuicHost::start_resumable(host, server, START_MS)` (`main.rs:804`). It never calls `bind_event_pages`, `set_settings`, or `bind_nav_mesh`.

**Embedded core in `crpg-godot` (`crates/crpg-godot/src/core/mod.rs`).** Two production paths:

- v2 open (`open_guarded`): `Host::from_history(prefix.history, HostConfig { protocol: V2, incarnation: 1 }, 0)` (`mod.rs:628-635`) → `host.bind_event_pages(prefix.pages, crpg_script::Limits::DEFAULT)` (`mod.rs:640`) → `host.bind_snapshot_peer(ControlGrant { actors: prefix.player_actors }, prefix.disclosure.clone(), 0)` (`mod.rs:643-649`) → `host.bind_peer(ControlGrant { actors: prefix.npc_actors }, prefix.disclosure, 0)` (`mod.rs:653-659`). No bounds, no nav, no `set_settings`.
- v4 open (`open_v4_guarded`): `Host::from_history(...)` (`mod.rs:740-747`) → `host.bind_event_pages(...)` (`mod.rs:752`) → `host.bind_area_bounds(min, max)` (`mod.rs:755`) → `host.set_settings(HostSettings { fight_mode: EncounterMode::RealTime, ..host.settings() }, 0)` only when `driver == NpcDriver::ServerAiAnyMode` (`mod.rs:758-766`) → `host.bind_v4_peer(ControlGrant { actors: prefix.player_actors }, prefix.disclosure.clone(), facts, rights, 0)` (`mod.rs:791-799`) → `host.bind_peer(ControlGrant { actors: prefix.npc_actors }, prefix.disclosure, 0)` (`mod.rs:803-809`) → `LocalHost::new(host)` (`mod.rs:868`) → `local.attach(player, NonZeroUsize::new(LINK_FRAMES)...)` (`mod.rs:869`) → `local.set_ai(Some(ai_hook))` (`mod.rs:873`) → `spawn(HostLoop::new(local, 0), clock)` (`mod.rs:874`).

**Other production call sites inside `crpg-server` (`src/quic.rs`, `src/run.rs` hits are `#[cfg(test)]` modules).** `quic.rs:2998, 3260, 3407, 3597, 3828` and `run.rs:1114, 1136` are test-module construction calls counted below. In production, `quic.rs` binds a peer on a welcome: `bind_v4_peer` at `quic.rs:1523`, `bind_snapshot_peer`/`bind_peer` at `quic.rs:1541/1548`; invitations are registered at `quic.rs:2485` and `2530`.

**Tests.** `crates/crpg-godot/src/core/authority/tests.rs`: `Host::from_history` at `:68` → `bind_snapshot_peer` at `:101` → `bind_peer` at `:105`; `Host::new` at `:233` → `bind_peer` at `:243` → `bind_peer` at `:250`. Every other constructor/load call site by file and line (`Host::from_history|Host::new(|Host::restore|load_host_file(|load_checkpoint(|load_checkpoint_from_reader(` search; excludes the three defining files `host.rs`, `checkpoint.rs`, `save.rs`):

```text
crates/crpg-godot/src/core/authority/tests.rs: 2: 68,233
crates/crpg-godot/src/core/mod.rs: 3: 628,740,868
crates/crpg-server/src/host/tests/g01_session_defence.rs: 1: 53
crates/crpg-server/src/host/tests/g02_read_api.rs: 1: 41
crates/crpg-server/src/host/tests/g03_host_records.rs: 1: 32
crates/crpg-server/src/host/tests/g11_move_gaps.rs: 1: 39
crates/crpg-server/src/host/tests/g13_plan_v4_survivors.rs: 1: 99
crates/crpg-server/src/host/tests/g18_move_round_survivors.rs: 1: 23
crates/crpg-server/src/host/tests/g20_accepted_evidence.rs: 1: 73
crates/crpg-server/src/host/tests/g21_operation_entry.rs: 1: 151
crates/crpg-server/src/host/tests/g22_operation_entry_contract.rs: 1: 135
crates/crpg-server/src/host/tests/g24_intent_vocabulary_contract.rs: 1: 425
crates/crpg-server/src/main.rs: 1: 763
crates/crpg-server/src/quic.rs: 5: 2998,3260,3407,3597,3828
crates/crpg-server/src/run.rs: 2: 1114,1136
crates/crpg-server/tests/audit_gaps.rs: 4: 87,102,114,126
crates/crpg-server/tests/dedicated_smoke.rs: 3: 626,696,1115
crates/crpg-server/tests/host_ai.rs: 3: 299,1089,1147
crates/crpg-server/tests/host_ai_contract.rs: 3: 264,1039,1098
crates/crpg-server/tests/host_approach_rt.rs: 2: 301,1214
crates/crpg-server/tests/host_approach_tb.rs: 1: 307
crates/crpg-server/tests/host_capture.rs: 22: 461,1943,1954,1955,2070,2074,2077,2414,2454,2458,2469,2547,2549,2553,2559,2571,2661,2670,2680,2685,2700,2718
crates/crpg-server/tests/host_engage.rs: 1: 118
crates/crpg-server/tests/host_lane1.rs: 1: 219
crates/crpg-server/tests/host_legal.rs: 23: 126,215,231,242,247,254,283,300,317,338,344,355,389,393,402,430,435,498,522,549,584,602,624
crates/crpg-server/tests/host_nav.rs: 3: 204,1188,1212
crates/crpg-server/tests/host_ops.rs: 5: 149,457,627,769,855
crates/crpg-server/tests/host_pages.rs: 5: 99,408,951,973,1285
crates/crpg-server/tests/host_pages_contract.rs: 11: 10,93,709,957,1031,1036,1050,1320,1417,1459,1584
crates/crpg-server/tests/host_pause.rs: 7: 173,369,549,577,604,1131,1421
crates/crpg-server/tests/host_quic.rs: 1: 2416
crates/crpg-server/tests/host_quic_move.rs: 2: 7,165
crates/crpg-server/tests/host_quic_move_resume.rs: 1: 152
crates/crpg-server/tests/host_rate_policy.rs: 1: 56
crates/crpg-server/tests/host_reconnect.rs: 3: 199,447,1405
crates/crpg-server/tests/host_reconnect_contract.rs: 1: 173
crates/crpg-server/tests/host_reconnect_v4.rs: 1: 178
crates/crpg-server/tests/host_records.rs: 2: 86,239
crates/crpg-server/tests/host_records_contract.rs: 4: 196,381,1372,1800
crates/crpg-server/tests/host_rt_fight.rs: 9: 166,255,498,592,611,718,868,894,920
crates/crpg-server/tests/host_save.rs: 18: 271,524,646,731,739,745,796,841,870,877,909,1044,1067,1086,1096,1192,1200,1244
crates/crpg-server/tests/host_script_state.rs: 11: 157,195,197,260,283,289,299,310,316,329,339
crates/crpg-server/tests/host_transfer.rs: 1: 609
crates/crpg-server/tests/host_v3_publish.rs: 1: 84
crates/crpg-server/tests/host_v3_session.rs: 1: 80
crates/crpg-server/tests/host_v3_timing.rs: 1: 60
crates/crpg-server/tests/host_v4_move.rs: 2: 169,720
crates/crpg-server/tests/host_v4_session.rs: 1: 112
crates/crpg-server/tests/run_dedicated.rs: 6: 68,218,240,386,387,438
crates/crpg-server/tests/run_loop.rs: 70: 70,437,456,468,488,518,564,601,631,657,681,707,743,802,837,858,889,908,925,950,970,1000,1059,1110,1151,1222,1244,1283,1315,1339,1356,1379,1409,1507,1536,1605,1725,1744,1763,1781,1800,1865,1913,1960,1983,2007,2031,2056,2090,2123,2143,2185,2204,2254,2278,2295,2337,2446,2478,2514,2540,2560,2589,2616,2641,2670,2727,2745,2768,2796
crates/crpg-server/tests/run_loop_contract.rs: 26: 46,327,358,379,383,402,440,463,526,544,587,610,644,669,692,757,804,821,845,860,881,924,943,979,1023,1065
crates/crpg-server/tests/run_loop_v4.rs: 41: 272,296,377,403,414,452,474,500,571,599,618,645,662,687,703,721,737,742,760,765,782,811,833,853,872,896,930,950,973,995,1013,1031,1049,1066,1090,1107,1131,1147,1167,1183,1206
crates/crpg-server/tests/run_runner.rs: 13: 57,72,154,210,234,288,358,385,444,500,508,647,670
crates/crpg-server/tests/server_binary.rs: 9: 137,189,558,614,745,756,770,1439,1451
crates/crpg-server/tests/server_binary_movement.rs: 1: 174
crates/crpg-server/tests/support/quic_host_rig.rs: 1: 535
crates/crpg-testkit/tests/host_movement.rs: 2: 332,939
crates/crpg-testkit/tests/support/headless.rs: 2: 307,1207
```

Total: 349 call sites in 58 files (crate `crpg-godot`: 5; `crpg-server`: 340; `crpg-testkit`: 4).

## 4. The dedicated binary today

**Binary and args.** `Cargo.toml:9-14` defines library `src/lib.rs` and binary `crpg-server` at `src/main.rs`. `src/lib.rs:43-52` declares seven public modules (`capture`, `checkpoint`, `host`, `quic`, `run`, `runner`, `save`) and private `host_v3`, `host_v4`, `nav`; `serve` is **not** in the library (`grep -rn "pub fn serve" crates/crpg-server/src/` → not found; private `fn serve` is `main.rs:647`). `main.rs` reads arguments only via `std::env::args_os()` at `:917`; no environment variable is read (`grep -n "std::env\|env::" crates/crpg-server/src/main.rs` returns only `:917`, and compile-time `env!("CARGO_PKG_VERSION")` at `:932`). `START_MS = 0` (`:46`; comment `:44-45`). `USAGE` (`:49-50`): `Usage: crpg-server --config <path> [--unbound-pages]\n       crpg-server --help | --version\n`. `parse_args` (`:72-110`): `--help` wins over `--version` (`:73-78`), which wins over a run; otherwise left-to-right, `--config <value>` (`:85-93`), `--unbound-pages` (`:94-99`), duplicates/anything else `unknown argument {a}` (`:79,100`), missing value `--config needs a value` (`:91`), no config `missing --config` (`:108`). Usage failure prints one `crpg-server: usage: ...` line to stderr and exits 2 (`:919-922`). `Command` is `Help`/`Version`/`Run { config, unbound_pages }` (`:53-65`); `--help` writes `USAGE` to stdout (`:925-927`), `--version` writes `crpg-server {version}\n` (`:928-935`).

**Configuration the binary loads.** `Config` (`:174-200`, `#[serde(deny_unknown_fields)]`): required `listen: SocketAddr`, `certificate: PathBuf`, `private_key: PathBuf`, `invitations: PathBuf`, `save: PathBuf`, `campaign_id: Ulid`, `campaign_version: String`; optional `area: Option<AreaConfig>` (`:192`, bounds `min`/`max` `[i32;3]` `:202-210`), `ai: Option<PathBuf>` (`:194`), `log_file: Option<PathBuf>` (`:196`), `movement: Option<bool>` (`:199`). Relative paths resolve against the config file's parent (`resolve` `:436-438`; `base` `:660`). No campaign directory or campaign file path is a config field. The `serve` path (`:644-869`) runs 16 stages plus 7b:

1. `config` (`:648-661`): read `Config`; reject area values outside `-32768..=32767` (`:650-655`); `movement && area.is_none()` → `movement needs area` (`:656-659`); `base` and `save` (`:660-661`).
2. `log` (`:663-671`): optional append log file (`OpenOptions::create+append`).
3. `certificate` (`:673-691`): read certificate/key (`PEM` decoded when bytes after whitespace start `-----BEGIN`, else DER: `pem_block` `:467-474`, `certificate_der` `:478-483`, `private_key_der` `:487-494`), `ServerIdentity::new`.
4. `invitations` (`:693-737`): JSON array of `InvitationEntry` (`:214-226`: `credential`, `control`, `grants`, optional `facts`, `rights`), 1..=`MAX_INVITATIONS`, credential 64 lowercase hex (`:441-458`, `:704-708`); maps to `Entry::Movement(V4Invitation)` (`:714-720`) when `movement` with `facts` and `rights`, or `Entry::Combat(Invitation)` (`:726-730`) otherwise; mismatched keys are invitation errors (`:721-725,731-735`).
5. `ai` (`:739-753`): optional `AiFile` (`:338-356`: `sides: Vec<{entity: EntityId, side: u32}>`, `controlled: Vec<EntityId>`); builds `Sides::new(...)` (`:743-749`) and `Some((sides, controlled))`.
6. `incarnation` (`:755-756`): `spend_incarnation(&save)` (`:610-636`): reads `<save>.incarnation` (`sidecar_path` `:602-606`), absent = 0, writes `last + 1` before load; unreadable/exhausted is stage `incarnation` error.
7. `load` (`:758-765`): `SaveIdentity { campaign_id, campaign_version }` (`:759-762`); `load_host_file(&save, &identity, incarnation, START_MS)` (`:763`), stage `load` on error.
8. `7b. pages` (`:767-776`): interim F0x guard, below.
9. `area` (`:778-783`): if `config.area`, converts `[i32;3]` to `[Fx16_16;3]` with `Fx16_16::from_int` (`:780`) and calls `host.bind_area_bounds(min, max)` (`:781`); error stage `area`.
10. `unpause` (`:785-786`): `host.unpause(START_MS)`.
11. `bind` (`:788-800`): builds `ServerConfig { bind: config.listen, identity, limits: ServerLimits::v1() }`; `QuicServer::bind_movement_resumable` if `movement`, else `QuicServer::bind_resumable` (`:795-800`); stage `bind`.
12. `start` (`:802-804`): `QuicHost::start_resumable(host, server, START_MS)`; stage `start`.
13. `register` (`:806-814`): `register_invitation` or `register_v4_invitation` for each entry; stage `register`.
14. `hosting, hook and observer` (`:816-833`): `QuicHosting::new(quic)` (`:819`); if AI file, `QuicAiHook` calls `quic.drive_ai(&sides, &controlled, MVP_AI_BUDGET)` (`:822-826`) and `hosting.set_ai(Some(hook))` (`:826`); intake observer logs each `Rejection` as `crpg-server: reject t={now_ms} {rejection}` (`:828-833`).
15. `spawn` (`:835-846`): `runner::spawn(HostLoop::new(hosting, START_MS), SystemClock::starting_at(START_MS))`; stores `Running { handle, save, identity, log }` behind `Arc<Mutex<Option<Running>>>` (`:504-516`, `:841-846`).
16. `signals` (`:848-859`): `ctrlc::set_handler` sets `STOP` (`:501`) and calls `finish(&for_handler, Reason::Signal)`; handler install failure is `error signals`.
17. `start line` (`:861-868`): `crpg-server: start listen={addr} incarnation={incarnation} pin={pin} nav=bound|none ai=on|off pages=unbound invitations={count}` plus ` movement=on` if movement (`:863-867`). `nav` is `quic.host().nav_revision().is_some()` (`:818`).

**F0x interim guard and its tests.** At stage 7b (`main.rs:767-776`), `let quests = host.quest_count();` (`:768`); if `quests > 0 && !unbound_pages` returns `Failure { stage: "pages", detail: "quest states in the save: {quests}; this server runs no event pages; pass --unbound-pages to start anyway" }` (`:769-775`), yielding stderr line `crpg-server: error pages: ...` and exit 1 (`:943-949`). `Host::quest_count()` is `self.history.world().quests().len()` (`host.rs:1258-1262`). The start line always says `pages=unbound` (`main.rs:863`). The help/summary in `crpg-server/AGENTS.md:44-50` and `docs/architecture/crpg-server.md:1447-1458` names F0l (T196) as the task that removes the stage, the flag, and the token. Tests:

- `crates/crpg-server/tests/server_binary.rs:488` `quest_progress_refuses_the_start` (T176 B-3): one and two quest entries refuse with exit 1 and the exact line (`:489-493`, text `:491`), stage order before `area` and `bind`, after `load` (`:500-535`), sidecar spent `8\n` and save untouched.
- `server_binary.rs:572` `no_quest_progress_starts_with_pages_unbound` (T176 B-4): default start line ends `nav=none ai=off pages=unbound invitations=1`; `--unbound-pages` changes nothing (`:586-591`).
- `server_binary.rs:595` `unbound_pages_flag_starts_and_keeps_the_quests` (T176 B-5): flag on either side of `--config` starts, exit 0, save reload keeps `quest_count()==2` (`:615`) and quest state.
- `server_binary.rs:427` `usage_errors`: `--unbound-pages` without/with config and duplicate flag cases (`:444-458`).
- `crates/crpg-server/tests/host_script_state.rs:281` `quest_count_counts_quest_entries`: `quest_count` across empty/world/save/load/bind/closed (`:285-342`).
- Start-line token pinned at `crates/crpg-server/tests/server_binary.rs:365-370, 367, 579`, `crates/crpg-server/tests/server_binary_movement.rs:323`, `crates/crpg-server/tests/dedicated_smoke.rs:185, 765`.

**Exit codes and shutdown.** Exit 0: clean stop after save in `finish` (`main.rs:564-571`); help/version return from `main` (`:925-935`). Exit 1: `finish` with no `Running` (`:543-544`), loop join panic (`:554-556`), loop error (`:559-561`), save error (`:573-575`), `die` (`:581-595`), signal-handler install failure (`:853-858`), console with no running (`:888, 911`), and any `serve` failure printed as `crpg-server: error {stage}: {detail}` (`:943-949`). Exit 2: usage error (`:919-922`). Shutdown paths: `finish(shared, reason)` (`:541-578`) holds the mutex, takes `Running`, calls `handle.join()`, logs `error loop` and exits 1 on panic/error, calls `exit.host_loop.into_hosting().into_quic().shutdown(false)` (`:563`), calls `save_host_file(&save, &shutdown.host, &identity)` (`:564`), logs `crpg-server: stop reason=quit|signal saved={path}` (`:566-570`), exits 0, and exits with the guard held (comment `:537-540`). `Reason::Quit` from console command `quit` (`console` `:873-914`, `finish` at `:893-894`); `Reason::Signal` from Ctrl-C/stop signals (`:850-853`) and from the end-of-input wait polling `STOP` (`:899-903`). `die` (`:581-595`) is the loop-death exit under the guard with no save. Console unknown command logs `crpg-server: console: unknown command {command}` (`:895-897`); end of input keeps serving until signal or loop death (`:899-913`).

## 5. `GameDefinition` today

Public surface of `crates/crpg-game/src/` (crate-private constructors listed because they are the only construction paths). `GameDefinition` and `PageSet` have private fields and no mutator (`crates/crpg-game/AGENTS.md` rule).

**`lib.rs` re-exports and constant.** `pub use compile::{compile, CompileError, Compiled}` (`lib.rs:17`); `pub use crpg_data::{campaign_document_path, CampaignLimits, DataError, Diagnostic, DiagnosticCode, Digest, Severity, SourcePath, CAMPAIGN_LIMITS}` (`:18-21`); `pub use crpg_script::CampaignPagesError` (`:22`); `pub use definition::{Entry, GameDefinition, GameIdentity, PageSet}` (`:23`); `pub use digest::CONTENT_DIGEST_TAG` (`:24`); `pub use operations::{OperationEntry, OperationSource, OperationTable}` (`:25`); `pub use placed::{PlacedCreature, SpecTables}` (`:26`); `pub use presentation::Presentation` (`:27`); `pub use relations::{Relations, HOSTILE_BELOW}` (`:28`); `pub use seats::{Seat, Seats, IMPLICIT_SLOT}` (`:29`); `pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");` (`:32`).

**Compile (`compile.rs`).** `pub struct Compiled { pub definition: GameDefinition, pub findings: Vec<Diagnostic> }` (`compile.rs:25-30`); `pub enum CompileError` (`:34`) with `EngineVersion { text: String }` (`:36-39`), `Load(DataError)` (`:41`), `Invalid(Vec<Diagnostic>)` (`:43`), `Pages(CampaignPagesError)` (`:45`), plus `Display` (`:48-72`) and `Error` (`:74-82`); `pub fn compile(files: &BTreeMap<SourcePath, Vec<u8>>, engine_version: &str) -> Result<Compiled, CompileError>` (`:85-88`). Stages: engine parse (`:89-94`), `load_campaign` (`:97`), `validate` + `validate_runnable` (`:100-107`), stage 4 `entry_findings` + `override_findings` + `page_findings` (`:110-118`), stage 5 `campaign_interpreter(...).map_err(...)` then drop (`:121-123`), stage 6 builds identity/digest/entry/variables/pages/area_bounds/placed/relations/seats/presentation/operations (`:125-187`).

**Entry (`definition.rs:29-40`).** `pub struct Entry { pub world: Ulid, pub area: Ulid, pub spawn: Ulid, pub transform: Transform }` (`:31-40`), built at `compile.rs:132-137` from `manifest.entry` and `spawn_transform(&loaded, manifest)`.

**Identity and digest (`definition.rs:18-27`, `digest.rs`).** `pub struct GameIdentity { pub campaign: Ulid, pub version: String, pub digest: Digest }` (`definition.rs:20-27`); `pub const CONTENT_DIGEST_TAG: &[u8] = b"crpg.content-digest/1\n"` (`digest.rs:11`; durability comment `:7-10`); `pub(crate) fn content_digest(files, documents) -> Digest` (`digest.rs:51-69`) frames tag + per included document path len/path/content len/body in ascending `SourcePath`; excluded kinds are Locale, AssetsLock, Ui, CampaignLock (`digest.rs:17-42`, exhaustive match; unit test `every_authoritative_kind_is_hashed` `:108-232`).

**`PageSet` (`definition.rs:42-75`).** Private fields `pages: Vec<EventGraph>`, `quests: Vec<Quest>`, `subjects: SubjectIndex` (`:45-49`); `pub(crate) fn new(pages, quests, subjects) -> Self` (`:53`); `pub fn pages(&self) -> &[EventGraph]` (`:62`); `pub fn quests(&self) -> &[Quest]` (`:67`); `pub fn subjects(&self) -> &SubjectIndex` (`:72`). Built at `compile.rs:164` from `Document::Triggers` graphs (`:150-152`), `Document::Quest`s (`:153-155`), and `SubjectIndex::new(campaign_placement_facts(&loaded))` (`:162-163`).

**`GameDefinition` (`definition.rs:77-232`).** Private fields `identity`, `campaign: LoadedCampaign`, `manifest: Campaign`, `variables: Vec<VarDecl>`, `pages: PageSet`, `entry: Entry`, `area_bounds: BTreeMap<Ulid, Bounds>`, `placed: BTreeMap<Ulid, PlacedCreature>`, `relations: Relations`, `seats: Seats`, `presentation: Presentation`, `operations: OperationTable` (`:79-92`); `pub(crate) fn new(...) -> Self` (`:98-126`). Public methods:

- `identity(&self) -> &GameIdentity` (`:129`) — identity.
- `campaign(&self) -> &LoadedCampaign` (`:134`) — validated campaign.
- `manifest(&self) -> &Campaign` (`:139`) — campaign manifest document.
- `variables(&self) -> &[VarDecl]` (`:144`) — variable declarations in document key, authored order.
- `pages(&self) -> &PageSet` (`:149`).
- `entry(&self) -> &Entry` (`:154`).
- `area_bounds(&self) -> &BTreeMap<Ulid, Bounds>` (`:159`) — every area's authored bounds; populated at `compile.rs:156-158`.
- `placed_creatures(&self) -> &BTreeMap<Ulid, PlacedCreature>` (`:164`).
- `placed_creature(&self, placement: Ulid) -> Option<&PlacedCreature>` (`:169`).
- `creature_spec(&self, placement: Ulid, ruleset: Ulid) -> Option<CreatureSpec<'_>>` (`:175-191`) — `CreatureSpec { ruleset, placement, area, creature }`.
- `spec_tables(&self) -> SpecTables<'_>` (`:194-196`) — `SpecTables::new(&campaign, &placed, self.relations.hostility())`.
- `relations(&self) -> &Relations` (`:199`).
- `seats(&self) -> &Seats` (`:204`).
- `presentation(&self) -> &Presentation` (`:209`).
- `operations(&self) -> &OperationTable` (`:214`).
- `build_interpreter(&self, vocabulary: PageVocabulary) -> Result<Interpreter, Vec<PageProblem>>` (`:221-231`) — calls `Interpreter::new(pages.to_vec(), quests, subjects.clone(), vocabulary)` (`:225-230`); parses/validates no document (comment `:218-220`).

**Records and specs (`placed.rs`).** `PlacedCreature` (`:15-20`) fields private; `pub fn area(&self) -> Ulid` (`:24`); `pub fn placement(&self) -> &Placement` (`:29`); `pub fn creature(&self) -> &Creature` (`:34`); `pub(crate) fn keyed(&self) -> &Placement` (`:40`); built by `pub(crate) fn build_placed(loaded) -> BTreeMap<Ulid, PlacedCreature>` (`:46-77`) with `effective_creature` applying `/stats/<k>` and `/faction` (`:81-108`) and `keyed` prefab set to placement id (`:63-64`). `SpecTables<'a>` (`:111-120`) fields private; `pub(crate) fn new(loaded, placed, hostility) -> Self` (`:125-184`); `pub fn encounter(&self, encounter: Ulid) -> Option<EncounterSpec<'_>>` (`:187-200`) with `hostility: Some(self.hostility)` (`:198`).

**Relation table (`relations.rs`).** `pub use crpg_sim::HOSTILE_BELOW` (`:8`); `pub struct Relations { hostility: Hostility }` (`:13-15`); `pub(crate) fn from_loaded(loaded) -> Self` (`:20-32`, first relation from A to B in document key/authored order); `pub fn disposition(&self, from: Ulid, to: Ulid) -> Option<i32>` (`:35`); `pub fn regards_hostile(&self, from: Ulid, to: Ulid) -> bool` (`:41`); `pub fn opposed(&self, a: Side, b: Side) -> bool` (`:47`); `pub fn hostility(&self) -> &Hostility` (`:52`).

**Seat plan (`seats.rs`).** `pub const IMPLICIT_SLOT: &str = "player"` (`:11`); `pub struct Seat { pub slot: String, pub controls: Vec<Ulid> }` (`:15-20`); `pub struct Seats { slots: Vec<Seat>, implicit: Option<Ulid> }` (`:24-27`); `pub(crate) fn from_loaded(loaded, placed) -> Self` (`:32-99`) calling `crpg_data::seat_plan(loaded)` (`:36`), `SeatPlan::Authored` (`:43-52`), `SeatPlan::Implicit { encounter }` (`:53-93`, controlling the first participant's faction — or, when the first has no faction, the same no-faction prefab — `:64-82`), `SeatPlan::Missing` (`:94-97`); `pub fn slots(&self) -> &[Seat]` (`:102`); `pub fn implicit_encounter(&self) -> Option<Ulid>` (`:107`).

**Presentation (`presentation.rs`).** `pub struct Presentation { strings, combatants, abilities }` (`:13-17`); `pub(crate) fn from_loaded(loaded, placed) -> Self` (`:22-79`); `pub fn text(&self, key: &str) -> String` (`:82`); `pub fn combatant(&self, placement: Ulid) -> (String, String)` (`:87`); `pub fn abilities(&self) -> &BTreeMap<Ulid, String>` (`:95`).

**Operation table (`operations.rs`).** `pub enum OperationSource { Builtin, Declared { file: SourcePath, target: crpg_data::OperationTarget } }` (`:17-27`); `pub struct OperationEntry` private fields (`:31-34`) with `pub fn signature(&self) -> &ActionSignature` (`:38`) and `pub fn source(&self) -> &OperationSource` (`:42`); `pub struct OperationTable { entries: BTreeMap<String, OperationEntry> }` (`:50-52`); `pub(crate) fn from_loaded(loaded)` (`:56-65`); `pub fn get(&self, id: &str) -> Option<&OperationEntry>` (`:97`); `pub fn ids(&self) -> impl Iterator<Item = &str> + '_` (`:101`); `pub fn declared_signatures(&self) -> Vec<ActionSignature>` (`:106-112`, declared only, ascending by id). `pub(crate) fn page_findings(loaded, operations, pages_call_operations) -> Vec<Diagnostic>` (`:116-221`); private `judge_call` (`:240-262`).

**What nothing outside `crpg-game` reads yet.** Outside `crpg-game`, the only `crpg_game::` references are in `crates/crpg-testkit/tests/game_definition.rs:12-14`, which imports/uses `compile`, `CompileError`, `Severity`, `SourcePath`, `CAMPAIGN_LIMITS`, `campaign_document_path`, `ENGINE_VERSION` (`:12-14`), `compiled.findings` (`:58-68`), `compiled.definition.identity().campaign` (`:71`), `.identity().digest` (`:91`), `definition.campaign()` (`:242, 368`), `definition.spec_tables()` (`:243`), `tables.encounter(...)` (`:252-254`), `definition.seats().slots()` (`:360`), `definition.seats().implicit_encounter()` (`:365-366`). `crpg-server`, `crpg-godot` and `crpg-cli` have no `crpg_game` reference (`grep -rn "crpg_game::" crates/ apps/ --include=*.rs` excluding `crates/crpg-game/` returns only that file). Therefore no outside reader exists yet for: `GameDefinition::{manifest, variables, pages, entry, area_bounds, placed_creatures, placed_creature, creature_spec, relations, presentation, operations, build_interpreter}`; `GameIdentity::version`; `Entry` fields; `PageSet::{pages, quests, subjects}`; `PlacedCreature::{area, placement, creature}`; `SpecTables` beyond `encounter` (none); `Presentation::{text, combatant, abilities}`; `Relations::{disposition, regards_hostile, opposed, hostility}`; `Seats::slots` / `Seat` fields are read only by the testkit test above; `OperationTable::{get, ids, declared_signatures}`, `OperationEntry::{signature, source}`, `OperationSource`; `CONTENT_DIGEST_TAG`; `HOSTILE_BELOW`; `IMPLICIT_SLOT`; `CompileError` variants other than `Load` (only `Load` matched at `game_definition.rs:142`); `ENGINE_VERSION` is read by testkit and re-export test (`crpg-game/tests/reexports.rs:2-9`), not by any other production crate. `build_interpreter` callers are only `crpg-game/tests/interpreter_build.rs:58,80,84,123,142` (`grep -rn "build_interpreter" crates/ --include=*.rs`).

## 6. The walker

**`crpg-persist::walk` public items** (`crates/crpg-persist/src/walk.rs`, re-exported by name in `crates/crpg-persist/src/lib.rs:22-25`):

- `pub const ROOT_LOGICAL: &str = "<campaign-root>"` — `walk.rs:16`.
- `pub enum EntryKind { Directory, File, Symlink, Other }` — `walk.rs:20-29`.
- `pub trait WalkFs` — `walk.rs:32-44`: `type Reader: std::io::Read` (`:34`); `fn metadata(&self, path: &Path) -> io::Result<EntryKind>` (`:37`); `fn read_dir_names(&self, path: &Path, max_names: usize) -> io::Result<Vec<OsString>>` (`:40`); `fn open(&self, path: &Path) -> io::Result<Self::Reader>` (`:43`).
- `pub struct RealFs` — `walk.rs:47`; `impl WalkFs for RealFs` — `:49-68` (`symlink_metadata`, `fs::read_dir(...).take(max_names)`, `File::open`).
- `pub struct WalkLimits { pub file_bytes: u64, pub entries: usize, pub depth: usize, pub total_bytes: u64 }` — `walk.rs:84-93`; all four required, no default/unbounded (`:82`).
- `pub enum WalkOp { OpenRoot, List, Classify, Read }` — `walk.rs:97-106`, `Display` `:108-117`.
- `pub enum WalkIoKind { NotFound, PermissionDenied, NotADirectory, SymlinkAtDocumentPath, NonUnicodeComponent, NotAFile, Other }` — `walk.rs:121-138`, `Display` `:140-151` (`NotAFile` and `Other` both `io_error`).
- `pub enum WalkLimit { FileBytes, Entries, Depth, TotalBytes }` — `walk.rs:155-164`, `Display` `:166-175`.
- `pub enum WalkError<E> { Io { op: WalkOp, logical: String, kind: WalkIoKind }, Classify { logical: String, error: E }, Limit { limit: WalkLimit, logical: String } }` — `walk.rs:179-203`, `Display` `:205-213`, `Error` `:215`.
- `pub fn walk_campaign<F: WalkFs, K: Ord, E>(fs: &F, root: &Path, limits: &WalkLimits, classify: impl FnMut(&str) -> Result<Option<K>, E>) -> Result<BTreeMap<K, Vec<u8>>, WalkError<E>>` — `walk.rs:396-403` (delegates to `walk_campaign_with_paths`).
- `pub fn walk_campaign_with_paths<F: WalkFs, K: Ord, E>(fs: &F, root: &Path, limits: &WalkLimits, classify: impl FnMut(&str) -> Result<Option<K>, E>) -> Result<(BTreeMap<K, Vec<u8>>, Vec<PathBuf>), WalkError<E>>` — `walk.rs:408-426`.

Private walker inside that module: `struct Walker` (`walk.rs:271-279`), `walk_dir` (`:282-332`), `walk_file_entry` (`:334-363`), `read_file` (`:365-392`), `check_root_path` (`:241-248`), `check_root` (`:250-269`), `io_kind` (`:217-223`), `io_error` (`:225-231`). Walk limits enforced: depth before descend (`:288-293`), entries by `read_dir_names(..., remaining+1)` (`:294-305`), file cap via `take(file_bytes+1)` (`:370-381`), total cap (`:382-388`). `crpg-persist/tests/walk.rs` is its test suite; fail-under-cap fake and cases live there.

**`CAMPAIGN_LIMITS`.** In `crates/crpg-data/src/loader.rs`: `pub struct CampaignLimits { file_bytes: u64, entries: usize, depth: usize, total_bytes: u64 }` (`:8-19`); `pub const CAMPAIGN_LIMITS: CampaignLimits = CampaignLimits { file_bytes: 16_777_216, entries: 65_536, depth: 128, total_bytes: 268_435_456 }` (`:22-27`); `pub enum ContentLimit { FileBytes, Entries, Depth, TotalBytes }` (`:29-40`); private `content_limit(files, limits) -> Result<(), DataError>` (`:54-96`) checked before parse; `load_campaign` uses `&CAMPAIGN_LIMITS` (`:367`). Re-exported as `crpg_game::{CampaignLimits, CAMPAIGN_LIMITS}` (`crates/crpg-game/src/lib.rs:18-21`); pinned by `crates/crpg-game/tests/reexports.rs:10-18` and `crates/crpg-data/tests/content_limits*.rs`. `WalkLimits` is a different type with no `From`/`Into` conversion (`grep -n "impl From.*WalkLimits\|impl From<.*CampaignLimits" crates/crpg-persist/src/walk.rs crates/crpg-data/src/loader.rs` → none); `crates/crpg-testkit/tests/game_definition.rs:34-40` copies the four fields field-for-field.

**Private walkers still in the tree.** `crpg-server`: **not found** (`grep -rn "WalkFs\|collect_campaign\|walk_campaign\|read_dir\|fn .*walk" crates/crpg-server/src --include=*.rs` returns no matches). `crpg-godot`: `pub(crate) trait WalkFs` and `RealFs` in `crates/crpg-godot/src/core/authority.rs:191-221`; `entry_kind` (`:177-189`); `io_fault` (`:223-226`); `check_walk_root_ancestors` (`:232`); `collect_campaign` (`:272-304`); `collect_into` (`:307-342`); `collect_file_entry` (`:345-370`); used from `crates/crpg-godot/src/core/mod.rs:907`; test fake `FakeFs` and refusal test in `crates/crpg-godot/src/core/authority/tests.rs:349-375, 389`; no size/depth/entry caps in this walker (reads whole files with `fs::read`, `authority.rs:217-220`). `crpg-cli`: `enum IoKind` (`crates/crpg-cli/src/main.rs:974`), `io_kind` (`:1007`), `io_diagnostic` (`:1022`), `enum EntryKind` (`:1037`), `trait WalkFs` (`:1062-1066`), `check_walk_root_ancestors` (`:1070`), `struct RealFs` (`:1110`), `type CollectedCampaign` (`:1112`), `impl WalkFs for RealFs` (`:1114`), `collect_campaign_files` (`:1137`), `collect_campaign_files_with` (`:1145`), `collect_campaign_files_and_paths_with` (`:1156`), `collect_into` (`:1207`), `collect_file_entry` (`:1261`); production callers `demo.rs:50`, `play.rs:54`, `combat_apply.rs:420,437`, `main.rs:1640,1678,1935,1979,2619`; tests in `main.rs:3456-3850`; no size/depth/entry caps (`read_file` is `fs::read`, `main.rs:1126-1128`).

## 7. Grants, controls and seats today

**Host grant shapes.** `ControlGrant { pub actors: Vec<EntityId> }` (`crates/crpg-server/src/host.rs:171-174`); `EntityDisclosure` per-entity/per-field flags (`:178-203`); `DisclosureGrants { entities, abilities, encounters, turn_round, encounter_end, turn_state }` (`:205-221`); `EntityFactGrant` (`:245-258`); `FactGrants { entities, encounter, host }` (`:260-269`). Bound sessions store the control list and grants (`struct Session` fields `control`, `grants`, `map`, `reverse` used in `blank_session` `host/bindings.rs:116-152`); `normalize_control` (`host/grants.rs:35`), `normalize_grants` (`:45`), `plan_map` (`:115`) validate and build each session's entity map (`bind` at `host/bindings.rs:54-97`; `bind_v3_peer` `:161-201`; `bind_v4_peer` `:205-250`).

**Dedicated server: no creatures from content.** The dedicated binary takes hand-typed runtime `EntityId`s only. `InvitationEntry` (`crates/crpg-server/src/main.rs:214-226`) carries `control: Vec<EntityId>` (`:219`) and `grants: GrantsEntry` (`:221`, struct `:292-308`, including `entities: Vec<EntityGrantEntry>` with `entity: EntityId` `:313-336`), plus optional `facts`/`rights` for movement (`:222-225`). Conversions `From<EntityGrantEntry> for EntityDisclosure` (`:358-374`), `From<GrantsEntry> for DisclosureGrants` (`:376-387`), `From<FactsEntry> for FactGrants` (`:389-416`), `From<RightsEntry> for PauseRights` (`:418-425`). The invitation loop builds `ControlGrant { actors: entry.control }` (`:709-711`) and `Entry::Combat(Invitation { credential, control, grants })` or `Entry::Movement(V4Invitation { ... })` (`:713-736`); `Invitation`/`V4Invitation` definitions are `crates/crpg-server/src/quic.rs:90-111`. On a client hello the adapter binds with `record.control.clone(), record.grants.clone()` (`quic.rs:1523` for v4, `1541/1548` for snapshot/peer). The dedicated path loads no campaign and starts no encounter: `serve` loads only the save (`main.rs:763`); its config has `campaign_id`/`campaign_version` (`:187-190`) but no campaign directory, and `players` is not read (`grep -rn "\.players\|players:" crates/crpg-server/src --include=*.rs` → no matches). The AI file maps `entity -> SideId` (`main.rs:338-356`, `740-753`).

**Embedded `crpg-godot`: creatures from the encounter document, sides from display text.** `BridgeCore::open_prefix` walks the campaign (`core/mod.rs:907`, `authority.rs:272`) and `load_campaign` (`mod.rs:920`), validates (`:926`), builds the page interpreter (`:932-940`); the encounter is the argument or `first_encounter(&loaded)` (`mod.rs:942-950`; `first_encounter` is first `Document::Encounter` in document order, `authority.rs:691-699`); `SpecParts::load(&loaded, encounter)` (`mod.rs:967`; `authority.rs:763-812` builds ruleset/abilities/outcome_tables/placements/creatures/effects with **no placement overrides**: raw placement prefab used and `creatures` keyed by prefab id, `authority.rs:786-810`); `history.start_encounter_in_mode(&parts.spec(encounter), mode)` (`mod.rs:976`; `spec()` sets `hostility: None`, `authority.rs:818-830`); `bound: Vec<(EntityId, Ulid)>` from `history.world().combatants()` placements (`mod.rs:979-984`); `check_binding(&bound, &participants)` (`:990`). `presentation = Presentation::from_loaded(&loaded)` (`:994`; `authority.rs:374-449`); `chosen_side` is the caller's `player_side` string or, when empty, `presentation.combatant(bound[0].placement).1` (`mod.rs:995-1012`); `player_actors` are bound entities whose display-text side equals `chosen_side`, all others `npc_actors` (`:1022-1030`). Disclosure `grants(&bound, &ruleset_abilities(&loaded, encounter.ruleset), encounter.id)` (`:1017-1021`; `authority.rs:647-675`: every bound entity present/health/spawn/despawn/died/action_actor/action_target/action_outcome/action_damage/turn_start true). v2 binds `player_actors`/`npc_actors` via `bind_snapshot_peer`/`bind_peer` (`mod.rs:643-662`). v4 additionally builds `facts` only when `own_pools` (pools-only fact grant on `player_actors`, else `FactGrants::default()`, `:772-790`) and uses the caller's `rights` (`:791-799`). Neither reads `players` (`grep -rn "\.players\|players:" crates/crpg-godot/src --include=*.rs` → no matches) or `crpg-game`.

**The data `players` field and its readers.** `Campaign.players: Option<Vec<PlayerSlot>>` (`crates/crpg-data/src/document.rs:44`, default None, skip if absent); `PlayerSlot { pub slot: String, pub controls: Vec<Ulid> }` (`:50-58`); bounds `MAX_PLAYER_SLOTS = 64`, `MAX_SLOT_PLACEMENTS = 1024`, `MAX_SLOT_ID_BYTES = 32` (`:60-65`). Readers:

- `crates/crpg-data/src/document.rs:662-703` `validate_campaign_local`: non-empty, <=64 slots, slot name grammar/unique, <=1024 controls per slot, no placement in two slots.
- `crates/crpg-data/src/validation.rs:1794-1835` `walk_seats`: a slot controlled placement whose prefab resolves to Item/Prop pushes `SeatNotCreature` at `/players/{s}/controls/{c}`.
- `crates/crpg-data/src/inventory.rs:949-955`: `/players/{s}/controls/{c}` reference-kind mapping.
- `crates/crpg-data/src/runnable.rs:23-32` `SeatPlan<'a> { Authored(&'a [PlayerSlot]), Implicit { encounter: Ulid }, Missing }`; `seat_plan(campaign)` (`:381-397`) returns Authored when `players` is present, else Implicit for the entry-area start encounter (`engage.is_none()`, first in `entry_area_encounters`) else the first entry-area encounter, else Missing; `validate_runnable` emits warning `implicit_seat_plan` at `/players` (`:453-464`) or error `missing_seat_plan` at `/players` (`:465-475`). `entry_area_encounters`/`start_encounter` are at `runnable.rs:330-370`.
- `crates/crpg-game/src/seats.rs:32-99`: `Seats::from_loaded` calls `crpg_data::seat_plan(loaded)` (`:36`), copies Authored slots (`:43-52`), or for Implicit finds the encounter document and the first participant's placed creature (`:53-85`) and controls participants matching the first's faction (or no faction + same prefab when the first has no faction) (`:72-82`), slot id `IMPLICIT_SLOT = "player"` (`:11`); stores `implicit: Some(encounter)` (`:91`). `Seats` is not read outside `crpg-game` except `crates/crpg-testkit/tests/game_definition.rs:360-386`.
- Tests: `crates/crpg-data/tests/seat_plan.rs` (`players_round_trip` `:212`, `players_ids_are_checked` `:307`, `seat_plan_sources` `:406`, all shipped campaigns have no players `:157-161`); `crates/crpg-data/tests/runnable.rs:1378,1411`; `runnable_contract.rs:1080,1114`; `crates/crpg-data/tests/schema_drift.rs:237` pins campaign key set including `players`.
- No `crpg-server`, `crpg-godot` or `crpg-cli` reader exists (`grep -rn "\.players\|players:" crates/crpg-server/src crates/crpg-godot/src crates/crpg-cli/src --include=*.rs` → no matches).

## 8. The AI driver

**Files and items.**

- `Host::drive_ai(&mut self, sides: &crpg_ai::Sides, actors: &[EntityId], budget: AiBudget) -> Result<AiReport, HostError>` — `crates/crpg-server/src/host/ai.rs:85-137`; `AiBudget { decisions_per_turn, actors_per_drive }` (`:20-31`), `MVP_AI_BUDGET = {16, 8}` (`:24-27`), `AiStep` (`:34-58`), `AiReport` (`:61-69`), private `AiTurn` (`:72-79`). It calls `crpg_ai::decide(world, head, sides, mesh)` for turn-based head (`:218`) and per real-time actor (`:254`); maps decisions through host operations (`host_action`, `host_move`, `move_to`, `halt`); one turn-based decision per call (turn cap 16, `drive_turn_based` `:180`, `drive_real_time` `:232`); `Closed` first (`:91-93`); `None` mesh unless `HostNav` bound.
- `Hosting::drive_ai(&mut self, now_ms: u64) -> Result<(), Self::Error>` — `crates/crpg-server/src/run.rs:46`; `HostLoop::run_cycle` calls `intake`, then `hosting.drive_ai(now_ms)` (`run.rs:186-190`), then `advance`, `deliver`, `retire_captures`. `HostLoop` runs at `TICK_PERIOD_MS = 50` (`run.rs:31`) by default (`HostLoop::new` `:133-146`), on the runner thread: dedicated `runner::spawn(HostLoop::new(hosting, START_MS), SystemClock::starting_at(START_MS))` (`main.rs:836-840`); embedded v4 `spawn(HostLoop::new(local, 0), clock)` (`crpg-godot/src/core/mod.rs:874`). The loop never reads pause (AGENTS trap).
- `host::ai` hook types: `pub type AiHook = Box<dyn FnMut(&mut Host, u64) -> Result<(), HostError> + Send>` (`run.rs:238`); `LocalHost` field `ai: Option<AiHook>` (`run.rs:343`), setter `LocalHost::set_ai` (`run.rs:397`), stage impl `drive_ai` calls hook (`run.rs:659-664`). Embedded `LocalHost::set_ai(Some(ai_hook))` at `crpg-godot/src/core/mod.rs:873`.
- `pub type QuicAiHook = Box<dyn FnMut(&mut QuicHost, u64) -> Result<(), QuicHostError> + Send>` (`run.rs:870`); `QuicHosting::set_ai` (`run.rs:898`), `QuicHosting`'s `drive_ai` calls hook (`run.rs:934-939`). Dedicated binary installs `QuicAiHook` calling `quic.drive_ai(&sides, &controlled, MVP_AI_BUDGET)` (`main.rs:821-827`). `QuicHost::drive_ai(&mut self, sides: &crpg_ai::Sides, actors: &[EntityId], budget: AiBudget) -> Result<AiReport, QuicHostError>` is a trusted pass-through (`quic.rs:2734-2748`), `Poisoned` first.
- `ServerAiHook` in `crates/crpg-godot/src/core/authority/v4.rs:182-239`: fields `npc: PeerHandle`, `sides: Sides`, `actors: Vec<EntityId>`, `pacer: AiPacer`, `gate: AiGate`; constructors `new(npc, sides, actors)` (`:192-200`, `TurnOnly`) and `any_mode(...)` (`:203-211`, `AnyMode`); `run(&mut self, host: &mut Host, now_ms: u64)` (`:217-233`): `Closed` check, drains `take_delivery_entries(npc)` and acknowledges the last, gate is `!host.legal_intents(npc)?.is_empty()` (`:226`) or `host.ai_due(&self.actors)` (`:227`), pacer step, then `host.drive_ai(&self.sides, &self.actors, MVP_AI_BUDGET)?` (`:230`), report discarded; `into_hook` boxes it (`:236-238`). `ai_sides(rows: &[(EntityId, String)]) -> Result<Sides, Fault>` (`:155-170`) numbers distinct display-text side strings ascending from `SideId(0)`.
- `AiPacer { due: Option<u64> }` (`v4.rs:124-150`): `step(now_ms, ai_turn) -> bool` (`:133-149`) arms one `AI_STEP_DELAY_MS = 600` (`:120`) ahead when it is the AI's turn, fires once and disarms when `now_ms >= due`; not AI's turn disarms.
- `NpcHook` in `crates/crpg-godot/src/core/authority/v4.rs:55-117`: the peer-NPC driver for v4, not `drive_ai`; holds `npc: PeerHandle`, `sides: BTreeMap<NetId, String>`, `next_seq`, `pacer: NpcPacer` (`:55-60`); `new` (`:64-71`); `run` (`:77-111`): `Closed`, drains/acks NPC delivery, reads `legal_intents`, `NpcPacer::step(now_ms, !options.is_empty(), false)` (`:87`), `choose_npc(&options, &self.sides)` (`:89`; `authority.rs:34-52`), encodes an `IntentFrame` and `host.ingest(self.npc, &bytes, now_ms)` (`:91-108`); `into_hook` (`:114-116`). `NpcPacer { due: Option<u64> }` (`authority.rs:112-133`), `NPC_ACTION_DELAY_MS = 600` (`authority.rs:31`), `step(now_ms, has_options, inflight)` fires one intent when armed and due, disarms on no options/inflight.
- v2 embedded NPC in `crates/crpg-godot/src/core/authority.rs`: `Authority::step` (`:508-...`) drains player bytes, then drives the NPC at most once per poll with `legal_intents` + `self.pacer.step(now_ms, ...)` + `choose_npc` (`:525-560`); `Authority` holds `npc_sides: BTreeMap<NetId, String>` (`:467`) and `pacer: NpcPacer` (`:473`).

**Who calls what and when.** Embedded v4 `mod.rs:820-848` chooses the hook by `NpcDriver`: `ServerAiAnyMode` → `ServerAiHook::any_mode(npc, sides, npc_actors).into_hook()` (`:830`), `ServerAi` → `ServerAiHook::new(npc, sides, npc_actors).into_hook()` (`:843`), otherwise `NpcHook::new(npc, npc_sides).into_hook()` (`:847`); passes it to `LocalHost::set_ai` (`:873`). `sides` is built by `ai_sides` from `prefix.presentation.combatant(placement).1` display strings (`mod.rs:822-845`). The hook runs once per `HostLoop` cycle via `Hosting::drive_ai` (`run.rs:188`, `run.rs:659-664`). The dedicated binary builds `sides`/`controlled` from the JSON AI file (`main.rs:739-753`) and installs `QuicAiHook` (`main.rs:821-827`) on `QuicHosting` (`:819`); the hook runs once per cycle through `QuicHosting::drive_ai` (`run.rs:934-939`), calling `QuicHost::drive_ai` (`quic.rs:2737`). `Host::drive_ai` itself is called only by `ServerAiHook::run` (`v4.rs:230`) and `QuicHost::drive_ai` (`quic.rs:2747`); `grep -rn "drive_ai(" crates/ --include=*.rs` also finds test call sites only. `Host::ai_due(&self, actors: &[EntityId]) -> bool` (`host/ops.rs:160`) and `Host::awaiting_orders(&self) -> Vec<EntityId>` (`host/ops.rs:125`) are the gate reads; `fight_is_live` gates real-time decisions inside `drive_ai` (`host/ai.rs:145`). `crpg-godot`'s `Walk.gd` is not on the server AI: `ServerAiHook` is installed in `open_v4_guarded` and the loop runs it; F0m-1 moves the driver into `crpg-server`.

## 9. Save header

**Type and version constants** (`crates/crpg-server/src/save.rs`): `HOST_SAVE_KIND: PayloadKind = HostCkpt` as ASCII `HOSTCKPT` (`:38-41`), `HOST_SAVE_VERSION: u32 = 1` (`:43`), `ENGINE_VERSION = env!("CARGO_PKG_VERSION")` (`:45`), `MAX_VERSION_TEXT_BYTES = 64` (`:47`), `HOST_SAVE_FIXED_BYTES = 22` (`:49`), `MAX_HOST_SAVE_HEADER_BYTES = 150` (`:51`), offsets `CAMPAIGN_ID_AT = 4` (`:54`), `CV_LEN_AT = 20` (`:56`), `CV_AT = 21` (`:58`). Layout (module docs `:1-28`): 4-byte LE version, 16-byte big-endian campaign id, 1-byte campaign-version length + text, 1-byte engine-version length + text, then checkpoint bytes verbatim. `SaveIdentity { campaign_id, campaign_version }` (`:89-93`), `LoadedSave { host, engine_version }` (`:98-103`), `SaveError` (`:107-131`: `InvalidIdentity`, `TooLarge`, `Malformed`, `UnsupportedVersion { version }`, `CampaignMismatch`, `CampaignVersionMismatch`, `Checkpoint(CheckpointError)`, `Persist(FileError)`).

**Writer.** `encode_host_save(identity: &SaveIdentity, checkpoint: &[u8]) -> Result<Vec<u8>, SaveError>` (`:165-190`): validates version text, checks `checkpoint.len() <= MAX_PAYLOAD_BYTES - header_len` (`:171-176`; `TooLarge`), writes version (`:179`), campaign id (`:180`), cv length/text (`:181-183`), ev length/text (`:184-186`), checkpoint verbatim (`:187`). `save_host_file(path: &Path, host: &Host, identity: &SaveIdentity) -> Result<(), SaveError>` (`:272-284`): identity check, `host.save_checkpoint()?` (`:278`), `encode_host_save` (`:280`), `crpg_persist::save_file(path, HOST_SAVE_KIND, &payload)` (`:283`).

**Reader.** `decode_host_save(payload: &[u8], expected: &SaveIdentity, new_incarnation: u64, now_ms: u64) -> Result<LoadedSave, SaveError>` (`:196-269`): expected identity check (`:198-202`), payload cap (`:204-206`), payload shorter than 4 → `Malformed` (`:209-211`), **any version != 1 → `UnsupportedVersion { version }` before any layout assumption** (`:213-220`), header structural checks (`:222-252`), campaign id mismatch → `CampaignMismatch` (`:255`), campaign version mismatch → `CampaignVersionMismatch` (`:258`), then `load_checkpoint(&payload[header_len..], new_incarnation, now_ms)?` (`:262`), engine text recorded, never enforced (`:264-269`). `load_host_file(path, expected, new_incarnation, now_ms)` (`:287-298`): identity first, `crpg_persist::load_file(path, HOST_SAVE_KIND)?`, then `decode_host_save`. `load_checkpoint` rejects checkpoint versions other than `CHECKPOINT_VERSION = 1` (`checkpoint.rs:54`) or `CHECKPOINT_VERSION_HOST_RECORDS = 2` (`checkpoint.rs:56`, `:528`) with `CheckpointError::UnsupportedVersion { version }`; `SaveError::Checkpoint` wraps it. `LoadedSave` carries the saving build's `ENGINE_VERSION` only as data; mismatch is not refused (`save.rs:264-269`, test `host_save.rs:781-803`).

**Tests and goldens pinning it** (`crates/crpg-server/tests/host_save.rs`): `payload_layout_matches_hand_built_bytes` (`:758`) pins exact bytes `01000000 0102030405060708090a0b0c0d0e0f10 0d 312e322e332d72632e312b6237 ...` (`:760-765`), `MAX_HOST_SAVE_HEADER_BYTES == 150` (`:772`), verbatim checkpoint tail (`:773-774`); `engine_version_is_valid_and_recorded` (`:781`); `file_bytes_equal_encoded_envelope` (`:805`, envelope kind bytes at `:819-820`); `resave_after_load_differs_only_in_incarnation` (`:829`) and `older_save_resumes_from_its_own_point` (`:704`); `identity_validation` (`:860`); `payload_cap_boundaries` (`:917`, header len calculation `:920`); `header_refusals` (`:950`: every strict prefix `Malformed` `:957-961`, header-only `CheckpointError::Malformed` `:962-967`, versions `0, 2, u32::MAX` and `version_2_cv_len_0` → `UnsupportedVersion` `:969-983`, length/version-alphabet refusals `:985-1041`); `identity_refusals` (`:1051`: `CampaignMismatch`/`CampaignVersionMismatch` `:1059-1087`); `envelope_refusals_pass_through` (`:1092`); `checkpoint_refusals_pass_through` (`:1171-1200`); `error_display_strings_are_pinned` (`:1289-1312`); `HOST_SAVE_VERSION == 1` assertion at `:1347`. Other pinning tests: `crates/crpg-server/tests/dedicated_smoke.rs:1115` (quit save loads), `:383-434` embedded save runs dedicated; `crates/crpg-server/tests/host_pages.rs:404-411` and `host_pages_contract.rs:955-957`, `host_script_state.rs:151-160`; `crates/crpg-persist/tests/envelope.rs:204-211` uses `HOSTCKPT` as a PayloadKind sample. No stored save golden file exists; `find crates campaigns -name "*.golden"` lists only sim/testkit combat/replay goldens.

## 10. Bounds, nav and presets

**Bounds.** Authored bounds are `Area.bounds: Bounds` (`crates/crpg-data/src/document.rs:124`); `compile` copies them into `GameDefinition.area_bounds` by area id (`crates/crpg-game/src/compile.rs:156-158`, `definition.rs:159-161`); nothing outside `crpg-game` reads `area_bounds` (section 5). Today a host gets bounds from two operator/source places: the dedicated binary's config `area: Option<AreaConfig>` (whole world units `[i32;3]`, range `-32768..=32767`, `crates/crpg-server/src/main.rs:192,202-210,650-655`) converted with `Fx16_16::from_int` and bound via `host.bind_area_bounds(corner(area.min), corner(area.max))` (`main.rs:779-783`); the embedded v4 open reads the area of `participants[0]`'s placement through `encounter_bounds(&prefix.loaded, &parts, &prefix.participants)` (`crates/crpg-godot/src/core/mod.rs:730-733`; `crates/crpg-godot/src/core/authority/v4.rs:26-52`, `area.bounds.min/max` `:51`) and calls `host.bind_area_bounds(min, max)` (`mod.rs:755`). Missing placement/area is `25` `START_FAILED` `"encounter area missing"` (`v4.rs:31-34`). Embedded v2 open binds no bounds and no nav (`mod.rs:628-662`).

**Nav.** `Host::bind_area_bounds` bakes `area_mesh(min, max)` and delegates to `Host::bind_nav_mesh` (`crates/crpg-server/src/host/movement.rs:66-76`); `bind_nav_mesh` computes `NavRevision::of_bytes(mesh.to_canonical_bytes())` (`:32`), calls `history.bind_nav(revision)` (`:33-36`), places off-mesh movers at `nearest_on_mesh` ascending `EntityId` (`:37-52`), stores `nav: Some(HostNav { mesh, revision })` (`:53`); `nav_revision()` (`:80-82`). Direct `bind_nav_mesh` callers in production: only `bind_area_bounds` (`movement.rs:75`); tests at `quic.rs:3848`, `run.rs:1123`, `host/tests/g18_move_round_survivors.rs:41`, `host/tests/g24_intent_vocabulary_contract.rs:513`, etc. `Host` starts `nav: None` in `assemble` (`host.rs:1157`) and after restore (`restore` does not set it, `host.rs:1168-1187`; doc comment `:1086-1088`); AGENTS trap says mesh is not saved and a restored host must bind it again. `Host::drive_ai` passes `Some(&self.nav.mesh)` only when bound (`host/ai.rs` mesh choice; trap). No `bind_nav_mesh` call in `crpg-godot` or `main.rs`.

**Presets.** `HostSettings { initial_mode, auto_pause, turn_timer_ms, fight_mode }` (`host.rs:470-483`); `single_player()` = `{ TurnBased, SINGLE_PLAYER_AUTO_PAUSE_BITS (0x19), None, TurnBased }` (`:487-495`; bits constant `:465`); `multiplayer()` = `{ TurnBased, AutoPauseToggles::default(), None, TurnBased }` (`:498-505`); `Default` is `multiplayer()` (`:509-511`). Every `Host` is assembled with `settings: HostSettings::multiplayer()` (`host.rs:1153`), including `restore` (`host.rs:1175`), and settings are never saved/hashed/checkpointed (doc `host.rs:467-469`). `set_settings` validates non-zero timer, records `now_ms`, disarms/observes timer on change, publishes (`host/pacing.rs:34-52`). Production callers: embedded v4 only sets `fight_mode: EncounterMode::RealTime` with `..host.settings()` when `NpcDriver::ServerAiAnyMode` (`crpg-godot/src/core/mod.rs:758-766`); the dedicated binary never calls `set_settings`; no production caller of `HostSettings::single_player()` exists (`grep -rn "HostSettings::single_player" crates/ apps/ --include=*.rs` returns only tests `crates/crpg-server/tests/host_pause.rs:352`, `host_rt_fight.rs:709`). Tests pin restored/loaded hosts to `multiplayer()` (`host_pause.rs:551,606`) and default equality (`host_pause.rs:365`).

## 11. Dependencies

**`crates/crpg-server/Cargo.toml`** (`:16-56`): `crpg-ai` (`:23`), `crpg-core` (`:24`), `crpg-nav` (`:27`), `crpg-net` (`:28`), `crpg-net-quic` (`:31`), `crpg-persist` (`:34`), `crpg-script` (`:38`), `crpg-sim` (`:39`), `serde` (`:40`), `serde_json` (`:41`), `blake3` (`:46`), `ctrlc = "=3.5.2"` (`:52`), `rustls-pki-types = "1.15.1"` (`:56`). No `[dev-dependencies]` and no `crpg-game` edge. `crpg-persist` is already present (`:34`); `crpg-game` is **not** (`grep -n "crpg-game" crates/crpg-server/Cargo.toml` → no matches). `crpg-server/AGENTS.md:...` states no `crpg-data` edge; `crpg-game`'s lib re-exports `campaign_document_path` and `CAMPAIGN_LIMITS` so a `crpg-game` edge supplies them without `crpg-data`.

**`tools/lint/deps.py` `ALLOWED` rows.** `crpg-server` row `("crpg-server", (None, {"crpg-godot", "crpg-edit"}))` at `tools/lint/deps.py:72`: `None` means any workspace crate allowed, with `crpg-godot` and `crpg-edit` excluded; so **yes**, both `crpg-game` and `crpg-persist` are allowed by the lint row. `crpg-game` row is exactly `{"crpg-core", "crpg-data", "crpg-rules", "crpg-sim", "crpg-script"}` (`deps.py:55`); `crpg-persist` row `{"crpg-core", "crpg-data", "crpg-sim"}` (`deps.py:63`). `IO_FREE_CRATES` includes `crpg-game` (`deps.py:86-88`) and `crpg-script` (`:88`); `check_io_free` enforces it (`:257-272`). `crpg-server` is not an I/O-free crate (it owns `save.rs`/`main.rs`). `check_unsafe` requires `#![forbid(unsafe_code)]` in `src/lib.rs` and `src/main.rs` (`deps.py:275-296`; present `lib.rs:1`, `main.rs:1`). Determinism lint scans `crpg-game` with `both` rules + `no-f64-crates` (`tools/lint/determinism.py:69-81,276-280`); `crpg-server` is not in `CRATES` (`determinism.py:69`).

## 12. Guards and goldens

- **Dependency and crate lints:** `tools/lint/deps.py:55` (`crpg-game` allowed row), `:72` (`crpg-server` row), `:86-88` (`IO_FREE_CRATES`), `:257-272` (`check_io_free`), `:275-296` (`check_unsafe`); `tools/lint/determinism.py:69-81,276-294`. Self-tests `tools/lint/test_deps.py`, `tools/lint/test_determinism.py`.
- **Crate source guards:** `crates/crpg-game/tests/source_guard.rs:29-46` forbids `std::fs`, `std::net`, `std::process`, `std::io`, `File::`, `TcpStream`, `env::var` in `crpg-game/src`; `crates/crpg-game/tests/reexports.rs:9-24` pins `CAMPAIGN_LIMITS`, `campaign_document_path`, `DataError`, `ENGINE_VERSION`; `crates/crpg-game/src/digest.rs:108-232` pins the 23-kind digest split and `CONTENT_DIGEST_TAG` (`:11`); `crates/crpg-game/tests/compile.rs` and `compile_contract.rs` (digest framing, entry, bounds, variables, equality); `hostility_spec*.rs`; `interpreter_build.rs`; `operations.rs`; `overrides*.rs`; `tables*.rs`.
- **Server source-rule fences:** `crates/crpg-server/tests/run_source_rules.rs:152` (`source_rules`: no `Instant`, `SystemTime`, `thread::`, `sleep`, `recv_timeout`, `UdpSocket`, `TcpListener` outside `runner.rs`; `run.rs` also no `.recv()`, `.send(`, `crpg_ai`, `HashMap`, `HashSet`), `:184` (walk covers tree), `:209` (`host.rs` ends with `#[cfg(test)] mod tests;`), `:245` (host split files present), `:292` (production `host/` children have no glob `use`); `run_loop.rs:1026` (same tokens in `run.rs`); `host_pages.rs:1316` and `host_pages_contract.rs:1912` (`pages.rs` tokens). `crpg-server/src/lib.rs:1` and `main.rs:1` forbid unsafe.
- **Save header golden and pins:** `crates/crpg-server/tests/host_save.rs:758-779` (exact hand-built header bytes and 150-byte max header), `:917-946` (payload cap), `:950-1048` (`UnsupportedVersion`/`Malformed` precedence), `:1347` (`HOST_SAVE_VERSION == 1`); `crates/crpg-server/src/save.rs:171-176` (header shares 16 MiB payload cap; AGENTS trap), `:8-28` (documented byte layout). Any new header form must keep reading v1 (`save.rs:213-220`), and changing `CONTENT_DIGEST_TAG`/framing invalidates saves (`crpg-game/src/digest.rs:7-10`).
- **Dedicated binary surface pins:** `crates/crpg-server/tests/server_binary.rs:33-34` `USAGE`; `:365-370` start-line template; `:395` `help_and_version`; `:427-467` `usage_errors` (including `--unbound-pages` cases); `:488-569` `quest_progress_refuses_the_start` (exact `pages` error line `:491-493`, stage order, sidecar spent); `:572-593` `no_quest_progress_starts_with_pages_unbound` (`pages=unbound` token); `:595-620` `unbound_pages_flag_starts_and_keeps_the_quests`; `:830` `serves_logs_and_saves_on_quit`; `:930` `end_of_input_keeps_serving`; `:959` `area_binds_before_serving`; `:1076` `signals_stop_and_save`; `:1467` `failed_save_exits_one`. `crates/crpg-server/tests/dedicated_smoke.rs:185,765` start-line tokens, `:626,1115` save/load; `server_binary_movement.rs:323` start-line; `host_script_state.rs:281-344` `quest_count`. Changing exit codes or start/error line text is a contract change for T041 smokes (`crates/crpg-server/AGENTS.md:28-50` binary surface).
- **AI and pause/settings pins:** `crates/crpg-server/tests/host_pause.rs:352-365` presets and `Default`; `:551,606` restored/loaded settings are `multiplayer()`; `run_dedicated.rs:627` `fa_3_drive_ai_passes_the_budget_through`, `:716` `fa_7_the_ai_hook_runs_once_per_step`, `:748` `fa_8_the_ai_hook_error_is_the_loop_error`, `:771` `fa_9_set_ai_none_clears_the_hook`; `host_ai.rs`, `host_ai_contract.rs` drive-AI behavior; `run_loop.rs`/`run_loop_contract.rs`/`run_loop_v4.rs` cycle order.
- **Target pins of relations and data:** `crates/crpg-data/tests/runnable.rs:948-970` `faction_relations_row_owner` (exact `"no run time reads faction relations yet; owner: F0l"`) and `:1314` full table; `crates/crpg-data/tests/runnable_contract.rs:1039`; row itself `crates/crpg-data/src/runnable.rs:301-304`; `crates/crpg-data/tests/seat_plan.rs` and `schema_drift.rs:237` (`players` key).
- **Cross-layer `crpg-game` test:** `crates/crpg-testkit/tests/game_definition.rs:57-75` (all four shipped campaigns walk + compile, digest distinct `:78-104`), `:223-277` `definition_specs_start_like_today` compares `GameDefinition::spec_tables` against a private `SpecParts` copy (`:147-221`), `:345-395` `implicit_seats_keep_todays_grants` compares `Seats` against a `BridgePresentation` copy (`:281-343`). These copies will drift if `crpg-game` or the bridge changes.
- **Embedded bridge source rules and refusal test:** `crates/crpg-godot/tests/source_rules.rs:83-156` (core has no engine/clock/bare-`core`; `mod.rs` first attribute; `authority.rs` must contain `crpg_server` and `EntityId`), `source_rules_v4.rs:40-52` (`client_v4.rs` never names authority; `authority.rs` contains `crpg_server`/`EntityId`), `source_rules_smooth.rs:40-62`; walker refusal test still in godot `crates/crpg-godot/src/core/authority/tests.rs:389`; `crpg-godot` embedding tests open through `BridgeCore`/`Host` constructors.
- **Constructor call surface:** 349 `Host::*`/`load_*` call sites in 58 files (section 3); changing `Host::new`/`from_history`/`restore` signatures or `Host::load_host_file` signature touches them plus `crates/crpg-server/tests/support/quic_host_rig.rs:535`, `crates/crpg-server/src/quic.rs` test module, `run.rs` test module and `crates/crpg-testkit/tests/support/headless.rs:307,1207`.
- **Stored goldens in the tree (none server-side):** `crates/crpg-testkit/goldens/combat_basic_*`, `replay_basic_*`, `srd_lite_*` (6 target-scoped files) and `crates/crpg-sim/tests/goldens` (history/movement/operation/surface); no save or authority-hash golden file exists outside those. `crpg-testkit/tests/replay_golden.rs` verifies replay goldens; `crates/crpg-server` tests compare authority hashes in-process (e.g. `host_capture.rs:1962,2056,2416`, `host_pages.rs:619-721`, `host_save.rs:731-751`).

## 13. Risks

- ADR A3.4 line cites have drifted from base: `restore` is `host.rs:1168-1187` (ADR says `host.rs:1100–1125`, `docs/adr/0039-crpg-range-and-scope.md:1118-1120`), `bind_event_pages` is `host.rs:1227-1231` (ADR `:1124` says `host.rs:1165–1169`), presets are `host.rs:487/498` (ADR `:1222-1223` says `host.rs:513/:524`), and runtime id-file code is `main.rs:214-226, 702-737` (ADR `:1168` says `main.rs:181–195`).
- Registry construction is split between F0e and F0l: `Host::assemble` builds `OperationRegistry::builtins()` and T195 says the registry is "built in `assemble`, never replaced" (`tasks/T195.md:128-131, 267-269`; `host.rs:1134`), while the F0l row says `attach` builds the operation registry (`docs/adr/0039-crpg-range-and-scope.md:1811`, A3.4 `:1114-1116`) and T195's manager edits add "a constructor that takes it" (`tasks/T195.md:128-131`).
- No `crpg-server -> crpg-game` manifest edge exists (`crates/crpg-server/Cargo.toml:16-56`; allowed by `tools/lint/deps.py:72`; `crates/crpg-game/AGENTS.md:28` says F0l adds it), and `crpg-server` has no `crpg-data` edge (`crates/crpg-server/AGENTS.md:237-260` allowed dependencies); the walker inputs must come through `crpg-game` re-exports (`crates/crpg-game/src/lib.rs:18-21`).
- `crpg-server`'s public surface is seven modules with no glob, and changing any public signature needs an ADR (`crates/crpg-server/AGENTS.md:15-19`; `src/lib.rs:8,43-52`); `serve` is private in the binary (`main.rs:647`) and `Host::restore` is `pub(crate)` (`host.rs:1168`).
- `Host` has no `start`/`attach` (`grep -rn "fn attach\|fn start(" crates/crpg-server/src` finds none on `Host`); `checkpoint::load_checkpoint` returns a `Host` already assembled/paused (`checkpoint.rs:215-224`, `host.rs:1177`).
- `Host::from_history` refuses a non-empty sim journal (`host.rs:1124-1126`), so a `start` that begins an encounter must follow the `acknowledge(last_sequence)` route godot uses (`crates/crpg-godot/src/core/mod.rs:1014-1016`).
- `Host::bind_event_pages` takes `Interpreter` by value (`host.rs:1227-1231`) and `Interpreter` is not `Clone` (`crates/crpg-script/src/interpreter.rs:285`); `GameDefinition::build_interpreter` makes a fresh one (`crates/crpg-game/src/definition.rs:221-231`), and no caller outside `crpg-game` calls it yet (`grep -rn "build_interpreter" crates/`).
- `GameDefinition::operations().declared_signatures()` returns only declared rows (`crates/crpg-game/src/operations.rs:106-112`); `OperationRegistry::new` refuses `TooManyOperations` (`crates/crpg-sim/src/operation/registry.rs:100-105`) and `SignatureWithoutHandler` (`:138-148`), and T194 asks F0l to decide declared-operation-without-handler (`tasks/T194.md:910-916`).
- `Host::drive_ai` still takes caller-supplied `&crpg_ai::Sides` and `actors` (`crates/crpg-server/src/host/ai.rs:85-89`) with no pacing inside (`host/ai.rs`), while godot supplies `ai_sides` from display strings (`crates/crpg-godot/src/core/authority/v4.rs:155-170`) and `AiPacer` 600 ms (`v4.rs:120-149`); T183 manager edit says F0l takes `Sides::of_encounter(world)` and drops `ai_sides`/operator `sides` (`tasks/T183.md:1048-1051`).
- The dedicated binary's AI file supplies entity->side (`main.rs:338-356,739-753`) and there is no pacer in its hook (`main.rs:821-827`); the embedded v4 hook has `AiPacer` and gates by legal intents or `ai_due` (`crpg-godot/src/core/authority/v4.rs:124-149,225-231`), so AT24 parity is not met at base.
- Godot still chooses the player side by display text (`crates/crpg-godot/src/core/mod.rs:995-1012,1022-1030`) and `first_encounter` by document order (`mod.rs:942-950`; `authority.rs:691-699`), while the definition's `Seats` and `Relations` are not read there; AT16/AT30 parity requires the embedding half (F0m-1).
- Godot's spec carries `hostility: None` (`crates/crpg-godot/src/core/authority.rs:828`) while `GameDefinition::spec_tables()` now carries `Some(self.hostility)` (`crates/crpg-game/src/placed.rs:198`); the two paths diverge until the godot side moves.
- Godot's `SpecParts` does not apply placement overrides (`crates/crpg-godot/src/core/authority.rs:786-810`), whereas `crpg-game` applies `/stats/<k>` and `/faction` (`crates/crpg-game/src/placed.rs:81-108`) and `spec_tables` keys creatures by placement id (`placed.rs:153-173`).
- `Host::assemble` always sets `HostSettings::multiplayer()` (`host.rs:1153`), tests pin restored/loaded hosts to `multiplayer()` (`crates/crpg-server/tests/host_pause.rs:551,606`), and `single_player()` has no production caller; AT24 wants a restored+attached single-player host to keep its preset.
- The F0x pages guard is pinned by tests: `server_binary.rs:488-620` (exact `pages` error, stage order, `--unbound-pages`, `pages=unbound` start-line token), `dedicated_smoke.rs:185,765`, `server_binary_movement.rs:323`, `host_script_state.rs:281-344` (`quest_count`); removing the stage/flag/token as F0l's row requires (`docs/adr/0039-crpg-range-and-scope.md:1811`; `crates/crpg-server/AGENTS.md:44-50`) changes all of them.
- The dedicated binary's `Config` has `deny_unknown_fields` and fixed keys (`main.rs:175-200`); adding a campaign directory or start-vs-load mode is a config/surface change for T041 smokes and the binary tests (`server_binary.rs:395-467`).
- Save-header layout is hand-pinned (`host_save.rs:758-779`; `save.rs:8-28,49`), any version other than 1 is refused before parsing (`save.rs:213-220`), and the stored digest tag/framing is durable once saved (`crates/crpg-game/src/digest.rs:7-11`); the ADR requires a new header form carrying the digest with today's form still read and missing-digest stamps on next write (`docs/adr/0039-crpg-range-and-scope.md:1132-1138`, AT15 `:1955`).
- The header reduces the checkpoint payload ceiling (`save.rs:171-176`; `crates/crpg-server/AGENTS.md:420-424` save trap), and `MAX_HOST_SAVE_HEADER_BYTES == 150` is pinned (`host_save.rs:772`).
- `Host::authority_hash` is `history_hash` (`host.rs:1220-1222`) and many tests compare hashes in-process (`host_capture.rs:1962,2056,2416`, `host_pages.rs:619-721`, `host_save.rs:731-751`); F0l's save/attach and parity work must not move them (`docs/adr/0039-crpg-range-and-scope.md:872-878,1955-1956`).
- `CAMPAIGN_LIMITS` and `WalkLimits` are distinct with no conversion (`crates/crpg-data/src/loader.rs:8-27`; `crates/crpg-persist/src/walk.rs:84-93`), and the only example copies the four fields by hand (`crates/crpg-testkit/tests/game_definition.rs:34-40`).
- The `/relations` not_executed row still names owner `F0l` (`crates/crpg-data/src/runnable.rs:301-304`) and is pinned verbatim (`crates/crpg-data/tests/runnable.rs:948-970,1314`; `runnable_contract.rs:1039`); when the host starts reading relations that `crpg-data` row removal is outside the `crpg-server` crate cell of F0l.
- 349 constructor/load call sites in 58 files (section 3) touch `Host::new|from_history|restore|load_host_file|load_checkpoint`; changing signatures ripples across server, godot, testkit and every integration test (`crates/crpg-server/tests/*.rs`).
- `crpg-testkit`'s cross-layer test duplicates `SpecParts` (`crates/crpg-testkit/tests/game_definition.rs:147-221`) and `Presentation` (`:281-343`) from godot, so definition or bridge changes can leave the oracle copy stale.
- `crpg-game` has no `crpg-persist` edge and a source guard bans I/O (`crates/crpg-game/AGENTS.md:21-24`; `crates/crpg-game/tests/source_guard.rs:29-46`), and `IO_FREE_CRATES` names it (`tools/lint/deps.py:86-88`); campaign reading must stay in `crpg-persist` with bytes passed into `compile` (`crates/crpg-game/src/compile.rs:85-88`).
- `game_parity` does not exist anywhere at base (`grep -rn "game_parity" crates/ --include=*.rs` → no matches), and there is no `crpg-godot` per-target half or fixture; the stored goldens are only replay/combat/sim files (section 12).
- `Host::bind_area_bounds` bakes and replaces nav on each call (`crates/crpg-server/src/host/movement.rs:66-76`) and `GameDefinition::area_bounds` has no reader outside `crpg-game` (`section 5`), so bounds currently come from config (`main.rs:192,202-210,779-783`) or the v4 encounter area (`crpg-godot/src/core/authority/v4.rs:26-52`; `mod.rs:755`), while `restore`/`assemble` start `nav: None` (`host.rs:1157`).
- `crpg-server`'s `save` tests and `crpg-server/src/save.rs` are the only writer/reader of `HOSTCKPT`; `crpg-godot` has no save/load path (`crates/crpg-godot/AGENTS.md:262` trap: "no save or load today"), so AT15/AT24 server-half work has no embedded counterpart yet.

## Agent log
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T196-facts · Recorded the exact base-commit facts for the F0l host-bootstrap contract: ADR asks and manager edits, Host construction and call sites, the dedicated binary and F0x guard, GameDefinition's public surface and unread items, the walker, grants/seats, the AI driver, the save header, bounds/nav/presets, dependencies, guards and risks.
