# R4: are the trust boundaries bounded?

Pass R4 of the [architecture review programme](README.md). Checked against the
working tree of branch `mgr/session-126-batch` at `c7cf45d`. ADR-0039 is read
from `task/T170:docs/adr/0039-crpg-range-and-scope.md` and is cited by **row
ID** (A1.3, A3.3, X1 and so on), not by line, because a revision is in
progress. Paths are under `crates/` unless they start with `docs/` or
`apps/`. R1, R2, R3 and R5 are not repeated; they are cited as `R1 F<n>` and so
on where they cover a point. Nothing was built or run: every claim is from
reading the source and the tests, and each cites `file:line`.

Scope: content ingestion (`crpg-data` loaders and the two campaign walkers),
saves (`crpg-persist`, `crpg-server` save and checkpoint), network admission
and message handling (`crpg-net`, `crpg-net-quic`, `crpg-server`), script
limits (`crpg-script`), and path handling.

## Verdict

**Mostly yes for the network and the save envelope; no for content and for
scripts.** The two boundaries that came from the T018-T040 era are bounded
the same way and proven by hostile tests: frame lengths are checked before any
allocation, every wire collection has a constant cap, the envelope refuses a
decompression bomb at the declared length, and a checkpoint is parsed under a
byte cap with duplicate, unknown and missing keys refused. The boundaries that
the product is about to widen (campaign content from game creators, mods and
agents; page graphs; operation handlers; saves from other users) have the
weakest bounds: no authored document, file or file count has any byte cap;
the page interpreter's budgets count abstract units while its real cost is
quadratic in an uncapped graph; and a save is trusted for its rules and its
counts.

The best news is cost: the weak points are all in code that A3.3 (one
walker) and A1.3 (one place) will rewrite or add, so the caps are cheap to
put into those contracts now and expensive to retrofit later.

No finding is critical. One is high (F1), five are medium.

| # | Severity | Finding |
|---|---|---|
| F1 | high | No authored document, file or file count has a byte cap; both walkers `fs::read` whole files and `load_campaign` takes any `Vec<u8>` |
| F2 | medium | Page budgets count units, not cost: node and edge counts are uncapped, the page check and `edge_to` are linear scans, and every slice clones the whole `World` |
| F3 | medium | QUIC admission has one global 64-slot cap, no per-source cap and no address validation; one host can hold every slot |
| F4 | medium | A save is trusted for its rules (identity is id plus version text; the digest is unkeyed) and for its counts (no `MAX_COMBATANTS` on load) |
| F5 | medium | The dedicated server's only save is at quit; any panic or kill loses the session, and `host.rs` has 76 asserting sites in production code |
| F6 | medium | ADR-0039 A1.3, A1.7, X1 and X3 add handler execution on staged clones with no budget or test row |
| F7 | low | `SourcePath` admits Windows device names and trailing-dot segments, on the primary platform |
| F8 | low | Symlink and junction refusal is proven only through fakes on Windows; real-link tests are `cfg(unix)`, and the Godot walker has no real-filesystem test |
| F9 | low | `AssetRecord.hash` and `ResolvedPackage.checksum` bind caller-supplied digests that no code recomputes |
| F10 | low | The incarnation sidecar is truncated before it is rewritten; a crash leaves a file the next start refuses |

Count: 0 critical, 1 high, 5 medium, 4 low.

## 0. The boundaries, what bounds them, and what proves it

"Who authors" means who can put bytes at that boundary. "Test" names the test
that fails if the bound is removed, or says there is none.

