# T197 — F0m-1 and F0m-2 facts: Godot embedding on the definition

## 1. Header

- Base commit: `git rev-parse HEAD` = `023e18632b7ff3d4814d76ac8d986d73c47b7592`; date: 2026-12-25 (UTC). `git status --short` was empty at the start.
- `wc -l` of every file under `crates/crpg-godot/src/` (`find crates/crpg-godot/src -type f | sort | xargs wc -l`), 28 files, 15,174 lines:

```text
   855 crates/crpg-godot/src/core/authority.rs
   579 crates/crpg-godot/src/core/authority/tests.rs
   340 crates/crpg-godot/src/core/authority/v4.rs
  1248 crates/crpg-godot/src/core/authority/v4/tests.rs
   641 crates/crpg-godot/src/core/authority/v4/tests/ai.rs
    80 crates/crpg-godot/src/core/authority/v4/tests/pages.rs
   462 crates/crpg-godot/src/core/authority/v4/tests/rt.rs
   822 crates/crpg-godot/src/core/authority/v4/tests/walk.rs
   353 crates/crpg-godot/src/core/authority/v4/tests/walk_approach.rs
   298 crates/crpg-godot/src/core/authority/v4/tests/walk_approach_tb.rs
   733 crates/crpg-godot/src/core/authority/v4/tests/walk_rt.rs
   743 crates/crpg-godot/src/core/client.rs
   746 crates/crpg-godot/src/core/client/tests.rs
   705 crates/crpg-godot/src/core/client_v4.rs
  1814 crates/crpg-godot/src/core/client_v4/tests.rs
   118 crates/crpg-godot/src/core/errors.rs
    69 crates/crpg-godot/src/core/errors/tests.rs
    92 crates/crpg-godot/src/core/link.rs
    71 crates/crpg-godot/src/core/link/tests.rs
  1414 crates/crpg-godot/src/core/mod.rs
   193 crates/crpg-godot/src/core/smooth.rs
   541 crates/crpg-godot/src/core/smooth/tests.rs
  1299 crates/crpg-godot/src/core/tests.rs
   252 crates/crpg-godot/src/core/tests/hostile.rs
   258 crates/crpg-godot/src/core/tests/pages.rs
     1 crates/crpg-godot/src/core/tests/pages_contract.rs
    15 crates/crpg-godot/src/lib.rs
   432 crates/crpg-godot/src/shell.rs
 15174 total
```

- Other files named by the brief: `crates/crpg-godot/Cargo.toml` (23 lines), `crates/crpg-godot/AGENTS.md` (300 lines), tests under `crates/crpg-godot/tests/` (`bridge.rs` 75, `source_rules.rs` 221, `source_rules_smooth.rs` 63, `source_rules_v4.rs` 53).
- The server side is **not built at this base**: `crates/crpg-server/Cargo.toml` has no `crpg-game` line (`grep -n "crpg-game" crates/crpg-server/Cargo.toml` → no output), `Host::{start,attach}`, `Bootstrap`, `BootstrapError` and `HostError::NotAttached` do not exist (`grep -rn "Bootstrap\|NotAttached\|fn attach\|fn start(" crates/crpg-server/src` → only unrelated `main.rs:147 Log::attach`, `quic.rs:968 QuicHost::start`, `run.rs:362 LocalHost::attach`), and `crates/crpg-server/tests/` has no `game_parity.rs`, `host_attach.rs`, `host_start.rs`, `host_ai_driver.rs`, `host_save_digest.rs` or `serve_library.rs`.


## 2. What the ADR and T196 ask

All quotes are verbatim, each prefixed with its line number in the source file.

**ADR-0039 row F0m-1** (`docs/adr/0039-crpg-range-and-scope.md:1813`) and **row F0m-2** (`:1814`):

```text
1813: | F0m-1 | **Godot embedding on the definition** (A3.3, A3.4, A3.7): the shared walker with A3.1's limits replaces its own; its walker, `SpecParts`, `NpcHook`, `first_encounter` and the display-text side rule go; the single-player preset; `Walk.gd` on the server AI; the embedding half of `game_parity` (a per-target golden). AT16 (embedding half), AT22 (no private walker) | C | `crpg-godot` | 15.2 | F0l, F0k |
1814: | F0m-2 | **Godot single-player save and load through `attach`** (R1 F10). AT24 (embedding half) | C | `crpg-godot` | 15.2 | F0m-1 |
```

**Acceptance rows** (`docs/adr/0039-crpg-range-and-scope.md:1957`, `:1963`, `:1965`):

```text
1957: | AT16 | `game_parity`: embedded and dedicated hostings end with one authority hash, quest state and page runs; the three controls fail; the `crpg-godot` half matches its per-target golden (H-golden) | A3.9 | F0l, F0m-1 |
1963: | AT22 | The walker's refusal cases pass in `crpg-persist` (test classifier) and in `crpg-testkit` (real classifier); no walker remains in `crpg-godot` or `crpg-cli`; a file of cap + 1 bytes (read no further), cap + 1 entries and a 129-directory chain are each `WalkError::Limit` naming the path | A3.3 | F0k, F0m-1, F0n |
1965: | AT24 | A single-player host saved, restored and attached keeps its preset; both hostings pace one real-time AI turn identically under one manual clock | A3.7 | F0l, F0m-2 |
```

**A3.1** (`docs/adr/0039-crpg-range-and-scope.md:937–1003`):

```text
937: A3.1 **One game definition.** A new crate, `crpg-game` (name and placement
938: confirmed, D86 Q11 (ii)), compiles an in-memory
939: document set and the extensions' declared signatures (X5) into one immutable
940: `GameDefinition`. It holds:
941: - the identity: campaign id, version, and the **authoritative-content
942:   digest** (below);
943: - the validated campaign and the variable declarations (A2.2);
944: - the **compiled page set**: the validated input from which
945:   `crpg-script/src/campaign.rs` `campaign_interpreter` builds an interpreter
946:   (A3.4 says how a host gets one);
947: - the **entry**: `Campaign.entry` (world, area, spawn placement), which
948:   `start` reads (A3.4; R3 F2);
949: - the encounter specs and creature records built from placements (today
950:   `SpecParts` in `crpg-godot` and `CombatAdapter` in `crpg-cli`; ADR-0033's
951:   unnumbered hoist), **with placement overrides applied** (R3 F1): a
952:   creature placement's `/stats/<k>` and `/faction` overrides change that
953:   placement's stats and faction wherever the definition turns the placement
954:   into a combatant or a record. `/inventory`, `/model` and item and prop
955:   overrides have no run-time reader yet; they stay valid content and are
956:   `not_executed` warnings (F0q) until F2/F3 and the client's model loading
957:   read them;
958: - the faction relation table and the hostility predicate derived from it
959:   (A3.6);
960: - the **seat plan** (A3.5), from the campaign's `players` field (F0p);
961: - area bounds per area (the host bakes nav from them at `attach`; the
962:   definition holds no navmesh);
963: - the operation signature table (A1.2) and the presentation tables a client
964:   is sent (names, sides, abilities; A1.10).
965: 
966: **The digest** (F-14). It covers the authoritative content: every document
967: kind except `crpg.locale/1`, `crpg.assets-lock/1`, `crpg.ui/1` and
968: `crpg.campaign-lock/1`, which no server reads. It is computed over a
969: canonical framing (sorted source path, length, bytes) with
970: `crpg_data::asset_digest` (`crpg-data/src/package.rs:242`), giving a
971: `crpg_data::Digest`; `crpg-game` needs no `blake3` edge of its own (D86
972: Q11 (iii)). A presentation field inside an authoritative document (a
973: creature's `model`) still moves the digest; the split is by document kind,
974: not by field.
975: 
976: **Content limits** (R4 F1). A campaign's document set is bounded, and the
977: numbers are one `crpg-data` constant set, `CAMPAIGN_LIMITS` (F0s), that
978: `crpg-game` re-exports:
979: - a document of at most 16 MiB (16,777,216 bytes, as a save payload,
980:   `crpg-persist/src/envelope.rs:24`);
981: - at most 65,536 entries: documents in the set, or directory entries the
982:   walker visits (A3.3);
983: - at most 128 directories deep below the campaign root;
984: - at most 256 MiB (268,435,456 bytes) in all, the documents' summed
985:   lengths, every kind counted, not only those the digest covers.
986: 
987: A contract may lower a number; raising one amends this item.
988: `crpg_data::load_campaign` refuses a set past any limit with a typed error
989: naming the path that crossed it, before it parses that document, so every
990: caller is bounded and not only the walker. Test (AT34, F0s): a document of
991: 16 MiB + 1 byte, 65,537 documents, a path 129 directories deep and a set
992: one byte over the total are each refused with their own error naming the
993: path, and a set at every limit loads. The count and total cases may run
994: through a limits parameter with small values, beside a test that pins
995: `CAMPAIGN_LIMITS`' four numbers.
996: 
997: `compile` is pure and deterministic: equal input gives an equal definition
998: and digest. It does no I/O. Test (AT13): two compiles of one document set
999: are equal; a one-byte change in an authoritative document changes the
1000: digest; a change to a locale file does not. Test (AT29): a placed creature
1001: with a `/stats/health` override fights with the override, and one with a
1002: `/faction` override is on that faction's side; a `/model` override compiles
1003: with a `not_executed` warning.
```

**A3.3** (`docs/adr/0039-crpg-range-and-scope.md:1059–1100`):

```text
1059: A3.3 **One walker, payload-neutral** (F-04). One campaign-directory walker in
1060: `crpg-persist` reads a directory into the document set, and keeps that
1061: crate's first invariant ("payload-neutral ... no workspace path dependency",
1062: `crates/crpg-persist/AGENTS.md`): it adds **no** `crpg-persist -> crpg-data`
1063: edge.
1064: - Shape: the walker is generic over a classifier the caller passes,
1065:   `FnMut(&str) -> Result<Option<K>, E>` from a logical relative path to a
1066:   key (or "not a document"), and returns `BTreeMap<K, Vec<u8>>` or
1067:   `WalkError<E>`, its own error type: `Io { op, logical }` for file-system
1068:   refusals, `Classify(E)` for the classifier's.
1069: - It keeps today's walk: sorted depth-first pre-order by encoded bytes; the
1070:   first failure in that order wins, file-system and classifier faults
1071:   alike; a link at an unclassified path is ignored
1072:   (`crpg-godot/src/core/authority.rs:272`, `crpg-cli/src/main.rs:1135`).
1073: - Callers pass `crpg-game`'s re-export of `crpg_data::campaign_document_path`
1074:   as the classifier, so `crpg-server` gets no `crpg-data` edge either. Each
1075:   embedding maps `WalkError` to its own codes (the bridge's `CampaignIo` and
1076:   `CampaignInvalid`).
1077: - The fake file system and the shared-refusal test
1078:   (`crpg-godot/src/core/authority/tests.rs:389`) move to `crpg-persist` with a
1079:   test classifier; `crpg-testkit` runs the same cases with the real
1080:   classifier. Both private walkers are deleted (F0m-1, F0n).
1081: - **Limits** (R4 F1). The walker takes a `WalkLimits` value (per-file
1082:   bytes, entries, depth, total bytes) with no unbounded form. Callers pass
1083:   A3.1's `CAMPAIGN_LIMITS` through `crpg-game`'s re-export, as they pass its
1084:   classifier. The walker counts every entry it visits, classified or not,
1085:   checks depth before it descends, and reads each file through `take(cap +
1086:   1)` as `read_capped` does (`crpg-persist/src/file.rs:148`), so a file's
1087:   size comes from what is read, never from metadata. A file past the
1088:   per-file cap, an entry past the count, a directory past the depth and a
1089:   file that takes the running total past the total cap are each one
1090:   `WalkError::Limit { limit, logical }`, naming the limit and the path, in
1091:   walk order like any other failure.
1092: - F0k is the contract that approves the new public items, as the crate's
1093:   `AGENTS.md` requires, and extends `docs/architecture/crpg-persist.md`.
1094: 
1095: Test (AT22): every case of the moved refusal test passes in `crpg-persist`
1096: and in `crpg-testkit`; no walker remains in `crpg-godot` or `crpg-cli`; and
1097: in `crpg-persist` a file of the per-file cap + 1 byte, a tree of the entry
1098: cap + 1 files and a 129-directory chain are each refused with
1099: `WalkError::Limit` naming the path, and the oversize file is read no
1100: further than cap + 1 bytes (a counting reader proves it).
```

