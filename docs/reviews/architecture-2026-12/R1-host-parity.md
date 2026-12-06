# R1: Is single-player the same server as multiplayer?

Pass R1 of the [architecture review programme](README.md). Feeds ADR-0039 A3
(one game bootstrap, [finding 3.6](00-external-review-evaluation.md)). Checked
against the working tree at `b2c1e44` (branch `mgr/session-126-batch`). Nothing
was built or run; every claim is from reading the source, and each cites
`file:line`.

## Verdict

**No.** The *server core* is one thing: a single `Host`, one `HostLoop`, one
`runner`, one `drive_ai`, one wire codec. The *bootstrap* around it is not. The
embedded path turns a campaign on disk into a running host (walk, load,
validate, compile pages, start the encounter, derive bounds, grants and AI
sides). The dedicated binary has no such path at all: it loads a hand-made
save plus three hand-written JSON files of runtime ids, and it never builds or
binds the campaign's event pages. A third host, `crpgc play`, is not a `Host`
at all. The user's rule ("single player is the same server, running in the
background") holds for the loop and fails for what the loop is given to run.

What is already the same (do not disturb): both hosts run one `Host`
(`crates/crpg-server/src/host.rs:1048`), driven by `HostLoop` and the runner
(`crates/crpg-server/src/run.rs:111`, `runner.rs:1-12`), through the
`Hosting` trait (`run.rs:37`), whose two implementations are `LocalHost`
(`run.rs:333`) and `QuicHosting` (`run.rs:878`). The embedded client talks to
the host through encoded frames over a `LocalClient` link
(`crates/crpg-godot/src/core/mod.rs:868-873`), so the authority boundary of
ADR-0012 point 4 (`docs/adr/0012-windows-primary-platform.md:30-33`) is
respected: the client holds no `&Host` to mutate. AI decisions in the two
server-AI modes call the same `Host::drive_ai` (`mod.rs:830,843`;
`main.rs:780`). That is a good base. The defects are all in what is built
around it.

## 1. Bootstrap, step by step

Legend: **E** = Godot embedded (`crpg-godot`), **D** = dedicated binary
(`crpg-server` `main.rs`), **P** = `crpgc play` (`crpg-cli`).