| Boundary | Input | Who authors | Bounds that exist | Test |
|---|---|---|---|---|
| Authored JSON documents | UTF-8 JSON per document | game creator, mod, agent | Strict integer-only reader, duplicate keys refused, nesting by serde's 128 limit (`crpg-data/src/canonical.rs:69-75`); plan reader refuses nesting past 127 (`canonical.rs:199`); kernel counts, expression depth and dice are capped at read time (`crpg-data/src/combat.rs:31-52`, `crpg-rules/src/lib.rs:52-56`, `modifier.rs:360`); `ui` document caps (`ui.rs:32-36`) | `tests/json_reader.rs:148`, `kernel_surface_contract.rs:341-370`. **No byte or count cap anywhere: F1** |
| Campaign directory walk | a directory tree | whoever supplies the folder | root and ancestors may not be links, a classified document may not be a link, non-UTF-8 names refused, sorted walk (`crpg-godot/src/core/authority.rs:232-370`; CLI `crpg-cli/src/main.rs:1068-1301`) | fake-filesystem tests `crpg-godot/src/core/authority/tests.rs:389-446`; real links only `cfg(unix)` (F8) |
| Logical paths | `SourcePath` strings | document authors | no empty, `.` or `..` segment; ASCII alphanumerics and `._-` only (`crpg-data/src/types.rs:51-69`); ASCII-case collision refused (`loader.rs:93-100`); `family` and `area_file` classify by shape (`loader.rs:110-127`) | `tests/loader.rs`; nothing for Windows names (F7) |
| Action signatures and calls | `ActionCall` args, bundle bytes | game creator, extension author | bundle 32 MiB, 1024 signatures, 32 parameters, call 64 KiB, value depth 32, 4096 nodes, 4096-byte strings, iterative traversal (`action_signatures.rs:35-49`, `:463-534`) | `tests/action_signatures.rs:677-697`, `:1059`, `:1110-1132` |
| Event pages (script) | page graphs, quest rules | game creator, mod | 1024 dispatches, 100,000 units, 256 slices per advance, 32 effects per action, 32 proposals per binding (`interpreter.rs:29-33`, `:986-1009`, `:1056`; `pages.rs:28`; `bindings.rs:40`); unsupported nodes and triggers refused at start (`interpreter.rs:598-611`, `:578`) | `tests/interpreter.rs:683-717`, `:754`, `:1358-1376`. **Cost per unit is not bounded: F2** |
| Save file | `CRPGSAVE` envelope | the operator, or any user the file is passed to | 16 MiB payload cap checked before parse, version and flags and kind, lengths against flags, exact trailing bytes, BLAKE3 digest, window log 24, decompression stopped at the declared length, read capped at cap plus one (`crpg-persist/src/envelope.rs:160-280`, `file.rs:139-158`) | `crpg-persist/tests/rejections.rs:123`, `:232`, `:430`; `audit_gaps.rs:85-98`, `:193`. Digest is integrity, not authenticity (F4) |
| Host checkpoint | compact JSON inside the save | as above | pre-parse cap (`checkpoint.rs:181`), exact keys at every level (`:513-587`), capture list count and bytes bounded while decoding (`:626-651`), journal contiguity and totals (`:259-320`), `EpochReused` (`:212`), `World` coherence on load (`crpg-sim/src/world.rs:167-460`) | `crpg-server/tests/host_save.rs`; unit tests `checkpoint.rs:742-820`. Counts not re-bounded (F4) |
| Network frames (lane 0, 1, transfer, resume) | length-prefixed frames | any peer that completes TLS | length checked against a direction cap before allocation (`crpg-net-quic/src/handshake.rs:66-90`, `:158-194`); intent frame 4096, delta frame 65,536, collections 256, strings 256, bytes fields 4096, snapshot 1 MiB / 32 chunks (`crpg-net/src/protocol.rs:58-95`); moved points 64 (`protocol_v4.rs:41`, `codec_v4.rs:312`); intake 128 frames per connection per drain, 8 peers, 64 invitations (`crpg-server/src/quic.rs:62-65`, `host.rs:121`); per-peer token buckets (`protocol.rs:108-127`) | `crpg-net/tests/hostile_delta.rs`, `hostile_delta_ops.rs`, `hostile_session.rs`, `hostile_transfer.rs`, `malicious_client.rs`; `crpg-net-quic/tests/hostile_welcome.rs` |
| Snapshot reassembly (client side) | `BeginTransfer` from a server | a hostile server | `total_bytes`, `chunk_count`, segments checked before the one allocation (`reassembly.rs:60-69`, `protocol_transfer.rs:111-145`; v3 `transfer_v3.rs:94-124`, `reassembly_v3.rs:50-58`); staging and deadline limits tightening-only (`reassembly.rs:127-200`) | `crpg-net/tests/hostile_transfer.rs`, `v3_reassembly*.rs` |
| Admission | hello with credential | any host that reaches the UDP port | credential 16..128 bytes before compare, hello timeout 5 s, decision timeout 5 s, `ct_eq` over every invitation, 64 connections, limits tightening-only (`handshake.rs:296-315`, `crpg-net-quic/src/limits.rs:27-170`, `crpg-server/src/quic.rs:1674-1690`) | `crpg-net-quic/tests/quic.rs:353-547`, `:1664-1685`. Nothing per source (F3) |
| Dedicated server config | JSON config, invitations, AI file, key, certificate | the operator | `deny_unknown_fields`, `MAX_INVITATIONS`, area range check, credential 64 hex (`crpg-server/src/main.rs:143-195`, `:617-705`) | `crpg-server/tests/server_binary*.rs` |
| In-memory transport (single player) | frames from the Godot client | the local client | same frame codec and caps as QUIC; the client holds no `&Host` (R1) | `crpg-godot/src/core/tests.rs:811` |