**A3.4** (`docs/adr/0039-crpg-range-and-scope.md:1102–1145`):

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

**A3.7** (`docs/adr/0039-crpg-range-and-scope.md:1216–1229`):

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

**D97 notes** (`docs/adr/0039-crpg-range-and-scope.md:2239–2249`):

```text
2239: ### Notes from the F0c-2b and F0l contracts (D97, 2026-12-25)
2240: 
2241: - Row F0c-2b (T190) also moves one test file of `crpg-game`, in a part of its own.
2242: - New row F0c-2b2 (`crpg-script`, C, depends on F0f): **Quest move, step 2b**: the transitional `Interpreter::advance(&mut World, ...)` adapter and its `adapter_` tests go; `advance_staged` keeps its name. Row F0c-2d depends on it as well as on F0c-2c.
2243: - A3.4, the opening (D97 item 2): an entry-area encounter whose `engage` is absent starts at `start` in the hosting's initial mode; if there is none, the first with a non-empty `engage` starts in real time, so its trigger begins the fight; one encounter at most.
2244: - A3.4, the spawn point: every seat member stands at its own authored transform, so `entry.spawn`'s placement stands at `entry.transform`; nothing is moved.
2245: - A3.4, restore without attach: F0l gates only the load of a save that carries a digest (v2). A v1 load and a bare checkpoint restore run unattached, with no pages bound, until row F0f extends the gate to every load and restore. No hosting the project ships runs unattached meanwhile.
2246: - A3.7: the preset is the hosting's `HostSettings`, since the definition carries no preset.
2247: - An empty seat stands idle; the server AI plays only creatures that no seat names (D97 item 3).
2248: - The `crpg-server` to `crpg-game` edge is approved (D97 item 4).
2249: - The contracts for F0m-1, F0m-2, F0f, F11, F13 and F0i-2 start from the "Manager edits this contract implies" sections of `tasks/T190.md` and `tasks/T196.md`.
```

**Dependency ask** (`docs/adr/0039-crpg-range-and-scope.md:1660`):

```text
1660:   - `crpg-godot` -> `crpg-game` and `crpg-godot` -> `crpg-persist` (F0m-1);
```

**T196 manager edits** (`tasks/T196.md:1022–1053`); the F0m-1/F0m-2 bullets are `:1045–1053`:

```text
1022: ## Manager edits this contract implies (not made here)
1023: - `tasks/BACKLOG.md`: replace row T196 with T196a–T196i as in Parts, T196e
1024:   marked S, e.g. `| T196b | next | — | ADR-0039 F0l part b: Host::attach
1025:   (crpg-server; kind C) |`.
1026: - ADR-0039 dated notes: under Decision 2 B, A3.4 reads "an entry-area
1027:   encounter whose `engage` is absent starts at `start` in the hosting's
1028:   initial mode; if none, the first with a non-empty `engage` starts in real
1029:   time, so its trigger begins the fight; one encounter at most". A3.7: the
1030:   preset is the hosting's `HostSettings`, since the definition carries no
1031:   preset. Cite drift: `restore` `host.rs:1168–1187`, `bind_event_pages`
1032:   `:1227–1231`, presets `:487`/`:498`, the id file `main.rs:214–226`.
1033:   Also two A3.4 readings, both decisions of this contract:
1034:   - spawn point: A3.4's "uses `entry.spawn`'s transform as the spawn point"
1035:     reads "every seat member stands at its own authored transform, so
1036:     `entry.spawn`'s placement stands at `entry.transform`; nothing is
1037:     moved" (Reading 1, C-4), because moving every member to one transform
1038:     stacks the party and changes every shipped opening;
1039:   - restore without attach, a transitional state: F0l gates only a load of
1040:     a save that carries a digest (v2). A v1 load and a bare checkpoint
1041:     restore run unattached with no pages bound, against A3.4's "`attach` is required
1042:     after every restore" and "never drops pages silently", until row F0f
1043:     extends the gate to every load and restore (Reading 7). No hosting the
1044:     project ships runs unattached meanwhile.
1045: - F0m-1's contract: build through `Host::start` with `Bootstrap {
1046:   single_player() + today's per-open overrides }`, with `initial_mode` set to
1047:   each open's mode today (walk opens `RealTime`), so no opening changes. Bind
1048:   the player from `seat_grants()`; map presentation with `placements()`;
1049:   install `AiDriver`; delete `ServerAiHook`, `AiPacer`, `ai_sides`,
1050:   `NpcHook`, `first_encounter`, `SpecParts` and the display-text side rule;
1051:   the `game_parity` golden over `crates/crpg-server/tests/fixtures/
1052:   game_parity`. F0m-2: save and load through `save_host_file`,
1053:   `load_host_file` and `attach(.., SP)`.
```

**T196 server-side clauses read for this pack** (approved, not built): Shared interface `tasks/T196.md:185–242` (the `Bootstrap`/`SeatGrant`/`BootstrapError`/`Host::{start, attach, …}` block at `:188–236`; the `attach`/`start` host methods at `:223–235`); T196c `:358–484` (C-1 `:367–373`, C-2 `:374`, C-3 opening `:375–386`, C-4 seat members `:387–396`, C-5 `:397–399`, C-6 seat grants `:400–417`, C-7 `:418–420`, C-8 `:421–422`; tests C1–C12 `:423–480`); T196d `:486–576` (`AiDriver` interface `:488–509`, D-1–D-5 `:510–534`); T196h `:871–904` (H-1–H-3 `:877–889`; server half `tests/game_parity.rs` H1–H4 `:890–900`); F0m-2's target operations `save_host_file`, `load_host_file`, `attach(.., SP)` are the T196 manager-edit words at `:1052–1053`.


## 3. Every open path today

All paths are in `crates/crpg-godot/src/`. Two functions build a `Host`, both inside `core/mod.rs`; no other production site builds one (`grep -rn "Host::new\|Host::from_history" crates/crpg-godot/src`):

- `open_guarded` (`core/mod.rs:599–692`): `Host::from_history(prefix.history, HostConfig { protocol: ProtocolSelection::V2, incarnation: 1 }, 0)` at `core/mod.rs:628–635`.
- `open_v4_guarded` (`core/mod.rs:696–895`): the same `Host::from_history(..., HostConfig { protocol: ProtocolSelection::V2, incarnation: 1 }, 0)` at `core/mod.rs:740–747`.

Test-only sites build `Host` directly in `core/authority/tests.rs`: `fixture_authority` (`:40–106`) calls `Host::from_history` at `:68–76` with seed 1 (`HistoryWorld::new(1)` `:54`), `history.start_encounter(&parts.spec(encounter))` (`:55–57`), no pages/bounds/settings changes, `bind_snapshot_peer` (`:91–99`), `bind_peer` (`:100–102`), `Authority::new` (`:105`); it is called only by `npc_delivery_is_acknowledged_and_its_inflight_clears` (`:525–527`). `npc_results_keep_a_held_intent_and_fence_a_rejection` builds `Host::new(7, HostConfig { protocol: V2, incarnation: 1 }, 0)` at `:233–241` and binds two peers with empty `ControlGrant` and `DisclosureGrants::default()` at `:242–255`.

### 3.1 Public entry points and call chains

| Entry point (signature) | Call chain | Mode / driver / rights / own_pools |
|---|---|---|
| `BridgeCore::open(&mut self, campaign_dir: &str, encounter_id: &str, player_side: &str, seed: i64) -> BridgeCode` (`mod.rs:186–192`) | `open` `:193` → `open_on(campaign_dir, encounter_id, player_side, seed, &LocalLink::new(LINK_FRAMES))` `:193–199`, `:578–596` → `open_guarded` `:590`, `:599–692` → `open_prefix(..., EncounterMode::TurnBased)` `:617–626`, `:899–1043` → `Host::from_history` `:628–635` → `bind_event_pages` `:640` → `bind_snapshot_peer` `:643–649` → `bind_peer` `:653–659` → `presentation_tables` `:664–668` → `epoch` `:669–672` → `Authority::new` `:674–681` → `State::Open` `:682–688` | `TurnBased` (`:622`); peer NPC (`NpcDriver::Peer` not involved; `Authority` NPC at `:467–615`); no rights/facts args; no bounds/nav |
| `BridgeCore::open_v4(&mut self, campaign_dir: &str, encounter_id: &str, player_side: &str, seed: i64) -> BridgeCode` (`mod.rs:203–209`) | `open_v4` `:210` → `open_v4_with(..., SystemClock::new())` `:220–239` → `open_v4_mode` `:450–482` → `open_v4_guarded` `:696–895` → `open_prefix(..., mode)` `:718–721`, `:899–1043` → `encounter_document` `:723` → `SpecParts::load` `:726` → `encounter_bounds` `:730` → `Host::from_history` `:740–747` → `bind_event_pages` `:752` → `bind_area_bounds` `:755` → optional `set_settings` `:758–766` → `bind_v4_peer` `:791–799` → `bind_peer` `:803–809` → `presentation_tables` `:815` → hook `:820–848` → `ClientV4::new` `:853` → `LocalHost::new` `:868` → `local.attach(player, …)` `:869` → `local.set_ai` `:873` → `spawn(HostLoop::new(local, 0), clock)` `:874` | `TurnBased` (`:234`), `NpcDriver::Peer` (`:235`), `PauseRights::default()` (`:236`), `own_pools=false` (`:237`) |
| `open_v4_rt(&mut self, campaign_dir: &str, encounter_id: &str, player_side: &str, seed: i64) -> BridgeCode` (`mod.rs:243–249`) | `open_v4_rt` `:250` → `open_v4_rt_with(..., SystemClock::new())` `:260–279` → `open_v4_mode` → `open_v4_guarded` | `RealTime` (`:274`), `Peer` (`:275`), `PauseRights::default()` (`:276`), `own_pools=false` (`:277`) |
| `open_v4_ai(&mut self, campaign_dir: &str, encounter_id: &str, player_side: &str, seed: i64) -> BridgeCode` (`mod.rs:283–289`) | `open_v4_ai` `:290` → `open_v4_ai_with(..., SystemClock::new())` `:300–319` → `open_v4_mode` → `open_v4_guarded` | `TurnBased` (`:314`), `NpcDriver::ServerAi` (`:315`), `PauseRights::default()` (`:316`), `own_pools=false` (`:317`) |
| `open_v4_walk(&mut self, campaign_dir: &str, encounter_id: &str, player_side: &str, seed: i64) -> BridgeCode` (`mod.rs:324–330`) | `open_v4_walk` `:331` → `open_v4_walk_with(..., SystemClock::new())` `:341–360` → `open_v4_mode` → `open_v4_guarded` | `RealTime` (`:355`), `NpcDriver::ServerAi` (`:356`), `WALK_RIGHTS` (`:357`; `:55–58`), `own_pools=true` (`:358`) |
| `open_v4_walk_rt(&mut self, campaign_dir: &str, encounter_id: &str, player_side: &str, seed: i64) -> BridgeCode` (`mod.rs:367–373`) | `open_v4_walk_rt` `:374` → `open_v4_walk_rt_with(..., SystemClock::new())` `:384–403` → `open_v4_mode` → `open_v4_guarded` | `RealTime` (`:398`), `NpcDriver::ServerAiAnyMode` (`:399`), `WALK_RIGHTS` (`:400`), `own_pools=true` (`:401`) |

`open_v4_mode` signature: `fn open_v4_mode(&mut self, campaign_dir: &str, encounter_id: &str, player_side: &str, seed: i64, clock: impl Clock, mode: EncounterMode, driver: NpcDriver, rights: PauseRights, own_pools: bool) -> BridgeCode` (`mod.rs:450–461`), panic guard at `:465–481`. `open_on` signature: `pub(crate) fn open_on(&mut self, campaign_dir: &str, encounter_id: &str, player_side: &str, seed: i64, link: &LocalLink) -> BridgeCode` (`mod.rs:578–585`), panic guard at `:589–595`. `open_prefix` signature: `fn open_prefix(&mut self, campaign_dir: &str, encounter_id: &str, player_side: &str, seed: i64, mode: EncounterMode) -> Result<OpenPrefix, BridgeCode>` (`mod.rs:899–906`); `OpenPrefix` fields at `:165–177` (`loaded`, `encounter_id`, `history`, `bound`, `participants`, `presentation`, `disclosure`, `player_actors`, `npc_actors`, `pages`).

**Shell (`src/shell.rs`, compiled only with the optional `engine` feature, `lib.rs:14–15`):** `CrpgSession::open` (`shell.rs:40–58`, core `open` at `:47`); `open_v4` (`:63–81`, core call `:70`); `open_v4_rt` (`:86–104`, core `:93`); `open_v4_ai` (`:110–128`, core `:117`); `open_v4_walk` (`:200–218`, core `:207`); `open_v4_walk_rt` (`:231–249`, core `:238`). Each takes `(campaign_dir: GString, encounter_id: GString, player_side: GString, seed: i64) -> i64`, converts with `.to_string()`/`code.as_i64()`, sets `opened_at = Some(Instant::now())` on code 0, and makes exactly one core call.

### 3.2 Script scenarios

- **demo** (`apps/client/scenes/Main.tscn:5` → `apps/client/scripts/Main.gd`): `_ready` instantiates `CrpgSession` (`Main.gd:14`), calls `session.open_v4_ai(_campaign_dir(), "", "", OPEN_SEED)` (`Main.gd:19`), `OPEN_SEED := 1` (`Main.gd:5`), default campaign `campaigns/fixtures/combat_basic` (`Main.gd:55–59`). Path: `open_v4_ai` → TurnBased, `NpcDriver::ServerAi` (server AI through `ServerAiHook::new`, `mod.rs:834–845`), `PauseRights::default()`, no fact grants.
- **walk** (`apps/client/scenes/Walk.tscn:5` → `apps/client/scripts/Walk.gd`): `_ready` instantiates (`Walk.gd:27`), calls `session.open_v4_rt(_campaign_dir(), "", "", OPEN_SEED)` (`Walk.gd:32`), seed 1 (`Walk.gd:9`), default campaign `campaigns/demo/walk` (`Walk.gd:152–156`). Path: `open_v4_rt` → RealTime, `NpcDriver::Peer` (`mod.rs:275`; hook `NpcHook::new` `mod.rs:847`), `PauseRights::default()`, no fact grants.
- **adventure** (`apps/client/scenes/Adventure.tscn:5` → `apps/client/scripts/Adventure.gd`, `extends "res://scripts/Walk.gd"` `Adventure.gd:1`): `_ready` instantiates (`Adventure.gd:23`), calls `session.open_v4_walk(_campaign_dir(), "", "", OPEN_SEED)` (`Adventure.gd:28`); seed inherited `Walk.gd:9`; default campaign `campaigns/demo/adventure` (`Adventure.gd:159–163`). Path: `open_v4_walk` → RealTime, `NpcDriver::ServerAi`, `WALK_RIGHTS`, own-pool fact grants.
- **adventure rt** (`apps/client/scenes/AdventureRt.tscn:5` → `apps/client/scripts/AdventureRt.gd`, `extends "res://scripts/Adventure.gd"` `AdventureRt.gd:1`): `_ready` instantiates (`AdventureRt.gd:19`), calls `session.open_v4_walk_rt(_campaign_dir(), "", "", OPEN_SEED)` (`AdventureRt.gd:24`); default campaign inherited from `Adventure.gd:159–163`. Path: `open_v4_walk_rt` → RealTime, `NpcDriver::ServerAiAnyMode`, `WALK_RIGHTS`, own-pool fact grants, `fight_mode: RealTime` (`mod.rs:758–766`).
- **embedded / v2**: `BridgeCore::open` / `open_on` is called from GDScript only by `apps/client/tests/load.gd:26` and `apps/client/tests/movement.gd:230`; no scene script calls it. It builds a `LocalLink::new(LINK_FRAMES)` (`mod.rs:198`; `LINK_FRAMES = POLICY_EGRESS_FRAMES_PER_PEER`, `core/link.rs:17`), binds no v4 session and runs no loop thread.
- **connect**: not found. `grep -rn "connect" crates/crpg-godot/src apps/client --include=*.rs --include=*.gd --include=*.tscn` returns only `CombatHud.gd:138` (a button signal) and `mod.rs:1149` (`TryRecvError::Disconnected`).

### 3.3 Seed, encounter and initial mode

- `seed: i64` is validated before the guard: `seed < 0` → `BadArgument` (v4 `mod.rs:462–464`; v2 `mod.rs:586–588`), then converted by `u64::try_from(seed)` (`mod.rs:971–974`) into `HistoryWorld::new(seed_value)` (`mod.rs:975`). Scripts pass `OPEN_SEED := 1` (`Main.gd:5`, `Walk.gd:9`); tests pass 1 or 0 (e.g. `src/core/tests.rs:103` seed 1, `:917` seed 0; `authority/v4/tests.rs:484` seed 1).
- Encounter: an empty `encounter_id` picks `first_encounter(&loaded)` (`mod.rs:942–950`; `first_encounter` `core/authority.rs:691–699`, first `Document::Encounter` in `LoadedCampaign.documents` `BTreeMap` order); an explicit id is parsed by `Ulid::from_str` (`mod.rs:952–955`), then looked up by `encounter_document` (`mod.rs:956–961`, `:1353–1364`) or refused `UnknownEncounter`. No encounter → `NoEncounter` (`mod.rs:946–949`, `:963–965`).
- Initial mode: `open_guarded` passes `EncounterMode::TurnBased` (`mod.rs:622`); `open_v4_mode` uses its `mode` argument (`:457`) → `history.start_encounter_in_mode(&parts.spec(encounter), mode)` (`mod.rs:975–978`). The per-open values are in the table above (`TurnBased`: `open`, `open_v4`, `open_v4_ai`; `RealTime`: `open_v4_rt`, `open_v4_walk`, `open_v4_walk_rt`).

### 3.4 Settings

- No `HostSettings::single_player()` caller exists in `crates/crpg-godot` (`grep -rn "single_player" crates/crpg-godot` → no matches). `Host::from_history` assembles the default `HostSettings::multiplayer()` (`crates/crpg-server/src/host.rs:1153`; presets `:487–505`: `single_player()` `:487–495`, `multiplayer()` `:498–505`). So `open`, `open_v4`, `open_v4_rt`, `open_v4_ai` and `open_v4_walk` keep `multiplayer()`'s settings.
- Only `open_v4_guarded` calls `host.set_settings`: when `driver == NpcDriver::ServerAiAnyMode` (`mod.rs:758–766`) it sets `HostSettings { fight_mode: EncounterMode::RealTime, ..host.settings() }` at `now_ms = 0`. Thus only `open_v4_walk_rt*` changes settings today.
- No code in `crpg-godot` calls `Host::{start, attach}` or `Bootstrap` (they do not exist at this base; §1).

### 3.5 Grants and peer bindings

- `open_prefix` builds the disclosure by `grants(&bound, &ruleset_abilities(&loaded, encounter.ruleset), encounter.id)` (`mod.rs:1017–1021`; `grants` `core/authority.rs:647–675`): one `EntityDisclosure` per bound combatant with all ten flags `true` (`:652–668`), `abilities = ruleset_abilities` (`:678–688`), `encounters = vec![encounter.id]` (`:670`), `turn_round`, `encounter_end`, `turn_state` `true` (`:671–673`).
- The side split: `Presentation::from_loaded(&loaded)` (`mod.rs:994`; `authority.rs:384–421`), `chosen_side` = `player_side` if non-empty (must equal some bound combatant's side, else `UnknownSide`, `mod.rs:1005–1012`) or the first bound combatant's side (`mod.rs:996–1003`); `player_actors` = bound entities whose `presentation.combatant(placement).1 == chosen_side`, the rest `npc_actors` (`mod.rs:1022–1030`). `Presentation::combatant` (`authority.rs:432–450`) takes its side string at `:442–448` from `Faction` display text (`factions.get(faction)` → `self.text(faction_key)`) else the creature's localised name key, else the placement's name key.
- Presentation tables: `presentation_tables(&host, player, npc, &prefix.bound, &prefix.presentation)` (`core/authority.rs:702–743`) inserts one `PresentationRow { placement, name, side }` per bound entity keyed by the player's replica id (`:709–736`), plus `npc_sides` keyed by the NPC replica id (`:735`) and `ability_table()` (`:738–741`).
- v2 `open_guarded`: `host.bind_snapshot_peer(ControlGrant { actors: prefix.player_actors }, prefix.disclosure.clone(), 0)` (`mod.rs:643–649`); `host.bind_peer(ControlGrant { actors: prefix.npc_actors }, prefix.disclosure, 0)` (`mod.rs:653–659`). No `FactGrants`, no `PauseRights`.
- v4 `open_v4_guarded`: `facts` = `FactGrants { entities: [ EntityFactGrant { entity, pools: true, effects: false, stats: false, tags: false } for each player actor, sorted ], ..default }` only when `own_pools` (`mod.rs:772–790`); otherwise `FactGrants::default()` (`:788–790`). `host.bind_v4_peer(ControlGrant { actors: prefix.player_actors }, prefix.disclosure.clone(), facts, rights, 0)` (`mod.rs:791–799`); `host.bind_peer(ControlGrant { actors: prefix.npc_actors }, prefix.disclosure, 0)` (`mod.rs:803–809`). `rights` is the parameter: `PauseRights::default()` except `WALK_RIGHTS { pause: true, unpause: true }` (`mod.rs:55–58`) for `open_v4_walk*`.
- Both v2 and v4 first bind the campaign page interpreter: `crpg_script::campaign_interpreter(&loaded, PageVocabulary::builtin())` (`mod.rs:932–940`) and `host.bind_event_pages(prefix.pages, crpg_script::Limits::DEFAULT)` (`mod.rs:640` v2; `mod.rs:752` v4). v4 additionally `host.bind_area_bounds(min, max)` (`mod.rs:755`), with `(min, max) = encounter_bounds(&prefix.loaded, &parts, &prefix.participants)` (`mod.rs:730`; `core/authority/v4.rs:26–52`: bounds of the area owning `participants[0]`'s placement).
- AI hook selection in v4 (`mod.rs:820–848`): `NpcDriver::ServerAiAnyMode` → `ServerAiHook::any_mode(npc, sides, npc_actors).into_hook()` (`:830`), sides via `ai_sides` over rows `(entity, prefix.presentation.combatant(placement).1)` (`:822–832`); `ServerAi` → `ServerAiHook::new(npc, sides, npc_actors).into_hook()` (`:843`); `_` → `NpcHook::new(npc, npc_sides).into_hook()` (`:847`).


## 4. The pieces to delete

All in `crates/crpg-godot/src/`; callers and tests are from `grep -rn "<name>" crates/crpg-godot apps/client`.

### 4.1 `ServerAiHook` (`core/authority/v4.rs:172–239`)

- `pub(crate) struct ServerAiHook { npc: PeerHandle, sides: Sides, actors: Vec<EntityId>, pacer: AiPacer, gate: AiGate }` (`:182–188`); private `enum AiGate { TurnOnly, AnyMode }` (`:173–179`).
- `pub(crate) fn new(npc: PeerHandle, sides: Sides, actors: Vec<EntityId>) -> Self` (`:192–200`, `TurnOnly`); `pub(crate) fn any_mode(npc: PeerHandle, sides: Sides, actors: Vec<EntityId>) -> Self` (`:203–211`, `AnyMode`); `pub(crate) fn run(&mut self, host: &mut Host, now_ms: u64) -> Result<(), HostError>` (`:217–233`: closed → `Closed`, drain NPC delivery unread, gate `TurnOnly => !host.legal_intents(self.npc)?.is_empty()`, `AnyMode => host.ai_due(&self.actors)`, when `pacer.step` fires call `host.drive_ai(&self.sides, &self.actors, MVP_AI_BUDGET)?`); `pub(crate) fn into_hook(self) -> AiHook` (`:236–238`).
- Production callers: `core/mod.rs:39` (import), `:830` (`ServerAiHook::any_mode(npc, sides, npc_actors).into_hook()`), `:843` (`ServerAiHook::new(npc, sides, npc_actors).into_hook()`); doc-comment mentions `:156`, `:159`.
- Tests: direct import `core/authority/v4/tests/ai.rs:13`; direct construction `:473` inside `ai_hook_acknowledges_through_the_last_entry` (`:435–483`). Tests that exercise it through `open_v4_ai`/`open_v4_walk`/`open_v4_walk_rt`: `ai.rs` `ai_plays_the_goblin_on_the_server` (`:149`), `ai_playthrough_equals_the_peer_npc` (`:230`), `ai_never_plays_the_player` (`:267`), `ai_hook_drains_the_npc_delivery` (`:378`), `ai_session_shutdown_is_host_closed` (`:485`), `public_open_v4_ai_uses_the_server_ai` (`:526`), `ai_open_precedence` (`:544`); `v4/tests/pages.rs:55` (`a_v4_ai_session_runs_pages`); every test in `v4/tests/walk.rs` (`:268` onwards, `open_v4_walk*`) and `v4/tests/walk_approach.rs`, `walk_approach_tb.rs`, `walk_rt.rs` (`:208` onwards, `open_v4_walk_rt*`); `client_v4/tests.rs:1777` (`walk_open_grants_pools_and_nothing_else`).

### 4.2 `AiPacer` (`core/authority/v4.rs:119–150`)

- `pub(crate) const AI_STEP_DELAY_MS: u64 = 600` (`:120`); `pub(crate) struct AiPacer { due: Option<u64> }` (`:123–126`); `pub(crate) fn step(&mut self, now_ms: u64, ai_turn: bool) -> bool` (`:133–149`: not AI turn disarms; unarmed arms `now + AI_STEP_DELAY_MS`; armed and `now >= due` disarms and fires).
- Callers: `ServerAiHook` field/constructors/`run` (`v4.rs:186`, `:197`, `:208`, `:229`). Tests: `ai.rs:13` import; `ai_pacer_steps` (`:591`), `ai_pacer_delay_is_600` (`:614`, asserts `AI_STEP_DELAY_MS == 600`), `ai_pacer_not_ai_turn_disarms_an_armed_pacer` (`:620`), `ai_pacer_firing_disarms_then_rearms_at_the_next_step` (`:633`). `AI_STEP_DELAY_MS` also re-exported/reused by `walk.rs:13,22` (`const D: u64 = AI_STEP_DELAY_MS;`).

### 4.3 `ai_sides` (`core/authority/v4.rs:152–170`)

- `pub(crate) fn ai_sides(rows: &[(EntityId, String)]) -> Result<Sides, Fault>` (`:155–170`): numbers distinct side strings ascending from `SideId(0)`; duplicate entity or `Sides::new` error → `Fault { code: BridgeCode::StartFailed, detail }`.
- Callers: `mod.rs:39` import, `:829` (`ServerAiAnyMode` arm), `:842` (`ServerAi` arm), both over rows built from `prefix.presentation.combatant(*placement).1` display strings (`:822–828`, `:835–841`). Tests: `ai.rs:13` import; `ai_sides_numbers_side_strings` (`:334–376`, calls at `:341`, `:360`, `:364`).

### 4.4 `NpcHook` (`core/authority/v4.rs:54–117`)

- `pub(crate) struct NpcHook { npc: PeerHandle, sides: BTreeMap<NetId, String>, next_seq: u64, pacer: NpcPacer }` (`:55–60`); `pub(crate) fn new(npc: PeerHandle, sides: BTreeMap<NetId, String>) -> Self` (`:64–71`); `pub(crate) fn run(&mut self, host: &mut Host, now_ms: u64) -> Result<(), HostError>` (`:77–111`: closed → `Closed`; drain NPC delivery unread; `options = host.legal_intents(self.npc)?`; `pacer.step(now_ms, !options.is_empty(), false)`; `choose_npc(&options, &self.sides)`; build `IntentFrame` and `host.ingest(self.npc, &bytes, now_ms)`); `pub(crate) fn into_hook(self) -> AiHook` (`:114–116`).
- Callers: `mod.rs:39` import; the catch-all arm `(_, _) => NpcHook::new(npc, npc_sides).into_hook()` at `mod.rs:847` (taken for `open_v4` and `open_v4_rt`). No test names `NpcHook` directly; it runs in every test that opens `open_v4_with`/`open_v4_rt_with`/`open_v2`? `open_v2` is `open_on` (`Authority`'s own `NpcPacer`/`choose_npc`, `authority.rs:527–563`), not `NpcHook`; tests using `NpcHook` are those opening `open_v4`/`open_v4_rt`: `v4/tests.rs` (`open_v4` helper `:231–239`; tests `open_v4_binds_v4_and_the_area_and_runs_the_loop` `:391`, `first_settle_equals_v2_and_replies_published` `:430`, `move_fixture_anchors_both` `:478`, `declare_move_round_trip` `:510`, `lane1_receipts_come_back` `:568`, `refused_player_frame_is_intent_refused` `:627`, `npc_acts_through_the_hook_one_cycle_after_v2` `:678`, `npc_delivery_is_drained` `:736`, `the_bridge_never_ticks` `:783` (no open), `server_side_endings_fence` `:826`, `move_entry_precedence` `:893`, `v4_playthrough_equals_v2` `:935`, `v4_open_failures` `:1001`, `close_ends_the_loop` `:1026`, `fa_1_pause_rights_are_the_least_privilege_default` `:1049`, `fa_2_npc_observed_tick_is_the_server_tick` `:1077`, `fa_3_npc_sides_table_chooses_a_cross_side_attack` `:1138`, `fa_4_read_error_maps_through_host_fault` `:1176`, `fa_5_close_ends_the_loop_without_a_live_host` `:1204`, `fa_6_declare_move_accepts_revision_zero` `:1237`); `v4/tests/rt.rs` (`open_rt` helper `:126–135`; tests `rt_open_publishes_the_walk_world` `:169`, `rt_move_to_walks_to_the_destination` `:219`, `rt_open_needs_round_ticks` `:289`, `controlled_and_render_positions_by_state` `:328`, `rt_open_precedence` `:381`, `public_open_v4_rt_is_real_time` `:449`); `v4/tests/walk.rs` control `Session::opened` with `open_v4_rt_with` (`:301`, `:365`, `:530`); `v4/tests/walk_rt.rs` controls at `:261`, `:297`, `:317`; `v4/tests/ai.rs` `public_open_v4_ai_uses_the_server_ai` control `open_v4` (`:533–535`), `ai_playthrough_equals_the_peer_npc` (`:230–265`); `smooth/tests.rs:454–463`, `:512–521` (`open_v4_rt_with`).

### 4.5 `first_encounter` (`core/authority.rs:690–699`)

- `pub(crate) fn first_encounter(loaded: &LoadedCampaign) -> Option<Ulid>` (`:691–699`): `loaded.documents.values().find_map` over `Document::Encounter(encounter) => Some(encounter.id)`, first in `BTreeMap` (source-path) order.
- Callers: `mod.rs:43` import, `:943` (`encounter_id.is_empty()` branch of `open_prefix`, `:942–950`). Tests: `authority/tests.rs:22` import and `:44` inside `fixture_authority` (used by `npc_delivery_is_acknowledged_and_its_inflight_clears` `:525–579`); `core/tests.rs:18` import and `:523` inside `the_authority_hash_matches_an_independent_oracle` (`:515–610`). Every open test that passes `encounter_id = ""` also pins its result indirectly (`tests/bridge.rs:24`, `core/tests.rs:103–124`, `authority/v4/tests.rs:232`, etc.).

### 4.6 `SpecParts` (`core/authority.rs:745–850`)

- `pub(crate) struct SpecParts<'a> { ruleset: &'a crpg_data::Ruleset, abilities: BTreeMap<Ulid, &'a Ability>, outcome_tables: BTreeMap<Ulid, &'a OutcomeTable>, placements: BTreeMap<Ulid, crpg_sim::PlacementAndArea<'a>>, creatures: BTreeMap<Ulid, &'a Creature>, effects: BTreeMap<Ulid, &'a Effect> }` (`:746–759`); `pub(crate) fn load(loaded: &'a LoadedCampaign, encounter: &crpg_data::Encounter) -> Result<Self, Fault>` (`:763–832`: finds ruleset, collects ability/outcome-table/placement/creature/effect documents, checks every `ruleset.abilities` present); `pub(crate) fn spec(&'a self, encounter: &'a crpg_data::Encounter) -> crpg_sim::EncounterSpec<'a>` (`:835–849`, `hostility: None` at `:847`).
- Callers: `mod.rs:44` import, `:726` (`open_v4_guarded`, `SpecParts::load(&prefix.loaded, encounter)`), `:967` (`open_prefix`); `v4.rs:21,28,38` (`encounter_bounds` takes `parts: &SpecParts<'_>` and reads `parts.placements.get(first)` at `:38`). Tests: `authority/tests.rs:24` import and `:53` inside `fixture_authority`; `core/tests.rs:18` import and `:532` inside `the_authority_hash_matches_an_independent_oracle`; `authority/tests.rs:85` / `core/tests.rs:622` use `Presentation` with the spec. All opens go through it (`mod.rs:726`, `:967`).