| # | Step | E (crate, evidence) | D (crate, evidence) | P (crate, evidence) |
|---|---|---|---|---|
| 1 | Read campaign directory | `crpg-godot`, private walker `authority.rs:272` | **none**; the config names only a campaign id and a version text (`main.rs:156-159`) | `crpg-cli`, its own walker `main.rs:1135` |
| 2 | Load and validate | `crpg_data::load_campaign` and `validate`; any finding refuses (`mod.rs:920-929`) | **none**; `main.rs` imports no `crpg_data` (`main.rs:27-42`), and `crpg-server` has no `crpg-data` edge (`Cargo.toml`, deps at `:8-52`) | same calls (`play.rs:58-65`) |
| 3 | Compile event pages | `crpg_script::campaign_interpreter` (`mod.rs:932-940`) | **none**; no `crpg_script` import in `main.rs` | none |
| 4 | Choose encounter, assemble `EncounterSpec` | `SpecParts::load` (`authority.rs:746-849`, `mod.rs:967`) | **none** | `CombatAdapter` (`combat_apply.rs:250-285`), a second copy |
| 5 | Start encounter into a world | `HistoryWorld::start_encounter_in_mode` (`mod.rs:975-978`) | **none**: `load_host_file` restores a save made elsewhere (`main.rs:731-733`) | `adapter.start` into a bare `World::new` (`play.rs:79-83`), no `HistoryWorld`, no `Host` |
| 6 | Wrap in `Host` | `Host::from_history`, config `V2`, incarnation 1 (`mod.rs:740-747`) | `load_host_file` and `Host::restore`, paused with reason `Restore` (`host.rs:1106-1125`), unpaused at `main.rs:743` | none |
| 7 | Bind event pages | `host.bind_event_pages` first thing (`mod.rs:640`, `:752`) | **never**; `Host::restore` leaves `pages: None` (`host.rs:1100`, `:1106-1125`) | none |
| 8 | Area bounds and nav | from the encounter's area document (`authority/v4.rs:26-52`, `mod.rs:755`); v2 open binds none (`mod.rs:628-641`) | operator-typed `area` min/max in JSON (`main.rs:171-179`, `:736-740`) | none |
| 9 | Host settings | defaults (`HostSettings::multiplayer`, `host.rs:1091`); only `fight_mode` set, in one mode (`mod.rs:758-766`) | defaults; no config key, and settings are not in the checkpoint (no match in `checkpoint.rs`) | n/a |
| 10 | Seats: control grants, disclosure, facts, pause rights | derived from the campaign: `grants` (`authority.rs:647-675`), own-pool facts (`mod.rs:772-790`), side split by display text (`mod.rs:1022-1030`) | operator-typed invitations keyed by **runtime `EntityId`** (`main.rs:181-195`, `:283-284`, `:681-704`) | n/a |
| 11 | AI | `ServerAiHook` (paced, gated) or the bridge's own `NpcHook` (`authority/v4.rs:55-239`, `mod.rs:820-848`) | closure over `quic.drive_ai`, every cycle, no pacer, no gate (`main.rs:778-784`) | a first-attack rule in the terminal loop (`play.rs:210-228`) |
| 12 | Loop and clock | `runner::spawn(HostLoop::new(local, 0), clock)` (`mod.rs:874`) | `runner::spawn(HostLoop::new(hosting, START_MS), SystemClock::starting_at(..))` (`main.rs:793-797`) | a `loop` over stdin (`play.rs:102-132`) |
| 13 | Save and load | **none**: "`crpg-godot` has no save or load path" (`docs/architecture/crpg-godot.md:727-729`) | save on quit, load at start (`main.rs:533`, `:731`) | none |
| 14 | Players, auth, transport | one in-process link, one player peer (`mod.rs:868-873`) | invitations, QUIC, resume (`main.rs:660-771`) | n/a |

Who produces a dedicated server's first save? No production code does. The
only writers of a host save are the server's own quit path
(`main.rs:533`) and server tests that build a fixture world by hand
(`crates/crpg-server/tests/dedicated_smoke.rs:100`, `:755-757`). There is no
`crpgc` command for it either (`tasks/BACKLOG.md:144` lists "generate the
dedicated server's invitation, AI and area files" as *proposed*, and says
nothing about the save itself or about pages). `crpg-cli` does not depend on
`crpg-server` (`crates/crpg-cli/Cargo.toml:6-30`).

### Capabilities one host has and another lacks

| Capability | E | D | P |
|---|---|---|---|
| Event pages and quest transitions | yes | **no** | no |
| Campaign content on the host at all | yes | **no** (only a save) | yes |
| Content validation at start | yes | **no** | yes |
| Start a game from a campaign | yes | **no** | yes (bare world) |
| Save and restore | **no** | yes | no |
| Multiple players, invitations, QUIC, resume | no | yes | no |
| The "what can I do" options list (`legal_intents`, `approach_intents`, `legal_orders`) | yes, by in-process `Host` reads | **no wire message carries it** | prints `legal_actions` straight from the sim |
| Display names, sides and ability names | built from the local campaign | not available to remote clients | built from the local campaign |
| AI | server AI or bridge AI | server AI, unpaced | a third rule |
| Navigation bounds | from the campaign | from operator JSON | none |
| Settings preset (single-player vs multiplayer) | never selected | never selectable | n/a |

## 2. Findings

### F1. The dedicated server never runs event pages or quests (critical)