Panics reachable from input: none was found in the decode paths read (every
decoder returns a typed error and the hostile suites above feed it garbage).
The production code of `host.rs` holds 76 `expect`, `unwrap`, `unreachable!`
and `panic!` sites (lines 1 to 7453), each with an invariant message. None
was shown reachable from a frame; F5 is about what a panic costs, not about a
proven one.

## F1 (high): no authored document, file or file count has a byte cap

**Evidence.**
- The loader takes bytes of any length: `load_campaign(files: &BTreeMap<SourcePath, Vec<u8>>, ..)`
  (`crpg-data/src/loader.rs:270-298`) calls `read_document` (`document.rs:594-598`),
  which parses the whole slice into a `serde_json::Value` (`canonical.rs:69-75`),
  migrates it in memory, then builds the typed document from the `Value`
  (`document.rs:580-584`). Peak memory is a multiple of the file size.
- Both walkers read every classified file whole: `crpg-godot/src/core/authority.rs:217-219`
  (`fs::read`), `crpg-cli/src/main.rs:1126-1128`, and the commit helper
  `crpg-cli/src/commit.rs:63-65`. Neither caps the byte length, the number of
  files, or the directory depth (`authority.rs:307-342`).
- Every other boundary has a cap: saves 16 MiB (`crpg-persist/src/envelope.rs:24-26`,
  `file.rs:148-158`), checkpoints 16 MiB (`checkpoint.rs:58`), action bundles
  32 MiB (`action_signatures.rs:43`), frames 4 KiB and 64 KiB (`protocol.rs:58-64`).
- No test uses an oversized document: a search of `crpg-data/tests`,
  `crpg-cli/tests` and `crpg-godot/src/core/tests.rs` for "huge", "too large",
  "oversize" and "max bytes" finds only the action-signature cases
  (`tests/action_signatures.rs:1059`).
- The embedded host runs this path in the player's own process
  (`crpg-godot/src/core/mod.rs:907-925`), and a failed allocation aborts the
  process; it is not caught by the bridge's `catch_unwind` (`mod.rs:465`).

**Who can author it.** A game creator, a downloaded mod or an agent. ADR-0039
GC1-GC4 and X1-X5 make all three first-class; ADR-0038 P3 ranks agents beside
them.