### 4.7 The private file walker (`core/authority.rs:164–370`)

- Types/functions: `pub(crate) enum EntryKind { Directory, File, Symlink, Other }` (`:165–175`); `fn entry_kind(&fs::FileType) -> EntryKind` (`:178–188`); `pub(crate) trait WalkFs { fn metadata(&self, path: &Path) -> io::Result<EntryKind>; fn read_dir_names(&self, path: &Path) -> io::Result<Vec<OsString>>; fn read_file(&self, path: &Path) -> io::Result<Vec<u8>>; }` (`:191–198`); `pub(crate) struct RealFs` (`:201`) with `impl WalkFs for RealFs` (`:203–220`, `symlink_metadata`, `fs::read_dir`, `fs::read`); `fn io_fault(code: BridgeCode, op: &str, logical: &str) -> Fault` (`:223–228`, detail `"{op} {logical}"`); `fn check_walk_root_ancestors(fs: &impl WalkFs, root: &Path) -> Result<(), Fault>` (`:232–265`); `pub(crate) fn collect_campaign(fs: &impl WalkFs, root: &Path) -> Result<BTreeMap<SourcePath, Vec<u8>>, Fault>` (`:272–304`); `fn collect_into(fs, disk_dir: &Path, logical_dir: &str, files: &mut BTreeMap<SourcePath, Vec<u8>>) -> Result<(), Fault>` (`:307–342`); `fn collect_file_entry(fs, disk_path: &Path, logical: &str, kind: EntryKind, files: &mut BTreeMap<SourcePath, Vec<u8>>) -> Result<(), Fault>` (`:345–370`).
- Callers: `mod.rs:43` import, `:907` (`open_prefix`, `collect_campaign(&RealFs, Path::new(campaign_dir))`). Tests: `authority/tests.rs` imports `collect_campaign`, `RealFs`, `WalkFs` (`:23–24`), `FakeFs` + `impl WalkFs` (`:315–370`), `collect_campaign_refuses_the_same_shapes_as_the_cli_walker` (`:389–476`, the test A3.3 moves), `fixture_authority` (`:41`); `authority/v4/tests/walk.rs:800–804` (`loaded_adventure`, used by `demo_data_pins_the_strike_range` `:810`); `authority/v4/tests/walk_rt.rs:194–197` (`loaded_adventure`); `core/tests/pages.rs:68–69` (`the_pages_fixture_is_combat_basic_plus_pages` `:67`); `core/tests.rs:519` (`the_authority_hash_matches_an_independent_oracle`), `:1026` (`an_absent_ruleset_is_campaign_invalid` `:1015`).

### 4.8 The display-text side rule (`core/authority.rs:431–450`)

- `pub(crate) fn combatant(&self, placement: Ulid) -> (String, String)` (`:432–449`); the side is chosen at `:442–448`:
  `let side = match creature { Some((key, faction)) => match faction.and_then(|id| self.factions.get(&id)) { Some(faction_key) => self.text(faction_key), None => self.text(key) }, None => name.clone() };`
  with `name` at `:435–441` and `self.text(key)` resolving locale strings (`:424–429`); `Faction` documents are collected at `:408–410`, `Creature` at `:405–407`, `Placements` at `:400–404`, `Locale` at `:392–396`, `Ability` at `:397–399` (`Presentation::from_loaded`, `:384–421`).
- Callers: `open_prefix` (`mod.rs:994` `Presentation::from_loaded`, `:1005–1012` side validation, `:1025` player/NPC split by side); `presentation_tables` (`authority.rs:702–743`, reads `presentation.combatant(*placement)` at `:726` for `PresentationRow.name/side` and `npc_sides` at `:735`); `encounter_bounds` does not use it. Tests naming `Presentation`: `authority/tests.rs:23,64` (`Presentation::from_loaded` in `fixture_authority`; `:85` compares side to `"Goblin"`), `core/tests.rs:18,540,613,622` (`the_authority_hash_matches_an_independent_oracle` and `mirror_npc`, side read at `:622`). Tests pinning side strings it produces: `tests/bridge.rs:29–31` (`["Hero", "Goblin"]`), `core/tests.rs:146–147` (`["Hero", "Goblin"]`), `authority/v4/tests.rs:430–440` (first view equals v2), `authority/v4/tests/rt.rs:180–186` (`["Hero", "Hero", "Goblin"]`), `authority/v4/tests/walk.rs:271–273` (`["Heroes", "Heroes", "Goblins"]`), `authority/v4/tests/ai.rs:526–535` (`open_v4_ai` vs `open_v4`), `authority/v4/tests/walk_rt.rs:208–220`.