`main.rs` builds no interpreter and calls no `bind_event_pages`; a repo-wide
search finds the two bind calls only in `crpg-godot` (`mod.rs:640`, `:752`).
`Host::restore` always leaves the pages unbound (`host.rs:1100`, `:1106-1125`),
and the page binding is "never saved" (`host.rs:1040-1042`,
`host/pages.rs:11-12`). So a campaign with "when the goblin dies, set the quest
to Completed" works in single-player and silently does nothing on a dedicated
server. Nothing tells the operator: the start line reports `nav=` and `ai=` but
not pages (`main.rs:819-824`). This was a decision, not an accident:
`docs/architecture/crpg-godot.md:698-700` ("the server still reads no
campaign, and `crpg-godot` is the one embedding that builds the pages") and
`tasks/T168.md:1042-1043` ("`crpg-server` keeps no `crpg-data` edge"). The
T168 contract also says "a restored host is unbound ... and the embedding
rebinds before its next operation" (`tasks/T168.md:243-247`), but the only
embedding that restores a host is the dedicated binary, and it got no rebind.
Same defect as R0 finding 3.6; confirmed.

Recommendation: A3 (below). Until then the dedicated server must refuse to
start a campaign that has pages, instead of dropping them.

### F2. There is no production path from a campaign to a dedicated server (critical)

See the step table, rows 1 to 6. The dedicated server is a host *restorer*, not
a host *builder*. It cannot start a new game, so the claim "the same campaign
runs on both hosts" is not just untested but not expressible. The save's
identity check compares an operator-typed id and version text against the
save's header (`save.rs:87-94`, `:252-259`, `main.rs:156-159`, `:727-730`); the
server never sees the campaign files, so the check cannot tell a save of this
campaign from a save of an edited copy (no content digest). The same
text-identity weakness is for R4 to weigh.

Recommendation: A3 below; add a content digest to the save identity as part of
the same task family (medium).

### F3. Seats are hand-typed runtime ids on the dedicated server (high)

The invitations file, the AI file and the grants are keyed by runtime
`EntityId` (`main.rs:188`, `:284`, `:322`), which exist only after an
encounter starts. The embedded path derives all of it from the campaign
(`mod.rs:1017-1030`, `authority.rs:647-675`). So the operator must start the
encounter once, read the minted ids, and type them; the two hosts cannot
agree on grants by construction. The backlog row for it is a CLI generator
(`tasks/BACKLOG.md:144`), which treats the symptom (a file to generate) and not
the cause (a second derivation of the same facts).

### F4. AI is built three ways and decided in the client crate (high)

- Pacing and gating live in `crpg-godot`: `AiPacer`, `AI_STEP_DELAY_MS = 600`,
  `ServerAiHook` with its `TurnOnly`/`AnyMode` gate (`authority/v4.rs:119-239`).
  The dedicated server's hook calls `drive_ai` every 50 ms cycle with neither
  (`main.rs:778-784`). The same campaign gets different AI timing, so it gets
  different state in real time. `tasks/BACKLOG.md:183` knows ("F-ai-hook-home")
  and rates it a proposal.
- The embedded modes `open`, `open_v4` and `open_v4_rt` use the bridge's own
  NPC (`NpcDriver::Peer`, `mod.rs:235`, `:275`; rule `choose_npc` at
  `authority.rs:34-51`, hook `authority/v4.rs:55-117`). The shipped Walk scene
  uses `open_v4_rt` (`apps/client/scripts/Walk.gd:32`). That is an AI decision
  rule inside the client crate: a stand-in for a server duty.
- Hostility is decided from **display text**: a combatant's side is the
  localised faction name, falling back to the creature's name text
  (`authority.rs:442-447`), and `ai_sides` numbers those strings
  (`authority/v4.rs:155-170`, `mod.rs:822-846`). Two factions with the same
  display name merge into one side; the authored `Faction.relations`
  dispositions (`crates/crpg-data/src/document.rs:382-395`) are not read. The
  dedicated server takes sides from an operator file (`main.rs:307-325`).
  Three derivations of "who is an enemy", none from the authored relation.
- `crpgc play` has a fourth rule (`play.rs:210-228`).

### F5. The single-player/multiplayer difference is not applied anywhere (medium)

The design intent is clear and good: the *same* server with different
`HostSettings`. The presets exist (`host.rs:513`, `:524`), but
`HostSettings::single_player()` is called only from tests
(`crates/crpg-server/tests/host_pause.rs:421`, `host_rt_fight.rs:810`), the
embedded host runs the `multiplayer()` default (`host.rs:1091`), and the
dedicated server cannot choose at all (no config key; settings are not
checkpointed, so every restore returns to the default). The one embedded
override is in the any-mode path (`mod.rs:758-766`). The auto-pause rules a
single-player game is meant to have are therefore never in force.

### F6. The embedded client reads state a remote client cannot (high)

A session's "options" (legal intents, approach intents, orders) come from
direct `Host` reads submitted to the runner thread
(`mod.rs:1196-1202`, `authority/v4.rs:251-316`). The QUIC adapter has no
equivalent (`legal_intents` does not appear in `crates/crpg-server/src/quic.rs`),
and ADR-0033 rejected a wire message for options "now"
(`docs/adr/0033-godot-bridge.md:491-492`). So the single-player client and a
networked client are different programs: the former is told what it may do; the
latter would have to compute it. "Exactly the same as multiplayer" cannot hold
for the client contract until the options (or an equivalent) travel on the wire.

### F7. Presentation data comes from the client's own copy of the campaign (medium)

Names, sides and ability names are built in the client crate from the local
campaign (`authority.rs:374-459`, `mod.rs:814-819`). ADR-0033 says as much:
"it works because single player has the whole campaign on disk. A remote client
needs a disclosed presentation field" (`docs/adr/0033-godot-bridge.md:248-250`).
A remote client has no campaign on disk in the intended product shape. Also
`CombatHud.gd:160-169` derives the winner from `sides()` and `dead()`; this is
display only (the host already discloses `encounter_end`, `authority.rs:672`),
so low, but it is a rule the client should read, not compute.

### F8. Three copies of the campaign-to-encounter glue (medium)

The walker, the validate-and-load sequence and the `EncounterSpec` assembly
exist in `crpg-cli` (`main.rs:1135`, `combat_apply.rs:250-285`) and in
`crpg-godot` (`authority.rs:272`, `:746-849`), with a test that the two walkers
refuse "the same shapes" (`authority/tests.rs:389`). ADR-0033 listed the hoist
as an unnumbered follow-on and warned of "three small copies"
(`docs/adr/0033-godot-bridge.md:530-536`); it was never done. This is where the
dedicated server's missing bootstrap would have been a third copy.

### F9. `crpgc play` is a sim-only demo, not a host (low as a tool, medium as a trap)

`play.rs:79-83` and `:128` run a bare `World` and `perform_action`; the module
doc says "no rule, RNG, or combat state lives here" (`play.rs:7-8`) but it owns
the NPC rule, side naming and the turn loop. It has no pages, quests, AI, nav,
save or `Host`. As a terminal demo this is fine. The risk is that its
behaviour, its hash domain (a `World` hash, not `Host::authority_hash`,
`host.rs:1158`) and its goldens look like "the game" and are not. State this
in `crates/crpg-cli/AGENTS.md`, or re-host it on the shared bootstrap later.

### F10. Single-player cannot save (high, product)

The embedded host has no save or load (`docs/architecture/crpg-godot.md:727-729`;
`crpg-godot` has no `crpg-persist` edge). Saving exists only on the dedicated
path. Once A3 exists, a save-capable single-player is a thin task; today it is a
capability the shipped player has not got.

### F11. Area bounds and the nav mesh differ in source (medium)

Embedded takes bounds from the encounter's area (`authority/v4.rs:26-52`);
dedicated takes whatever the operator typed (`main.rs:736-740`), and the mesh
is host state that is not saved (`nav.rs:12-13`), so each restart depends on
the config. Both bake the same obstacle-free box (`nav.rs:64-81`), so there is
no content divergence yet, but there is no shared source either.

## 3. Server duties in the client: presentation versus authority

Searched `crates/crpg-godot/src` and `apps/client/scripts` for anything that
decides rules, ticks, drives AI, mutates authoritative state or builds content.

| Item | Where | Class |
|---|---|---|
| Ticking and pause | the runner thread owns the clock; `poll` does not tick (`mod.rs:1132-1218`) | server, correct |
| Replica application, view building, smoothing | `client_v4.rs`, `smooth.rs` (`client_v4.rs:1-12`: "decides no rule") | presentation, correct |
| Click to actor choice, pick radius, selecting the active hero | `Walk.gd:86-107`, `Pick.gd:39-60`, `Adventure.gd:43-46` | presentation (selection); intent still validated by the host |
| "First option against the target" | `Pick.gd:63-72` | presentation over a host-offered list |
| Proxy placement by side and rank in the combat scene | `SceneSync.gd:54-62` | presentation (invented layout in a position-less v2 view) |
| Winner text | `CombatHud.gd:160-169` | presentation derived from state; prefer the disclosed end fact (low) |
| **NPC decision rule and pacing** | `authority.rs:34-51`, `:110-132`; `authority/v4.rs:55-239` | **server duty in the client crate** (F4) |
| **Hostility from display text** | `authority.rs:442-447`, `authority/v4.rs:155-170` | **rule input derived from presentation** (F4) |
| **Campaign load, validation, page compilation, spec assembly, bounds, grants** | `mod.rs:907-1043`, `authority.rs:272-849` | **content compilation done by the client crate**; correct only because it is the single embedding, wrong as the one place it exists (F1, F2, F8) |
| Options list | `authority/v4.rs:251-316` | server read, but through a path remote clients lack (F6) |

No GDScript decides legality, damage, reach or turn order; the comments saying
so (`Adventure.gd:6-10`, `Pick.gd:4-8`) are borne out by the code I read. The
authority boundary is intact. The problem is not that the client mutates the
world; it is that the client crate *builds* the world and a second host builds
none.

## 4. Proposal: one game definition, built once (ADR-0039 A3)

### 4.1 Shape

A `GameDefinition` is an immutable, platform-neutral value, built once from
campaign files, holding everything a host needs that is *derived from content*:

1. the validated `LoadedCampaign`, plus an identity: campaign id, version, and a
   **content digest** of the files;
2. the compiled event-page `Interpreter` (`campaign_interpreter`, already
   written: `crates/crpg-script/src/campaign.rs:84-102`);
3. the encounter spec parts (today `SpecParts`, hoisted per ADR-0033:530);
4. area bounds per area and the nav bake (today `encounter_bounds`, `area_mesh`);
5. the sides, from the authored faction relations, not display text;
6. a **roster rule** that turns "these placements belong to this seat" into
   `ControlGrant`, `DisclosureGrants` and `FactGrants` (today the embedded
   `grants` and the dedicated JSON);
7. a `HostSettings` preset name (`single_player` or `multiplayer`) plus overrides;
8. the presentation tables (names, sides, abilities) as data a client can be
   sent.

Three operations, and no others:

- `from_files(files, engine) -> Result<GameDefinition, GameError>`: pure, no I/O;
- `start(&self, seed, encounter) -> Host`: a fresh host, with the encounter
  started, then `attach`;
- `attach(&self, &mut Host)`: bind pages, area bounds and nav, settings. This is
  the **rebind** that `Host::restore` needs after `load_host_file`
  (`tasks/T168.md:243-247`), so a restored host and a fresh host end up in the
  same state.

Embedded and dedicated both call `start` or `load` + `attach`, then put the
host under `HostLoop` with a `LocalHost` or `QuicHosting`. Players differ only by
roster and hosting. The AI driver (`ServerAiHook`, `AiPacer`, `ai_sides`) moves
beside it and is installed by *both* hostings (`LocalHost::set_ai`,
`QuicHosting::set_ai`), paced by the same rule.

### 4.2 Where it lives, under `tools/lint/deps.py` ALLOWED

The spine is `core <- data <- rules <- sim <- {net, ai, script} <- server`
(root `AGENTS.md`). The campaign walker is OS I/O, so it must sit above
`crpg-core`/`rules`/`sim`; `crpg-data` documents that it does none
(`docs/adr/0033-godot-bridge.md:73`).

**Option P1 (recommended): a `game` module in `crpg-server`.**
- New path edge `crpg-server -> crpg-data`. Legal: the `crpg-server` row is
  `(None, {"crpg-godot", "crpg-edit"})` (`tools/lint/deps.py:69`); `crpg-data`
  is below it, no cycle. It does reverse the T168 note "`crpg-server` keeps no
  `crpg-data` edge" (`tasks/T168.md:1042-1043`), so it needs the user's
  approval in the same way `server -> script` did on 2026-12-01.
- Campaign directory walker in `crpg-persist` (row allows core, data, sim,
  `deps.py:60`; it already owns filesystem I/O in `file.rs`), keeping
  `save.rs:26`'s "only filesystem I/O" statement true for `crpg-server`. `crpg-godot` and
  `crpg-cli` then call the same walker.
- `Host`, `GameDefinition`, the AI driver and the dedicated entry are one crate;
  the dedicated binary and `crpg-godot` both depend on it already.

**Option P2 (only if the T168 edge rule stands): a new crate `crpg-game`.**
It must sit *above* `crpg-server` (it builds `Host`s and the grant types live in
`crpg-server::host`), so it needs an ALLOWED row `(None, {"crpg-godot"})`, and
the dedicated binary must leave `crpg-server` for a new bin crate (a package
cannot depend on a crate that depends on it). More churn: `main.rs` (907 lines)
and the `CARGO_BIN_EXE_crpg-server` smoke tests move. Not recommended unless the
user wants the server crate campaign-free as a principle.

Neither option touches `crpg-core`, `crpg-rules` or `crpg-sim` behaviour;
the `HashMap`/float bans do not bite (the server and persist are not on the ban
lists, root `AGENTS.md`).

### 4.3 The parity test

Name: `game_parity` (integration test). Statement: for one campaign with pages
and one fixed command sequence, the embedded hosting and the dedicated
hosting end with the same `Host::authority_hash()` (`host.rs:1158`), the same
`quest_state`, and the same kept page runs.

Method:
1. Fixture: a campaign with a death page, a quest and two factions (start from
   the `combat_pages` fixture, `crates/crpg-godot/tests/fixtures/combat_pages`;
   copy it under the test crate, because `campaigns/fixtures/` is counted by a
   `crpg-data` test, `docs/architecture/crpg-godot.md:721-726`).
2. Build one `GameDefinition`. Build host E with `LocalHost` and host D with
   `QuicHosting` over loopback, each through `start`; **inject the same manual
   clock** into both runners (`runner::Clock`, `runner.rs:20`), because the
   wall clock makes real-time state load-dependent.
3. Seat one player each with the same roster; replay one scripted intent list
   (strike until the goblin dies, then a few ticks).
4. Assert equal `authority_hash`, equal quest state, equal page runs.
5. Controls that must fail: (a) skip `attach` on D after a save-and-restore; the
   quest must differ; (b) swap D's AI pacer; the hash must differ in real time;
   (c) a campaign with changed faction relations must produce different AI sides.

Where it can live: `crpg-server/tests/game_parity.rs` proves loop and
bootstrap sharing for both hostings in one crate. To prove the *Godot embedding*
(`BridgeCore`) takes the same path, add a `crpg-godot` test that opens
`BridgeCore::open_v4_*_with(manual clock)`, reads the host hash through the
runner (`runner.call`), and compares it with the value the server test
computes for the same fixture and seed. `crpg-testkit` cannot host that test:
its ALLOWED row excludes `crpg-godot` (`deps.py:68`). The dedicated side needs
`serve` lifted out of `main.rs` into the library with an injected clock and
listen address, so a test can run it in-process.

### 4.4 Task split (one crate each, in order)

| Task | Crate | What | Notes |
|---|---|---|---|
| B0 | `crpg-server` (tests) | The failing `game_parity` test, red today (dedicated cannot start from a campaign) | R0 asked for "a host-parity test that fails today"; write it first, `#[ignore]` with the task id until B3 |
| B1 | `crpg-persist` | One campaign-directory walker with the refusal set of `authority/tests.rs:389` | replaces two private copies; D2 decision on the persist edge |
| B2 | `crpg-sim` | Hoist `EncounterSpec` assembly (`SpecParts`) out of `crpg-cli` and `crpg-godot` | ADR-0033:530; no behaviour change, sim goldens must not move |
| B3 | `crpg-server` | `game` module: `GameDefinition::{from_files, start, attach}`, sides from faction relations, content digest in `SaveIdentity` | needs the `server -> data` edge approved |
| B4 | `crpg-server` | Move `ServerAiHook`, `AiPacer`, `ai_sides` in; install from both hostings | `tasks/BACKLOG.md:183` |
| B5 | `crpg-server` | Dedicated binary: `--campaign <dir>`, fresh start or load + `attach`, settings key, start line reports `pages=`; lift `serve` into the library | replaces hand-typed ids (F3); a campaign with pages and no `attach` must be a start failure |
| B6 | `crpg-godot` | Replace `open_prefix`, `SpecParts`, the walker and `NpcHook` with `GameDefinition`; select `single_player` preset; `Walk.gd` moves to the server-AI open | one Rust crate; the GDScript line rides along |
| B7 | `crpg-godot` | Add save and load through `crpg_server::save` plus `attach` | F10; after B3 |
| B8 | `crpg-cli` | `play` and `replay --campaign` use the persist walker and the hoisted spec; document `play` as a sim demo (or re-host it later) | F8, F9 |
| B9 | `crpg-net` (with an ADR) | The remote-client contract: options and presentation facts on the wire | F6, F7; belongs with R2 and the T140 family; do not hide it inside B3 |

Order: B0, B1, B2, then B3, B4, then B5, B6 in parallel, then B7, B8, B9.
B3 and B5 are the two that retire F1, F2 and F3.

## 5. Recommendations summary

| Rec | Severity of what it fixes | Action |
|---|---|---|
| R1.1 | critical (F1, F2) | Adopt A3: one `GameDefinition` with `start` and `attach`; both hosts call it |
| R1.2 | critical (F1) | Interim guard: the dedicated binary refuses to start when the campaign has pages and none were bound |
| R1.3 | high (F3, F4) | Derive grants and sides from the campaign and faction relations; delete hand-typed runtime ids; one AI driver in the server |
| R1.4 | high (F6, F7) | Decide the remote-client contract (options, presentation) as a protocol item; do not extend the in-process reads |
| R1.5 | high (F10) | Single-player save and load after B3 |
| R1.6 | medium (F5, F11) | Select the settings preset by host kind; take bounds from the campaign on both hosts |
| R1.7 | medium (F2) | Content digest in the save identity |
| R1.8 | medium to low (F8, F9) | One walker, one spec assembly; label `crpgc play` a sim demo |

## 6. What I did not check

- I ran no code, test or build; all behaviour claims are from reading source.
- The `.tscn` scenes, `apps/client/tests/*.gd`, and the GDScript `SceneSync.gd`
  and `Feedback.gd` beyond a search for rule-like words.
- Whether the minted `EntityId`s are identical across hosts for the same
  campaign (the parity test would show it; `HistoryWorld::start_encounter_in_mode`
  looked deterministic but I did not trace the allocator).
- `crpg-edit`, `crpg-testkit` replay (`crpgc replay`), `tools/`, and the CI
  workflows, apart from the `deps.py` table.
- The v2 (non-v4) embedded open in depth, and the QUIC handshake, resume and
  disclosure code in `quic.rs` (4,105 lines): I searched it for options reads
  and AI calls only.
- ADR-0039 (unmerged on `task/T170`; not in this tree), so A1 and A2 are not
  cross-read.
- Whether the demo campaigns under `campaigns/demo` contain pages or quests
  (the F1 impact on shipped content is by inference from the fixture, not
  from the demo files).
- Linux behaviour of any of these paths.

## Agent log
- 2026-12-06 (UTC) · claude-code (reviewer) + architecture review R1 · Compared the embedded, dedicated and `crpgc play` bootstraps against the single-server rule and recorded the gaps, the shared-bootstrap shape and its parity test with file-and-line evidence.