**Recommendation.** Put the caps in the **A3.3** contract (the one walker in
`crpg-persist`), because that walker is new code and both private walkers are
to be deleted: a per-file byte cap, a file-count cap and a directory-depth cap,
each refused with a typed error naming the path, and the cap applied to the
length that `read_capped` pattern already uses (`file.rs:148-158`) rather than
to metadata. Then a task in `crpg-data` for the same numbers inside
`load_campaign` (so that a caller other than the walker is bounded too), with
tests that fail without them: a file of cap plus one, a tree of cap plus one
files, and a 129-level directory chain. Also decide, in A3.1, the cap on the
total size of the document set the digest covers.

## F2 (medium): page budgets count units, not cost

**Evidence.**
- The budgets are abstract: one unit per node and per effect
  (`interpreter.rs:986-1009`, `:1064-1076`). They do not charge the work done
  per unit.
- Node and edge counts are uncapped. `check_page` finds duplicate ports with a
  linear `seen_ports.contains` per edge (`interpreter.rs:1233`) and resolves each
  edge's source node with a linear `node_by_id` (`:582-588`, called at `:1226`):
  quadratic in the page at start.
- At run time `Page::edge_to` scans every edge of the page on each dispatch
  (`interpreter.rs:268-273`), so one slice costs up to 1024 times the edge count,
  and an advance up to 256 slices (`:765-842`).
- Every slice clones the whole `World`: `world.clone()` at `:870`, `:928`,
  `:933`. The cost grows with the world, not with the budget.
- `matching` walks every page for every event (`:845-853`).
- The spec says a graph gets "a maximum node count" (`docs/CRPG_ENGINE_SPEC.md:630`).
  No constant for it exists in `crpg-script` or `crpg-data`.
- The boundary tests pin the unit limits (`tests/interpreter.rs:683-717`, `:754`)
  and the slice cap (`:1358-1376`); none builds a page larger than about a
  thousand nodes.

**Who can author it.** A game creator or mod; combined with F1, the size is
bounded by nothing.

**Recommendation.** A task in `crpg-script`: cap node and edge counts per page
in `Interpreter::new` (refuse with a new `ProblemCode`), index edges by
`(from, port)` so `edge_to` and the duplicate-port check are O(log n), and test
that a page one over the cap is refused at start and that a page at the cap
completes a full 1024-dispatch slice. Record the world-clone cost against
**A1.3 step 5** (F6) rather than fixing it here: the clone is how atomicity is
bought today.

## F3 (medium): QUIC admission has no per-source bound

**Evidence.**
- `admit` refuses only when the shared `live` count reaches `max_connections`
  (64), before any crypto (`crpg-net-quic/src/server.rs:1038-1060`). Every
  other connection is accepted with `incoming.accept()` (`:1182`); there is no
  per-remote-address count and no use of the incoming connection's retry or
  address-validation option.
- A connection holds its slot from `admit` until the TLS handshake, the hello
  (5 s, `limits.rs:31`) and the decision (5 s) finish or fail. The TLS phase
  itself has only the transport idle timeout (60 s, `limits.rs:27`,
  `tls.rs:72`).
- The limit's own tests refuse a connection at the cap
  (`tests/quic.rs:1664-1685`, `quic_gaps.rs:168-188`); none shows that one
  source cannot take every slot.
- The slots are the only pre-credential resource, so a host that opens 64
  half-open handshakes locks every invited player out for as long as it keeps
  doing so. Spoofed source addresses make it cheaper still, because no
  address was validated.

**Who can author it.** Any host that can reach the UDP port.

**Recommendation.** A task in `crpg-net-quic`: a per-remote-address cap on
pending connections (tightening-only, like the other limits in `limits.rs`),
address validation by retry before a slot is charged, and a test that opens
the per-source cap's worth of connections from one address and then connects
from a second address successfully.

## F4 (medium): a save is trusted for its rules and its counts

**Evidence.**
- The save identity is the campaign id and a version text, "trusted caller
  facts" (`crpg-server/src/save.rs:20`, `:89-94`, `:254-259`). The checkpoint
  carries the combat definition, abilities, damage and creature stats
  (`crpg-sim/src/world.rs:137-165`, `:287-460`), so a save from another user
  that claims the same id and version text replaces the rules the server runs.