## 5. File reading: the crate's walker and the shared walker

### 5.1 The `crpg-godot` walker at base (`crates/crpg-godot/src/core/authority.rs:164–370`)

Signatures (all `pub(crate)` except the private helpers):

```rust
pub(crate) enum EntryKind { Directory, File, Symlink, Other }                       // :165-175
fn entry_kind(file_type: &fs::FileType) -> EntryKind                                // :178-188
pub(crate) trait WalkFs {                                                           // :191-198
    fn metadata(&self, path: &Path) -> io::Result<EntryKind>;
    fn read_dir_names(&self, path: &Path) -> io::Result<Vec<OsString>>;
    fn read_file(&self, path: &Path) -> io::Result<Vec<u8>>;
}
pub(crate) struct RealFs;                                                           // :201
impl WalkFs for RealFs { ... }                                                      // :203-220
fn io_fault(code: BridgeCode, op: &str, logical: &str) -> Fault                     // :223-228
fn check_walk_root_ancestors(fs: &impl WalkFs, root: &Path) -> Result<(), Fault>    // :232-265
pub(crate) fn collect_campaign(fs: &impl WalkFs, root: &Path)
    -> Result<BTreeMap<SourcePath, Vec<u8>>, Fault>                                 // :272-304
fn collect_into(fs: &impl WalkFs, disk_dir: &Path, logical_dir: &str,
    files: &mut BTreeMap<SourcePath, Vec<u8>>) -> Result<(), Fault>                 // :307-342
fn collect_file_entry(fs: &impl WalkFs, disk_path: &Path, logical: &str,
    kind: EntryKind, files: &mut BTreeMap<SourcePath, Vec<u8>>) -> Result<(), Fault> // :345-370
```

`RealFs` (`:203–220`): `metadata` → `path.symlink_metadata()` (`:204–207`); `read_dir_names` → every `read_dir` name, no cap (`:209–215`); `read_file` → `fs::read(path)`, no cap (`:217–219`). `io_fault` makes `Fault { code, detail: format!("{op} {logical}") }` (`:223–228`); `Fault` is `{ code: BridgeCode, detail: String }` (`core/errors.rs:93–100`).

Limits: **none**. There is no per-file byte cap, entry count, depth or total byte budget anywhere in `:164–370`; `fs::read` reads the whole file (`:218`), `read_dir` lists every name (`:211–214`), directories recurse unconditionally (`:335–336`), and `files.insert` has no size/count check (`:362`).

Error texts (`code` `20 CAMPAIGN_IO` / `21 CAMPAIGN_INVALID`, `core/errors.rs:27–30`, `:71–72`):

| Case | Site | `Fault.code` / `detail` |
|---|---|---|
| root not UTF-8 | `authority.rs:276–282` | `CampaignIo` / `open root <campaign-root>` |
| ancestor metadata error / symlink / not directory | `:232–265` (reported at `:241–260` as `open root <campaign-root>`) | `CampaignIo` / `open root <campaign-root>` |
| root metadata error / symlink / file / other | `:284–300` | `CampaignIo` / `open root <campaign-root>` |
| directory listing error | `:313–320` | `CampaignIo` / `list {logical_dir or <campaign-root>}` |
| non-UTF-8 entry name | `:323–325` | `CampaignIo` / `list <campaign-root>` |
| entry metadata error | `:332–334` | `CampaignIo` / `classify {logical}` |
| classifier `Err` (`campaign_document_path`) | `:352–353` | `CampaignInvalid` / `classify {logical}` |
| regular file read error | `:359–361` | `CampaignIo` / `read {logical}` |
| symlink, directory or other kind at a classified path | `:365–368` | `CampaignIo` / `classify {logical}` |

Walk order: names sorted by `as_encoded_bytes()` (`:321`), depth-first pre-order (`:322–340`), first failure in that order wins; an unclassified non-directory is `Ok(())` (`:354`); duplicate keys overwrite (`:362`). The refusal cases are pinned by `collect_campaign_refuses_the_same_shapes_as_the_cli_walker` (`authority/tests.rs:389–476`: `open root <campaign-root>` at `:409`, `:418`, `:426`; `classify creatures/x.json` at `:449`; `read creatures/a.json` at `:457`, `:475`; `classify creatures/bad name.json` `CampaignInvalid` at `:464–465`).

### 5.2 The shared walker (`crates/crpg-persist/src/walk.rs`, re-exported `crates/crpg-persist/src/lib.rs:22–24`)

```rust
pub const ROOT_LOGICAL: &str = "<campaign-root>";                                   // :16
pub enum EntryKind { Directory, File, Symlink, Other }                              // :19-29
pub trait WalkFs {                                                                  // :32-44
    type Reader: std::io::Read;
    fn metadata(&self, path: &Path) -> io::Result<EntryKind>;
    fn read_dir_names(&self, path: &Path, max_names: usize) -> io::Result<Vec<OsString>>;
    fn open(&self, path: &Path) -> io::Result<Self::Reader>;
}
pub struct RealFs;                                                                  // :47
impl WalkFs for RealFs { ... }                                                      // :49-68
pub struct WalkLimits { pub file_bytes: u64, pub entries: usize,
    pub depth: usize, pub total_bytes: u64 }                                        // :83-93
pub enum WalkOp { OpenRoot, List, Classify, Read }                                  // :97-106 (Display :108-117)
pub enum WalkIoKind { NotFound, PermissionDenied, NotADirectory,
    SymlinkAtDocumentPath, NonUnicodeComponent, NotAFile, Other }                   // :121-138 (Display :140-151)
pub enum WalkLimit { FileBytes, Entries, Depth, TotalBytes }                        // :155-164 (Display :166-175)
pub enum WalkError<E> {
    Io { op: WalkOp, logical: String, kind: WalkIoKind },
    Classify { logical: String, error: E },
    Limit { limit: WalkLimit, logical: String },
}                                                                                   // :179-203
pub fn walk_campaign<F: WalkFs, K: Ord, E>(fs: &F, root: &Path, limits: &WalkLimits,
    classify: impl FnMut(&str) -> Result<Option<K>, E>)
    -> Result<BTreeMap<K, Vec<u8>>, WalkError<E>>                                   // :396-403
pub fn walk_campaign_with_paths<F: WalkFs, K: Ord, E>(fs: &F, root: &Path,
    limits: &WalkLimits, classify: impl FnMut(&str) -> Result<Option<K>, E>)
    -> Result<(BTreeMap<K, Vec<u8>>, Vec<PathBuf>), WalkError<E>>                   // :408-426
```

`Display` of `WalkError<E: Display>` (`:205–213`): `Io` → `cannot {op} {logical}: {kind}`, `Classify` → `cannot classify {logical}: {error}`, `Limit` → `{limit} limit exceeded at {logical}`. `WalkIoKind` Display: `not_found`, `permission_denied`, `not_a_directory`, `symlink_at_document_path`, `non_unicode_component`, `io_error` (`NotAFile` and `Other` both `io_error`) (`:140–151`). `WalkLimit` Display: `file_bytes`, `entries`, `depth`, `total_bytes` (`:166–175`). `WalkOp` Display: `open root`, `list`, `classify`, `read` (`:108–117`).

Behaviour: `check_root` (`:250–269`) rejects a non-UTF-8 root as `Io { OpenRoot, ROOT_LOGICAL, NonUnicodeComponent }`, checks every lexical ancestor then the root through `check_root_path` (`:241–248`: Directory ok, Symlink → `SymlinkAtDocumentPath`, File/Other → `NotADirectory`, Err → `io_kind`), then `walk_dir(root, "", 0)` (`:424`). `walk_dir` (`:282–332`): `depth > limits.depth` → `Limit { Depth, dir_logical(logical_dir) }` (`:288–293`); reads at most `remaining + 1` names (`:294–298`); `names.len() > remaining` → `Limit { Entries, dir_logical }` (`:299–304`); decrements `remaining` by every listed name, classified or not (`:305`); sorts names by `as_encoded_bytes()` (`:306`); non-UTF-8 name → `Io { List, ROOT_LOGICAL, NonUnicodeComponent }` (`:308–314`); metadata error → `Io { Classify, logical, io_kind }` (`:321–324`); directory → `walk_dir(..., depth + 1)` (`:325–326`), else `walk_file_entry` (`:328`). `walk_file_entry` (`:334–363`): records a regular file path (`:340–342`), `Classify(err)` → `WalkError::Classify { logical, error }` (`:343–349`), `Ok(None)` → `Ok(())` (`:350`), File → `read_file` (`:354`), Symlink → `Io { Classify, logical, SymlinkAtDocumentPath }` (`:355–359`), Other → `Io { Classify, logical, NotAFile }` (`:360`), Directory → `Ok(())` (unreachable, `:361`). `read_file` (`:365–392`): open error → `Io { Read, logical, io_kind }` (`:366–369`); reads `take(file_bytes + 1)` (`:370–375`); over cap → `Limit { FileBytes, logical }` (`:376–381`); running total over cap → `Limit { TotalBytes, logical }` (`:382–388`); inserts (`:389–390`). `RealFs` (`:49–68`): `symlink_metadata`; `read_dir(path)?.take(max_names)` (`:57–63`); `File::open` (`:65–67`).

### 5.3 Differences (godot walker vs shared walker)

| Aspect | `crpg-godot` (`authority.rs`) | `crpg-persist` (`walk.rs`) |
|---|---|---|
| Limits | None (`:203–220`, `:307–342`). | Four required `WalkLimits` (`:83–93`); checks depth (`:288–293`), entries (`:294–304`), per-file cap via `take(cap+1)` (`:370–381`), total (`:382–388`). |
| Size source | `fs::read` whole file (`:217–219`). | Read count only, never metadata (`:370–375`). |
| Classifier | Fixed `crpg_data::campaign_document_path` (`:352–356`); key `SourcePath`. | Caller's `FnMut(&str) -> Result<Option<K>, E>` (`:396–403`, `:408–426`); key generic `K`. |
| Classifier error | `CampaignInvalid` + detail `classify {logical}` (`:352–353`). | `WalkError::Classify { logical, error }` (`:343–349`). |
| I/O error shape | `Fault { code: CampaignIo/CampaignInvalid, detail: "{op} {logical}" }` (`:223–228`). | `WalkError::Io { op: WalkOp, logical, kind: WalkIoKind }` (`:179–188`); Display `cannot {op} {logical}: {kind}` (`:208`). |
| Root/ancestor refusal kind | All `CampaignIo` `open root <campaign-root>` (`:230–265`, `:276–300`). | Typed kinds: `NotFound`/`PermissionDenied`/`Other` via `io_kind` (`:217–223`), `SymlinkAtDocumentPath`, `NotADirectory`, `NonUnicodeComponent`, each with `OpenRoot` and `ROOT_LOGICAL` (`:241–269`). |
| Non-UTF-8 entry | `CampaignIo` `list <campaign-root>` (`:323–325`). | `Io { List, ROOT_LOGICAL, NonUnicodeComponent }` (`:308–314`). |
| Classified non-file kinds | Symlink/Directory/Other all `CampaignIo` `classify {logical}` (`:365–368`). | Symlink → `SymlinkAtDocumentPath`; Other → `NotAFile`; Directory arm `Ok(())` (`:355–361`). |
| `WalkFs` seam | `read_file -> io::Result<Vec<u8>>`; `read_dir_names(path)` with no budget (`:191–198`). | `type Reader: Read`; `open(path) -> io::Result<Self::Reader>`; `read_dir_names(path, max_names)` (`:32–44`); `RealFs` opens `File` (`:65–67`). |
| Limits error Display | No limit variants. | `{limit} limit exceeded at {logical}` (`:210`); `file_bytes`/`entries`/`depth`/`total_bytes` (`:166–175`). |
| Walk order | sorted `as_encoded_bytes`, depth-first pre-order, first failure in order; unclassified non-file ignored (`:321–354`). | Same sort and order (`:306`, `:325–326`); first failure in order; unclassified path `Ok(None)` (`:350`). |
| Duplicate keys / paths | `insert` overwrites; no path list. | `insert` overwrites (`:390`); `walk_campaign_with_paths` also returns every regular-file `PathBuf` in walk order (`:340–342`, `:408–426`). |
| Entry count | No counting. | Every listed name counts against `remaining`, classified or not (`:294–305`). |