- The envelope digest is BLAKE3 in derive-key mode with a public constant
  context (`envelope.rs:32`, `:229-235`): it detects damage, and anyone can
  recompute it. It is not authentication.
- Counts are bounded at create time and not at load time. Starting an
  encounter refuses more than `MAX_COMBATANTS` (1024,
  `crpg-sim/src/combat.rs:54`, `:1676`). `World::deserialize` has no count check
  (no `MAX_` constant appears in `world.rs` outside tags, `:271`, `:728`), and
  no test loads a world past it (`MAX_COMBATANTS` appears in tests only for
  entry: `crpg-sim/tests/entry_contract.rs:491-503`, `creature_entry.rs:294`).
  The 16 MiB payload is the only bound.
- The embedded host has no save or load path (R1 table row 13), so today the
  only reader is the dedicated server, with the operator's own file. The
  boundary becomes real when saves are shared or loaded from a menu.

**Who can author it.** Today the operator; once saves move between users,
any user.

**Recommendation.** ADR-0039 **A3.4** already adds the content digest to the
save identity (see also R1 F2); keep it and add one sentence that a save is
content, trusted only as far as its digest matches a definition the host has
validated. Then a task in `crpg-sim`: re-apply the create-time counts
(`MAX_COMBATANTS` and the other `MAX_` limits of `combat.rs`) in
`World::deserialize`, with a test that a world with 1025 combatants is refused
at load. A2.6 ("no silent scope") is the natural place to list which loader
checks each new store needs.

## F5 (medium): a panic or a kill loses the whole dedicated session

**Evidence.**
- The only call of `save_host_file` in production is the quit path
  (`crpg-server/src/main.rs:510-547`); a grep of `crpg-server/src` finds no
  periodic checkpoint. The loop-death exit saves nothing: "no save is
  attempted" (`main.rs:549-564`).
- The runner thread has no `catch_unwind`; a panic ends the process
  (`main.rs:521-526`, `:555-561`; `runner.rs:218-232`). The embedded bridge
  does catch (`crpg-godot/src/core/mod.rs:465-589`), the dedicated binary does
  not.
- The production half of `host.rs` has 76 asserting sites (lines 1 to 7453,
  for example `:1974-2054`, `:2649-2725`, `:3234-3487`, `:4317-4318`), each an
  invariant that holds unless some earlier check is wrong.
- No test kills a dedicated server mid-session and restores from disk.

**Who can author it.** Not an input: this is the blast radius of any defect
reachable from F1-F4 or from a future operation (A1.3).

**Recommendation.** A task in `crpg-server`: a periodic checkpoint at a
quiescent point, written with `save_host_file` (atomic), configurable in
the config file, and a test that a loop which panics after a checkpoint leaves a
file that `load_host_file` restores to the checkpointed tick. ADR-0039 **A2.5**
(the save gains a campaign section) should name the autosave as the writer of
that section, so the campaign scope is not saved only at quit.

## F6 (medium): ADR-0039 adds handler execution with no budget row

**Evidence (code today).**
- Handlers are plain `fn` pointers called inside the interpreter: effect and
  check handlers (`crpg-script/src/pages.rs:62-66`, called at
  `interpreter.rs:1015`, `:1041`) and binding handlers (`bindings.rs:40`,
  `:397-430`). The interpreter charges one unit for the call whatever the
  handler does; a handler that loops does not stop.
- No Lua exists yet (`crpg-script/Cargo.toml`, "no Lua"), so the sandbox
  numbers in spec §5.2 and ADR-0005 (instruction hook, 2 MiB memory limit,
  stripped base library) have no code and no test in this tree.

**Evidence (ADR rows).** A1.3 step 5 runs every operation's handler "on a
staged clone" for player intents, AI decisions, pages and X3 calls alike;
A1.7 and X1 add Lua handlers and "the D17 budgets"; X3 makes trusted Rust the
extension route. None of A1.3, A1.7, X1 or X3 has a proof row for a handler
budget, for the cost of the staged clone, or for what happens to a handler
that does not return. A1.4's declared-change check bounds what a handler may
write, not how long it runs.

**Who can author it.** X1 handlers: a game creator or mod. X3 handlers: a game
creator's own Rust, who is trusted but can still be wrong.

**Recommendation.** Add to A1.3 a proof row: "an operation handler that
exceeds its unit budget is refused with the step's code and the authority hash
is unchanged", and to X1 a row that T055's contract carries ADR-0005's escape
list (the ten attempts, the budget test, the memory test) as tests. For X3,
state in A1.2 that Rust handlers are trusted code and are not time-bounded,
so the registry's contract and the review checklist say so. One task, in
`crpg-sim` (where `Operation` lives, A1.1), for the budget counter.

## F7 (low): `SourcePath` admits Windows device names and trailing dots

**Evidence.** The path rule allows any segment of ASCII alphanumerics and
`._-` that is not empty, `.` or `..` (`crpg-data/src/types.rs:51-69`).
`creatures/nul.json`, `creatures/con.json`, `creatures/aux.json`,
`creatures/com1.json` and `areas/a./area.json` therefore parse. On Windows
(the primary platform, ADR-0012) the Win32 path rules treat the first four as
devices and treat `a.` and `a` as the same directory. The case-collision
check folds ASCII case only (`loader.rs:93-100`). No test or source line
mentions a reserved name (a search of `crates` finds none that is a path
rule). The consequence for `crpgc` commit and the walker was not run, so it
is not claimed; the missing rule is.

**Recommendation.** A task in `crpg-data`: refuse, in `SourcePath::from_str`,
a segment whose stem is a Windows device name (`CON PRN AUX NUL COM1-9 LPT1-9`,
any extension) and a segment ending in `.`, and fold trailing dots in the
collision key. Test each refusal and one accepted neighbour (`conx.json`). This
changes `crpg.*` path acceptance, so it is a re-baseline of any fixture that
uses such a name; list them in the task.

## F8 (low): link refusal is unproven on the primary platform

**Evidence.** The real-link black-box tests are all `#[cfg(unix)]`
(`crpg-cli/tests/validate.rs:559-562`, `fmt.rs:348`, `lock.rs:226`,
`migrate.rs:797`, `combat_replay.rs:1212`); the stated reason is that creating
a symlink on Windows needs privilege (`validate.rs:555-558`), so Windows is
covered by the injected-metadata seam instead. A directory junction needs no
privilege, and a junction is the link a Windows user is likely to have. The
seam tests feed `EntryKind::Symlink` directly
(`crpg-godot/src/core/authority/tests.rs:389-446`), so that Rust's
`FileType::is_symlink` reports a junction is never exercised. The Godot walker
has no real-filesystem test on either platform.

**Recommendation.** A test in `crpg-cli` (and one in `crpg-godot`), gated
`cfg(windows)` at compile time like the others, that creates a junction with
`cmd /c mklink /J` and asserts the same refusal as the `cfg(unix)` case.
Per-task rule: one crate each.

## F9 (low): lock digests bind values nobody recomputes

**Evidence.** `AssetRecord.hash` is "the library does not read the source
asset" (`crpg-data/src/package.rs:82-85`); `ResolvedPackage.checksum` is a
"supplied package content digest" (`:47-48`, `:60-63`). The loader checks the
lock's digest of the `assets.lock` document (`loader.rs:248-265`) and package
coverage (`:258`), never an asset or package file. `asset_digest` has no
production caller besides `assets_lock_digest` (`package.rs:248`; a search of
`crates` finds only `package.rs` and `tests/asset_digest.rs`). No client code loads `model` or `assets/` today
(`apps/client` and `crpg-godot` contain no asset load), so nothing is exposed
yet.