AT22 status at base: the shared refusal caps tests exist in `crates/crpg-persist/tests/walk.rs` (`file_bytes` cap, `entries`, `depth`, `total`, Display and real fs cases; cited in F0l pack `docs/reviews/F0l-host-bootstrap-facts.md:578`); the godot private walker is still present at `core/authority.rs:164–370` with its refusal test at `authority/tests.rs:389`. No `crpg-testkit` limit/`WalkError` assertion was found at base: `grep -rn "walk_campaign\|WalkError\|WalkLimit" crates/crpg-testkit/tests` returns only `testkit/tests/game_definition.rs:16,35,41` (`walk_campaign` with `RealFs` and `WalkLimits` at `:41`, no `WalkError` match).


## 6. The scripts

`grep -rn "open_v4\|\.open(\|open(" apps/client --include=*.gd --include=*.tscn` was run over every `.gd` and `.tscn`; no `.tscn` calls the bridge directly (only `type="Script"` `ext_resource` lines).

**Scenes and their scripts** (no bridge call in the `.tscn`): `apps/client/project.godot:10` sets `run/main_scene="res://scenes/Adventure.tscn"`; `scenes/Main.tscn:5` → `scripts/Main.gd`; `scenes/Walk.tscn:5` → `scripts/Walk.gd`; `scenes/Adventure.tscn:5` → `scripts/Adventure.gd` (`extends "res://scripts/Walk.gd"`, `Adventure.gd:1`); `scenes/AdventureRt.tscn:5` → `scripts/AdventureRt.gd` (`extends "res://scripts/Adventure.gd"`, `AdventureRt.gd:1`).

**Script opens (production, `apps/client/scripts/`):**

| File:line | Call | Default campaign |
|---|---|---|
| `Main.gd:19` | `session.open_v4_ai(_campaign_dir(), "", "", OPEN_SEED)` (`OPEN_SEED := 1` `:5`) | `campaigns/fixtures/combat_basic` (`:55–59`) |
| `Walk.gd:32` | `session.open_v4_rt(_campaign_dir(), "", "", OPEN_SEED)` (`OPEN_SEED := 1` `:9`) | `campaigns/demo/walk` (`:152–156`) |
| `Adventure.gd:28` | `session.open_v4_walk(_campaign_dir(), "", "", OPEN_SEED)` (seed from `Walk.gd:9`) | `campaigns/demo/adventure` (`:159–163`) |
| `AdventureRt.gd:24` | `session.open_v4_walk_rt(_campaign_dir(), "", "", OPEN_SEED)` (seed from `Walk.gd:9`) | inherited `Adventure.gd:159–163` |

**What `Walk.gd` does for AI:** it has no AI call and never invokes `open_v4_ai`/`open_v4_walk*`; it opens `session.open_v4_rt` (`Walk.gd:32`). `open_v4_rt` passes `NpcDriver::Peer` (`core/mod.rs:260–279`, `:275`) and `open_v4_guarded` installs `NpcHook::new(npc, npc_sides).into_hook()` (`core/mod.rs:847`), so the non-player side is played by the bridge's peer NPC (`NpcHook::run`, `core/authority/v4.rs:77–111`) at 600 ms pacing (`authority.rs:30`, `:118–131`), not by `Host::drive_ai`. `grep -rn "AI\|ai" apps/client/scripts/Walk.gd` returns only comments/`_campaign_dir` lines (`:16,30,32,152–156`); `Walk.gd` polls once per frame (`:44`). By contrast `Main.gd` opens `open_v4_ai` (`ServerAi`, `ServerAiHook::new`), `Adventure.gd` `open_v4_walk` (`ServerAi`), and `AdventureRt.gd` `open_v4_walk_rt` (`ServerAiAnyMode`).

**Tests that call a bridge open (`apps/client/tests/`, run by Godot):**

- `load.gd:26` — `session.open(_campaign_dir(), "", "", 1)` (v2 embedded `open`).
- `movement.gd:146, 188, 253, 295` — `s.open_v4(move_dir, "", "Goblin", 1)`; `:230` — `s.open(basic_dir, "", "", 1)`.
- `adventure_session.gd:108–111, 114–115, 129` — `s.open_v4_walk(_dir, …, 1)` (including refusal cases); `:173` — `u.open_v4_rt(_dir, "", "", 1)`.
- `adventure_rt_session.gd:115–118, 121–122, 136` — `s.open_v4_walk_rt(_dir, …, 1)`; `:208` — `s.open_v4_walk(_dir, "", "", 1)`.
- `enemy_ai.gd:208, 210, 212, 216, 240` — `s.open_v4_ai(…)`; `:138` asserts `ClassDB.class_has_method("CrpgSession", "open_v4_ai")`.
- Source-token assertions on the scripts: `adventure.gd:292` (`open_v4_walk`), `adventure_rt.gd:279` (`open_v4_walk_rt`), `enemy_ai.gd:153` (`open_v4_ai`).
- Indirect opens through a scene's `_ready`: `walk.gd:26` loads `Walk.tscn` (`Walk.gd:32`); `adventure.gd:63` and `adventure_approach.gd:65` load `Adventure.tscn` (`Adventure.gd:28`); `adventure_rt.gd:63` and `adventure_rt_approach.gd:64` load `AdventureRt.tscn` (`AdventureRt.gd:24`); `smoke.gd:40`, `enemy_ai.gd:161` and `combat.gd:697` load `Main.tscn` (`Main.gd:19`).

**Save or load calls in `.gd`/`.tscn`:** not found. `grep -rn "save\|load" apps/client --include=*.gd --include=*.tscn` returns no `save_host_file`, `load_host_file`, `save_checkpoint`, `save_file` or bridge save/load call; the only `load` uses are `preload`/`Table.load`, `PackedScene.load` and test error strings (`apps/client/tests/load.gd:26` is `CrpgSession.open`, not a save load). No script calls a save or load method of `CrpgSession` because none exists (§7).


## 7. Save and load in the client today

**Not found.** The bridge exposes no save or load entry point:

- `CrpgSession` (`src/shell.rs:29–250`) has only `open`, `open_v4`, `open_v4_rt`, `open_v4_ai`, `controlled`, `render_positions`, `declare_move`, `move_to`, `halt`, `poll`, `view`, `submit_option`, `close`, `last_error`, `open_v4_walk`, `request_mode`, `open_v4_walk_rt` (each `#[func]` at `shell.rs:39–249`). No `save`/`load`/`restore`/`attach` `#[func]`.
- `BridgeCore` public methods (`src/core/mod.rs:181–549`): `new`, `open`, `open_v4`, `open_v4_rt`, `open_v4_ai`, `open_v4_walk`, `open_v4_walk_rt`, `request_mode`, `controlled`, `render_positions`, `declare_move`, `move_to`, `halt`, `view`, `last_error`, `poll`, `submit_option`, `close`; `open_v4*_with` and `open_on` are `pub(crate)`. No save/load/restore/attach method.
- `Cargo.toml` has no `crpg-persist` edge (`crates/crpg-godot/Cargo.toml:13–21`: `crpg-ai`, `crpg-core`, `crpg-data`, `crpg-net`, `crpg-script`, `crpg-server`, `crpg-sim`, optional `godot`).
- Search evidence: `grep -rn "save_host\|load_host\|save_checkpoint\|encode_host_save\|decode_host_save\|load_checkpoint" crates/crpg-godot apps/client` returns only one production-adjacent hit: the test helper `host_world_is_real_time` in `src/core/authority/v4/tests/walk_rt.rs:180–190`, which calls `host.save_checkpoint()` at `:185` to read the checkpoint JSON and is used by `the_goblin_fights_in_real_time` at `:411`. No serialization or file I/O exists in `shell.rs` or `core/mod.rs`.
- `crates/crpg-godot/AGENTS.md:261–265` states the same: "**A future save/load path must bind pages before the host's first operation.** `crpg-godot` has no save or load today, and a restored host is unbound (pages and runs are never saved); rebuild with `campaign_interpreter` and call `bind_event_pages` first thing, or a death the host commits first never reaches the pages."

So F0m-2 has no existing caller to change: the host construction path to extend is `open_guarded`/`open_v4_guarded` (`mod.rs:599–692`, `:696–895`), and the missing operations are `save_host_file`, `load_host_file` and `attach(.., SP)` (T196 manager edits `tasks/T196.md:1052–1053`).


## 8. Tests and goldens

### 8.1 Every test under `crates/crpg-godot/` that opens a host

Helpers: `core/tests.rs:100–126` (`open_fixture` `:100–106`, `open_and_poll` `:108–112`, `open_side` `:114–120`, `open_and_poll_side` `:122–126`); `core/authority/tests.rs:40–106` (`fixture_authority`, `Host::from_history` at `:68`); `core/authority/v4/tests.rs:231–239` (`open_v4` → `open_v4_with`) and `:242–250` (`open_v2` → `open_on`); `core/authority/v4/tests/rt.rs:126–144` (`open_rt` → `open_v4_rt_with`; `open_tb` → `open_v4_with`); session helpers in `v4/tests/walk.rs:173–181`, `walk_approach.rs:83–95`, `walk_approach_tb.rs:79–91`, `walk_rt.rs:90–106`, `ai.rs:26–33`. Line numbers are the `fn` lines.

- `src/core/tests.rs` (21 tests; all open a host or call `open`/`open_on` directly or via the helpers): `fixture_view_is_exact_and_rows_use_the_player_replica_map` `:139`; `open_failure_codes_and_precedence_leave_no_session` `:185`; `npc_fires_once_at_the_delay_and_never_twice_in_a_poll` `:253`; `idle_poll_changes_nothing` `:328`; `a_full_link_defers_the_next_frame_until_it_is_read` `:370`; `captures_are_acknowledged_every_poll` `:481`; `the_authority_hash_matches_an_independent_oracle` `:515`; `submit_precedence_and_a_successful_send` `:644`; `submit_precedence_pairs` `:673`; `gameplay_rejection_is_a_receipt` `:716`; `dropped_replies_are_intent_refused_not_fatal` `:769`; `oversized_frames_are_refused_without_fencing` `:811`; `corrupt_frame_fences_and_close_resets` `:825`; `time_regression_fences` `:860`; `argument_checks_run_before_the_session` `:876` (only refused `open_on`/bad arguments at `:880`, `:905`); `panics_are_caught_at_every_boundary` `:928`; `close_is_idempotent_and_keeps_the_error_text` `:993`; `an_absent_ruleset_is_campaign_invalid` `:1015`; `fixture_strike_discloses_every_event_field` `:1044`; `a_refused_frame_clears_the_pending_submit` `:1213`; `public_open_uses_the_128_frame_link` `:1236`.
- `src/core/tests/hostile.rs`: `replica_refusal_fences_like_br13` `:44` (opens at `:46`, reopens at `:112`, control `:124`). `v4_transfer_frames_route_to_the_pool` `:135` and `transfer_entry_stops_the_hand_off_exactly` `:187` build no host.
- `src/core/tests/pages.rs`: `the_goblin_dies_and_the_quest_completes_in_play` `:148`, `refused_pages_refuse_the_open` `:216`, `a_campaign_without_pages_binds_an_empty_interpreter` `:254`. `the_pages_fixture_is_combat_basic_plus_pages` `:67` only collects files.
- `src/core/smooth/tests.rs`: `walk_draws_between_samples` `:454`, `a_fenced_session_draws_its_last_view` `:512` (`open_v4_rt_with`).
- `src/core/client_v4/tests.rs`: `walk_open_grants_pools_and_nothing_else` `:1777` (`open_v4_walk_with` `:1785`).
- `src/core/authority/tests.rs`: `npc_results_keep_a_held_intent_and_fence_a_rejection` `:232` (`Host::new` `:233`); `npc_delivery_is_acknowledged_and_its_inflight_clears` `:525` (`fixture_authority` `:527`). `collect_campaign_refuses_the_same_shapes_as_the_cli_walker` `:389` runs the walker, no Host.
- `src/core/authority/v4/tests.rs`: every test except `the_bridge_never_ticks` `:783` (source scan, no open): `open_v4_binds_v4_and_the_area_and_runs_the_loop` `:391`, `first_settle_equals_v2_and_replies_published` `:430`, `move_fixture_anchors_both` `:478`, `declare_move_round_trip` `:510`, `lane1_receipts_come_back` `:568`, `refused_player_frame_is_intent_refused` `:627`, `npc_acts_through_the_hook_one_cycle_after_v2` `:678`, `npc_delivery_is_drained` `:736`, `server_side_endings_fence` `:826`, `move_entry_precedence` `:893`, `v4_playthrough_equals_v2` `:935`, `v4_open_failures` `:1001`, `close_ends_the_loop` `:1026`, `fa_1_pause_rights_are_the_least_privilege_default` `:1049`, `fa_2_npc_observed_tick_is_the_server_tick` `:1077`, `fa_3_npc_sides_table_chooses_a_cross_side_attack` `:1138`, `fa_4_read_error_maps_through_host_fault` `:1176`, `fa_5_close_ends_the_loop_without_a_live_host` `:1204`, `fa_6_declare_move_accepts_revision_zero` `:1237`.
- `src/core/authority/v4/tests/ai.rs` (opens: 8; no host: `ai_sides_numbers_side_strings` `:334` and pacer tests `:591`, `:614`, `:620`, `:633`): `ai_plays_the_goblin_on_the_server` `:149`, `ai_playthrough_equals_the_peer_npc` `:230`, `ai_never_plays_the_player` `:267`, `ai_hook_drains_the_npc_delivery` `:378`, `ai_hook_acknowledges_through_the_last_entry` `:435`, `ai_session_shutdown_is_host_closed` `:485`, `public_open_v4_ai_uses_the_server_ai` `:526`, `ai_open_precedence` `:544`.
- `src/core/authority/v4/tests/pages.rs`: `a_v4_ai_session_runs_pages` `:55`.
- `src/core/authority/v4/tests/rt.rs` (6, all open): `rt_open_publishes_the_walk_world` `:169`, `rt_move_to_walks_to_the_destination` `:219`, `rt_open_needs_round_ticks` `:289`, `controlled_and_render_positions_by_state` `:328`, `rt_open_precedence` `:381`, `public_open_v4_rt_is_real_time` `:449`.
- `src/core/authority/v4/tests/walk.rs` (11 open; `demo_data_pins_the_strike_range` `:810` only collects/loads): `walk_open` `:268`, `walk_open_precedence` `:319`, `the_goblin_waits_while_you_walk` `:384`, `request_mode_starts_the_fight` `:427`, `the_host_engages_when_you_walk_near` `:493`, `a_request_without_the_pause_right_is_refused` `:528`, `request_mode_precedence` `:547`, `the_party_wins_and_walks_on` `:586`, `movement_readout_follows_the_pool` `:670`, `reach_is_one_and_a_half_metres` `:714`, `v2_and_default_views_withhold_movement` `:780`.
- `src/core/authority/v4/tests/walk_approach.rs` (4, all open): `the_far_goblin_is_offered` `:197`, `a_click_walks_hero_1_in_and_it_strikes` `:225`, `a_floor_click_ends_the_approach` `:288`, `other_v4_sessions_read_no_twins` `:330`.
- `src/core/authority/v4/tests/walk_approach_tb.rs` (4, all open): `the_heroes_turn_offers_the_walk_up_strike` `:195`, `one_click_walks_and_strikes` `:228`, `walk_rt_sessions_offer_turn_twins_too` `:273`, `other_sessions_read_no_twins` `:290`.
- `src/core/authority/v4/tests/walk_rt.rs` (11, all open): `walk_rt_open` `:208`, `wr1b_walk_rt_open_keeps_the_walk_pause_rights` `:229`, `wr1c_public_walk_rt_open_keeps_real_time` `:249`, `walk_rt_open_precedence` `:271`, `the_goblin_waits_until_a_hero_comes_near` `:336`, `the_goblin_fights_in_real_time` `:383`, `a_hero_strikes_and_the_party_wins_in_real_time` `:429`, `orders_only_in_walk_rt_sessions` `:536`, `wr6c_orders_keep_the_turn_intents` `:623`, `wr6d_orders_keep_the_host_order` `:674`, `demo_data_strike_repeats_every_second` `:718`.
- `tests/bridge.rs` (2, both open): `fixture_opens_and_polls_to_the_expected_view` `:21`, `close_is_idempotent_through_the_public_api` `:61`.
- No host: `client/tests.rs` (12), `client_v4/tests.rs` except `:1777`, `errors/tests.rs` (2), `link/tests.rs` (3), `smooth/tests.rs` other 11; `tests/source_rules*.rs` (4).

### 8.2 Tests that pin an opening

- `tests/bridge.rs:21–56`: first view of `combat_basic` — revision 1 (`:26`), `net_ids [1,2]` (`:27`), names/sides `["Hero","Goblin"]` (`:28–29`), placements `0E/0F` (`:30–36`), health known (`:37`), `active() == 2` (goblin opening actor, `:43`) and the comment at `:40–42`; the named-encounter/side control is equal (`:48–55`).
- `src/core/tests.rs:139–180`: the same opening view (`:144–160`: revision 1, net_ids, names, sides, placements, active 2, round 0, empty options; comment "the goblin is the opening actor" `:153–155`). `open_failure_codes_and_precedence_leave_no_session` `:185–250` pins open refusal codes and precedence.
- `src/core/tests/pages.rs:148–214` (`the_goblin_dies_and_the_quest_completes_in_play`) and `:254–258` pin page binding on open; `refused_pages_refuse_the_open` `:216–252` pins page-refusal opens.
- `src/core/authority/v4/tests.rs:391–428` (`open_v4_binds_v4_and_the_area_and_runs_the_loop`: session wire 4/2, `nav_revision().is_some()`, link stats) and `:430–471` (`first_settle_equals_v2_and_replies_published`: first settle equals v2 `:441`, `net_ids [1,2]` `:442`, `active() == 2` `:443`, positions `[0;6]` `:444`, `position_known [0,0]` `:445`); `:935–999` (`v4_playthrough_equals_v2`).
- `src/core/authority/v4/tests/ai.rs:149–229` (`ai_plays_the_goblin_on_the_server`), `:230–266` (`ai_playthrough_equals_the_peer_npc`), `:526–543` (`public_open_v4_ai_uses_the_server_ai`: `open_v4_ai` vs `open_v4` control).
- `src/core/authority/v4/tests/rt.rs:169–212` (`rt_open_publishes_the_walk_world`: net_ids `[1,2,3]` `:177`, names `:178–181`, sides `:182–185`, positions `:187–190`, `active() == 0` `:192`, controlled `[1,2]` `:194`, render_positions `:195–199`; turn-based control active non-zero `:203–210`); `:449–462` (`public_open_v4_rt_is_real_time`).
- `src/core/authority/v4/tests/walk.rs:268–312` (`walk_open`: net_ids `[1,2,3]` `:271`, names `["Hero","Hero","Goblin"]` `:272`, sides `["Heroes","Heroes","Goblins"]` `:273`, positions `:274–277`, active 0 `:278`, controlled `[1,2]` `:280`, pause rights `:282–291`, movement `[6,6,-1]` `:292–293`, health `:295–297`; rt control `:301–307`; ai control `:310–311`); `:384–425` (`the_goblin_waits_while_you_walk`), `:427–491` (`request_mode_starts_the_fight`), `:493–526` (`the_host_engages_when_you_walk_near`), `:586–643` (`the_party_wins_and_walks_on`).
- `src/core/authority/v4/tests/walk_rt.rs:208–222` (`walk_rt_open`: controlled `[1,2]` `:211`, active 0 `:212`, names `:213`, movement `:214`, `fight_mode == RealTime` `:216`, `engaged() == false` `:217`; walk control turn-based `:220–221`), `:229–246` (pause rights), `:249–269` (`wr1c_public_walk_rt_open_keeps_real_time`), `:336–381` (`the_goblin_waits_until_a_hero_comes_near`).
- `src/core/authority/v4/tests/walk_approach.rs:197–223` and `walk_approach_tb.rs:195–226` (opening options/approach), `walk_approach.rs:225–286`, `walk_approach_tb.rs:228–271`.
- `src/core/client_v4/tests.rs:1777–1813` (`walk_open_grants_pools_and_nothing_else`: hero pools granted, effects/stats/tags withheld; goblin row withheld).
- Other opening-adjacent pins: `src/core/tests/pages.rs:216–252` (`refused_pages_refuse_the_open`); `v4/tests/ai.rs:591–641` (`AI_STEP_DELAY_MS == 600`); `v4/tests/walk_rt.rs:180–190` (`host_world_is_real_time`, `save_checkpoint`).

### 8.3 Goldens

- Under `crates/crpg-godot/`: **none**. `find crates/crpg-godot -iname "*golden*"` returns no files; `grep -rn "golden" crates/crpg-godot` returns no matches.
- `game_parity` (AT16, F0m-1/F0m-2) does not exist at base: `grep -rn "game_parity" crates/ apps/` returns no matches; `find crates/crpg-server/tests -iname "*game_parity*"` returns nothing. T196h plans `crates/crpg-server/tests/fixtures/game_parity/` and `tests/game_parity.rs` (`tasks/T196.md:871–904`); F0m-1 is to add the `crpg-godot` per-target golden over that fixture (T196 manager edits `tasks/T196.md:1050–1052`).

### 8.4 Godot binary and `engine` feature

- **No test under `crates/crpg-godot/` needs the Godot binary or the `engine` feature.** The `engine` feature is `engine = ["dep:godot"]` (`Cargo.toml:9–10`); only `lib.rs:14–15` names it (`#[cfg(feature = "engine")] mod shell;`); `shell.rs` has no `#[test]`; `grep -rn "feature = \"engine\"" crates/crpg-godot` returns only `lib.rs:14`. `cargo test -p crpg-godot --locked` runs all the above with default features (`crates/crpg-godot/AGENTS.md:106`).
- The tests that need the Godot binary are the GDScript suites under `apps/client/tests/` (not under `crates/crpg-godot/`), run by the `client` CI job after `cargo build -p crpg-godot --features engine` (`.github/workflows/ci.yml:225–227`). The `ci.yml` steps run ten scripts and their missing-campaign controls (`ci.yml:314–468`; grep `tests/.*\.gd` `ci.yml`): `load.gd`, `smoke.gd`, `hud.gd`, `scene_sync.gd`, `movement.gd`, `walk.gd`, `combat.gd`, `enemy_ai.gd`, `adventure_session.gd`, `adventure.gd`. `crates/crpg-godot/AGENTS.md:135–141` also lists `adventure_rt_session.gd`, `adventure_rt.gd`, `adventure_rt_approach.gd` and `adventure_approach.gd`, but `grep -n "tests/.*\.gd" .github/workflows/ci.yml` shows no step for them at base. The `check` job's BR-21 only queries the graph with `--features crpg-godot/engine` (`ci.yml:154–174`, no build).


## 9. Guards

### 9.1 Source-walk tests

- `crates/crpg-godot/tests/source_rules.rs:83–157` (`the_core_has_no_engine_clock_or_bare_core_path`, K31): scans every `src/**/*.rs` after stripping `//` comments (`:15–72`); `client.rs` and `link.rs` may not name `crpg_server`, `crpg_sim`, `EntityId`, `authority` (`:90–109`); every non-test file under `src/core/**` may not name `f32`, `f64`, `HashMap`, `HashSet`, `Instant`, `SystemTime` (`:112–132`) and may not contain `thread::spawn` (`:127–131`); `core/mod.rs`'s first crate attribute must be `#![forbid(unsafe_code)]` (`:134–140`); no bare `core::` path anywhere in `src` (`:142–149`); control: `authority.rs` names `crpg_server` and `EntityId` (`:151–156`).
- `crates/crpg-godot/tests/source_rules.rs:190–221` (`the_crate_has_exactly_one_unsafe_on_the_extension_impl`, K32): `lib.rs` has 0 `unsafe` tokens, `shell.rs` exactly 1, on `unsafe impl ExtensionLibrary for CrpgExtension` (`:207–209`), with a `SAFETY:` comment block above it (`:210–211`).
- `crates/crpg-godot/tests/source_rules_smooth.rs:40–63` (`smooth_names_nothing_it_must_not`, SR1): `core/smooth.rs` names none of `crpg_server`, `crpg_sim`, `EntityId`, `authority`, `f32`, `f64`, `HashMap`, `HashSet`, `Instant`, `SystemTime` (`:43–56`); control names `crpg_server` in `authority.rs` (`:60–62`).
- `crates/crpg-godot/tests/source_rules_v4.rs:40–53` (`client_v4_never_names_the_authority`, A8/B-A10): `core/client_v4.rs` names none of `crpg_server`, `crpg_sim`, `EntityId`, `authority` (`:43–45`); control `authority.rs` (`:49–52`).
- `crates/crpg-godot/src/core/authority/v4/tests.rs:783–819` (`the_bridge_never_ticks`, B-B9): `core/authority/v4.rs` and `core/mod.rs` name none of `ingest_move`, `ingest_transfer`, `take_move_receipts`, `take_samples`, `acknowledge_captures`, `Instant`, `SystemTime` (`:791–805`) and contain none of `.advance(`, `.pump(`, `thread::spawn` (`:806–812`); control: `authority.rs` contains `.pump(` (`:815–818`).