**Recommendation.** Before the first asset or package loader exists, ADR-0039
needs a row (the natural place is A3.1's content digest, with A3.3's walker)
saying who recomputes `asset_digest` and refuses a mismatch, that `assets/`
paths stay confined to the campaign root, and that a size cap applies to
assets as to documents (F1). A task in `crpg-persist` for the verify step,
with a test that a changed byte is refused.

## F10 (low): the incarnation sidecar is not written atomically

**Evidence.** `spend_incarnation` reads the sidecar, then `File::create`
(truncate) and `write_all` (`crpg-server/src/main.rs:579-605`). A crash or
power loss between the truncate and the write leaves an empty file, which the
next start refuses as "unreadable sidecar" (`:583-590`). Deleting it resets the
count to 1, which `load_checkpoint` then refuses as `EpochReused`
(`checkpoint.rs:212-214`); the operator must hand-edit the number. The save
itself is atomic (`crpg-persist/src/file.rs:93-137`); the sidecar is not.
`read_json` also reads operator files with no cap (`main.rs:608-611`); that is
operator-trusted and noted only.

**Recommendation.** A task in `crpg-server`: write the sidecar with the same
temp-file, sync and rename sequence (`crpg_persist::save_file` or a small
copy of it), and a test with a failing step that leaves the previous value
intact.

## What is proven and should not be disturbed

- The `crpg-persist` envelope and file store: cap-before-parse, bomb stop,
  first-failure order, atomic rename. Tests are thorough
  (`tests/rejections.rs`, `audit_gaps.rs`, `file_store.rs`).
- The checkpoint loader's streaming bounds and the capture-journal
  validation.
- The wire layer: caps before allocation, exact lengths, typed errors, and the
  hostile suites.
- The kernel's read-time limits in `crpg-data` and `crpg-rules`.
- The authority rule on the in-memory transport: frames, not a `&Host`
  (R1; `crpg-godot/src/core/tests.rs:811`).

## Not checked

- No build, test run or fuzz. Every bound is read from the source; none was
  exercised, and behaviour claims about Windows (F7, F8) are unverified.
- Quinn's handling of an incoming connection before `accept` (retry, address
  validation) was not read; F3 states only that this crate uses none.
- Log volume under a hostile peer: every rejected frame writes a line to
  standard error and to the unbounded log file (`main.rs:786-790`, rejection
  text `quic.rs:385-408`, numeric only). Whether a rate-limited peer is
  disconnected before the log grows was not traced.
- `crpg-nav` bake and path queries from authored geometry, `crpg-ai` budgets,
  `crpg-edit` pointer edits and the planned `crpgc apply` (the commit helper
  `crpg-cli/src/commit.rs` has no caller in a command yet), `crpgc replay`
  inputs, and the testkit's file readers.
- The full serde-derived `Deserialize` surface of `crpg-sim` types that
  `World::deserialize` reaches (creature, combat definition, movers) was read
  only up to the checks cited; a missing bound inside them is not ruled out.
- Memory growth from world-owned continuations: `spawn_continuation` has no
  cap (`crpg-sim/src/world.rs:1323-1327`), but the per-advance slice cap
  (`interpreter.rs:765-842`) bounds the rate, and no unbounded path was shown.
- Cryptography (TLS pin verification, the resume proof derivation,
  `ct_eq`), clock and timer behaviour, and Linux-only paths.
- The embedded client's GDScript side and the Godot importers. No code loads
  content assets yet (F9), so that boundary does not exist to review.
- ADR-0039 rows outside A1-A3, X1-X5 and GD8; the revision in progress may
  move any row cited here.

## Agent log

- 2026-12-06 (UTC) · claude-code/sonnet-5.5 (reviewer) + architecture review R4 · Mapped each trust boundary to its bounds and tests, and found the content, page, admission and save boundaries weaker than the network and envelope layers, so the caps can go into the A3.3 and A1.3 contracts before that code is written.