### 9.2 `Debug` pins and test seams

- No `Debug`-format output pin exists under `crates/crpg-godot/`: `grep -rnE '\{:\?\}|\{:#\?\}|assert_debug|dbg!' crates/crpg-godot` finds only `{:?}` used as failure-argument formatting inside `authority/v4/tests/walk.rs:237,407,461,538,572,599,679,690,698,705`, not an equality assertion on a `Debug` string. No `#[derive(Debug)]` test assertion appears (`grep -rn "Debug" crates/crpg-godot/tests crates/crpg-godot/src/core/tests*` → only production derives).
- The test-only fault/observation seams are `#[cfg(test)]`-gated and compiled out of the library (`crates/crpg-godot/AGENTS.md:148–151`): `Probe { Open, Poll, Submit, Close, LiveDrop }` (`core/mod.rs:117–130`), `BridgeCore::probe` / `Live::probe` (`:68–69`, `:91–92`), probe panics (`:133–139`, `:551–554`, `:607–610`, `:708–711`, `:1054–1057`, `:1088–1091`, `:1263–1266`), `Authority` accessors `host/player/npc/bound/npc_submitted` (`authority.rs:618–644`), `BridgeCore::{runner, v4_peers, v4_link}` (`mod.rs:1386–1411`), `ClientV4::{live_for_test, outbox, smoother}` (`client_v4.rs:638–666`), `LocalLink::queued` (`link.rs:68–71`), and a test-only `ClientV4::step` (`client_v4.rs:117–118`). Tests that set `Probe` directly: `core/tests.rs:903–981`, `v4/tests.rs:924`, `v4/tests/walk.rs:576`, `smooth/tests.rs:534`.

### 9.3 `tools/lint/deps.py` for `crpg-godot`

- `ALLOWED` row (`tools/lint/deps.py:47–75`): `"crpg-godot": (None, set())` (`:74`) — every workspace crate is allowed as a dependency and it excludes none; `GODOT_CRATE = "crpg-godot"` (`:78`); only `crpg-godot` may depend on `godot` and only it is exempt from the forbid-unsafe rule (`:12–17`, checked in `tools/lint/test_deps.py:297–301`). `crpg-godot` is excluded from `crpg-testkit`, `crpg-server` and `crpg-cli` rows (`:71–73`); `crpg-testkit` may not depend on it (`test_deps.py:303–310`).
- Manifest at base (`crates/crpg-godot/Cargo.toml:13–21`): crpg-ai, crpg-core, crpg-data, crpg-net, crpg-script, crpg-server, crpg-sim, optional `godot = { version = "=0.5.5", optional = true, features = ["api-4-7"] }`; `engine = ["dep:godot"]` (`:9–10`). It has no `crpg-game` or `crpg-persist` edge yet; ADR F0m-1 asks both (`docs/adr/0039-crpg-range-and-scope.md:1660`).
- `tools/lint/determinism.py` does not scan `crpg-godot`: `CRATES = ["crpg-core", "crpg-rules", "crpg-sim", "crpg-nav", "crpg-ai", "crpg-game"]` (`:69`), `NO_FLOAT_CRATES` (`:71`), `NO_F64_CRATES` (`:73`).

### 9.4 CI jobs that run `crpg-godot`

- `guard` (`.github/workflows/ci.yml:43–86`): on pull requests, runs the merge-base lints `python tools/lint/deps.py` (`:84`), `determinism.py` (`:85`), `python -m unittest discover -s tools/lint -p "test_*.py" -v` (`:86`).
- `check` (`.github/workflows/ci.yml:102–186`; matrix `ubuntu-latest`, `windows-latest`): BR-21 default graph holds no godot-family package and the engine control `--features crpg-godot/engine` resolves `godot v0.5.5` (`:154–174`); `cargo fmt --all -- --check` (`:175`); `cargo clippy --workspace --all-targets --locked -- -D warnings` (`:182`); `cargo test --workspace --locked` (`:184`) — runs `crpg-godot`'s default-feature Rust tests. Documentation-only PRs skip these Rust steps (`:124–148`).
- `client` (`.github/workflows/ci.yml:192–499`, `windows-latest`): `cargo clippy -p crpg-godot --features engine --all-targets --locked -- -D warnings` (`:225`); `cargo build -p crpg-godot --features engine --locked` (`:227`); licence-notice check over the resolved godot packages (`:229–246`); downloads and verifies Godot 4.7.2 (`:268–294`); seeds the extension list (`:296–303`); imports `apps/client` (`:305–312`); runs each Godot script gate and controls: `load.gd` (`:314–332`), `smoke.gd` (`:334–352`), `hud.gd` (`:354–361`), `scene_sync.gd` (`:363–370`), `movement.gd` (`:372–379`), `walk.gd` (`:381–399`), `combat.gd` (`:401–419`), `enemy_ai.gd` (`:421–439`), `adventure_session.gd` (`:441–448`), `adventure.gd` (`:450–468`); then stages the client slice artifact `crpg-client-slice-windows-x86_64` (`:470–499`). The four `AGENTS.md:135–141` gates `adventure_rt_session.gd`, `adventure_rt.gd`, `adventure_rt_approach.gd` and `adventure_approach.gd` have no `ci.yml` step (`grep -n "tests/.*\.gd" .github/workflows/ci.yml`).
- `server-artifacts` (`.github/workflows/ci.yml:501–550`) builds `crpg-server` and asserts its graph holds no godot package (`:543–550`), not `crpg-godot`.
- Lint jobs: `lint-architecture` (`:589–599`) runs `deps.py`; `lint-determinism` (`:601–611`) runs `determinism.py`; `lint-selftest` (`:613–631`) runs the lint self-tests on both OSes; `deny` (`:569–587`) cargo-deny.


## 10. Risks

- Unbounded private walker remains at base: `crates/crpg-godot/src/core/authority.rs:164–370` has no limits and reads whole files (`:217–219`), against A3.3's required bounded shared walker and deletion (`docs/adr/0039-crpg-range-and-scope.md:1080`, `:1081–1091`, `:1095–1100`).
- Walker error mapping differs: godot uses `Fault` codes `CampaignIo`/`CampaignInvalid` with detail strings (`authority.rs:223–228`, `:352–368`) while `WalkError<E>` is typed (`crates/crpg-persist/src/walk.rs:179–213`), and existing tests pin those exact texts/codes (`authority/tests.rs:389–476`; ADR `:1073–1076`).
- Test hosts are built directly with `Host::from_history` (`authority/tests.rs:40–106`, `:68–76`; `core/tests.rs` opens) and `Host::new` (`authority/tests.rs:233–241`); a move to `Host::start`/`attach` touches these helpers.
- The production host builders call only `Host::from_history` (`mod.rs:628–635`, `:740–747`) and v4 wraps `LocalHost::new`/`local.attach`/`spawn` (`mod.rs:868–874`); `Host::start`/`attach` and `Bootstrap` do not exist at base (no `crpg-game` edge in `crates/crpg-server/Cargo.toml`; §1), so F0m-1 depends on unbuilt F0l (`docs/adr/0039-crpg-range-and-scope.md:1813`; `tasks/T196.md:1045–1053`).
- Sides currently come from display text: `Presentation::combatant`'s side branch (`authority.rs:442–448`) feeds the player/NPC split (`mod.rs:1025`) and presentation rows (`authority.rs:726–735`); tests pin display strings differing per campaign (`authority/v4/tests/walk.rs:273` `["Heroes","Heroes","Goblins"]` vs `authority/v4/tests/rt.rs:180–185` `["Hero","Hero","Goblin"]`).
- Opening reads no `Campaign.entry`, `players` or seat plan: `grep -rn "players\|\.entry\b\|seat" crates/crpg-godot/src` returns no matches; an empty encounter id picks the first `Document::Encounter` in document order via `first_encounter` (`authority.rs:691–699`; `mod.rs:942–950`), which A3.4 retires (`docs/adr/0039-crpg-range-and-scope.md:947–948`, `:1110–1111`).
- Only one encounter starts, by direct `history.start_encounter_in_mode` (`mod.rs:975–978`); there is no `Campaign.entry` start, no `EntryEncounter`/`engage` rule and no creature-record placement in `crpg-godot` (T196c C-2–C-4, `tasks/T196.md:374–396`).
- Settings preset: no `HostSettings::single_player()` caller exists in `crates/crpg-godot`; `Host::from_history` gives `multiplayer()` (`crates/crpg-server/src/host.rs:1153`) and only `ServerAiAnyMode` overrides `fight_mode` (`mod.rs:758–766`); F0m-1/F0m-2 require `Bootstrap { single_player() + overrides }` and `attach(.., SP)` (`tasks/T196.md:1045–1047`, `:1052–1053`; AT24 `docs/adr/0039-crpg-range-and-scope.md:1965`).
- `Walk.gd` is not on the server AI: it calls `session.open_v4_rt` (`apps/client/scripts/Walk.gd:32`), which sets `NpcDriver::Peer` (`core/mod.rs:274–275`, `:847`), while row F0m-1 requires "`Walk.gd` on the server AI" (`docs/adr/0039-crpg-range-and-scope.md:1813`).
- AI code to delete is duplicated and test-coupled: `ServerAiHook`, `AiPacer`, `ai_sides` (`authority/v4.rs:119–239`) are named by `v4/tests/ai.rs:13,473,591–640`; the server `AiDriver` the row wants does not exist at base (`tasks/T196.md:488–503`; no `AiDriver` in `crates/crpg-server/src`).
- No client save/load path exists: `CrpgSession` (`shell.rs:39–249`) and `BridgeCore` (`mod.rs:181–549`) expose no save/load and `crpg-godot` has no `crpg-persist` edge (`Cargo.toml:13–21`); the only save call is test-only `save_checkpoint` (`authority/v4/tests/walk_rt.rs:180–190`), leaving F0m-2 an entirely new path (`tasks/T196.md:1052–1053`).
- Page binding is manual and first at both starts (`mod.rs:640`, `:752`) with the known restore trap (`crates/crpg-godot/AGENTS.md:261–265`); A3.4 moves this to `attach` (`docs/adr/0039-crpg-range-and-scope.md:1114–1130`).
- Test seams are compiled only under `#[cfg(test)]` and tied to internal `Live`/`LiveV4` fields (`mod.rs:68–100`, `:117–139`, `:1386–1411`; `client_v4.rs:638–666`; `authority.rs:618–644`), so every restructuring of host construction can break them.
- Manual-clock open helpers (`v4/tests/rt.rs:126–144`, `walk.rs:173–181`, `walk_rt.rs:90–106`, `walk_approach.rs:81–95`) and `smooth/tests.rs:454–574` call `pub(crate)` `*_with` with explicit seed `1` and modes, pinning today's private open signatures.
- Four Godot gates named in `crates/crpg-godot/AGENTS.md:135–141` (`adventure_rt_session.gd`, `adventure_rt.gd`, `adventure_rt_approach.gd`, `adventure_approach.gd`) have no step in `.github/workflows/ci.yml` (grep `tests/.*\.gd` returns only the ten run through `:468`).
- `crpg-godot` is not scanned by `tools/lint/determinism.py` (`CRATES` `:69`, `NO_FLOAT_CRATES` `:71`, `NO_F64_CRATES` `:73` omit it) and its `deps.py` row allows every workspace crate (`tools/lint/deps.py:74`), so the two new F0m-1 edges (`docs/adr/0039-crpg-range-and-scope.md:1660`) are permitted by the row but not constrained to specific crates by it.


## Agent log

- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T197-facts · Recorded the exact base-commit facts for the F0m-1/F0m-2 Godot embedding contracts: ADR and T196 asks, every open path, the delete list, both walkers, scripts, absent save/load, tests/goldens, guards and risks.
