# Contract review: ADR-0039 section A (foundations first)

Draft: `docs/adr/0039-crpg-range-and-scope.md` on `task/T170` at `1cded0f`
(slot-4, 1,367 lines; cited here as `ADR:<line>`). Evidence: README "User
decisions", R0, R1, R2, R3 in this folder; code read on
`mgr/session-126-batch` at `d19d1a0` (the ADR cites `b2c1e44`; every citation I
spot-checked still matches). Nothing was built or run; every claim is from
reading source and `rg`. Scope: section A (A0-A3), the new Context
subsection, F0a-F0o, AT1-AT17, and what else is needed for consistency.

## Verdict

**Fix.** The structure is right and I agree with the three big calls (one
operation path, a `Campaign` object above the area worlds, a bootstrap crate
below the server). The citations, the `ActionSignatureStore` and
`ActionBindings` reuse, the dependency direction of `crpg-game`, the
absence-compatibility argument for a campaign with no campaign state, and the
"combat first, behaviour-preserving" rule are sound. But:

- the quest move out of `World` (A2.5, F0c) is described as one sim-crate
  change and it breaks four other crates and two families of existing tests,
  with no row that repairs them;
- the seat plan that A3.1/A3.5 depend on has no data source;
- a page that calls an operation (A1.7) is specified so that it breaks the
  standing page-atomicity rule;
- the approvals are incomplete: `crpg-persist -> crpg-data` is a new
  manifest edge and contradicts that crate's first invariant, and the
  determinism lint cannot be extended by "adding to two lists";
- none of R3's findings (written after the draft) is absorbed, and the nine
  range-table rows R3 shows to be wrong are unchanged;
- A1.10's closing claim ("a new mechanic is never a new tag or version") is
  false for replicated state, and its presentation tables have no disclosure
  rule;
- six A items have no test that would fail without them.

None of these needs a new decision from the user except F-04 (persist edge,
H-dep) and F-02 (a data field for seats, a small crpg-data contract). The rest
are ADR text and row edits.

Severity key: high = a contract written from this text would be wrong or
unbuildable, or an approval is mis-scoped; medium = a gap a reviewer would
bounce; low = wording, consistency.

## Findings

### High

**F-01 (high) Quest move is not a one-crate change: A2.5 and F0c (ADR:590-593,
1135).**
A2.5 moves quest progress out of `World.quests` into the `Campaign`; F0c is
`crpg-sim` only and lists no repair of the readers. Readers that stop
compiling or stop meaning the same thing:
- `crpg-script/src/pages.rs:185` (`context.world().quest_state`),
  `interpreter.rs:1143` and `:1171` (`staged.quest_state`,
  `staged.set_quest_state`): the page slice stages a clone of the area
  `World` (`docs/architecture/crpg-script.md:121`, "Page atomicity"). With
  quests in the `Campaign`, the slice must stage campaign state too. No row
  owns this: F0i is `PageEffect::Operation` only and depends on F0b, not F0c.
- `crpg-server/src/host.rs:1192-1193` (`Host::quest_state`) and the page pass
  (`host/pages.rs`), `HistoryWorld::run_script` (`history.rs:748-790`) and
  `script_only_change` (`world.rs:1452-1481`): all area-scoped.
- `crpg-godot` tests `core/tests/pages.rs:194-197,257` and
  `authority/v4/tests/pages.rs:33`.
- Existing sim tests that pin the `World` JSON key set including `quests`:
  `crpg-sim/tests/continuation.rs:123,132` (and `continuation_contract.rs`).
  Rewriting them is a legitimate consequence, but the ADR must say so, or the
  worker will read it as "weaken an existing test".

Also "the goldens of runs that set quest progress move once" is probably an
empty set: I found no stored golden or fixture containing `"quests"`
(`grep` over `campaigns/`, `crates/*/tests`; the host-pages tests compare
hashes live). What actually moves is the `World` shape and several public
API names. The ADR should say "the contract lists every golden and every
shape pin that moves, and that list may be short", not promise a golden move.

Fix: split F0c. F0c-1 (`crpg-sim`): add `Campaign` holding the areas and the
campaign state, quests still readable from `World` (no move), scope
exhaustiveness tests (AT11). F0c-2: the quest move, as a named row that
lists, in dependency order, `crpg-sim` (remove `World.quests`, legacy `quests`
key read-only in `WorldRepr`, relocated on read), `crpg-script` (interpreter
and `PageContext` read and stage campaign state), `crpg-server` (host reads,
F0f), `crpg-godot` tests, and the shape pins in `continuation*.rs`. State
that each crate's change must land with the same merge as the sim change, or
that F0c-1 keeps a deprecated forwarding accessor until the last reader moves.
Add `F0c-2` to the "Depends on" of F0i and F0f.

**F-02 (high) The seat plan has no data source (A3.1, A3.5; ADR:628-629,
695-699).**
A3.1 puts "player slots and their seat plan: which authored placements each
slot controls, keyed by authored ids" in the definition, and A3.5 derives
control, disclosure and fact grants from it. `crpg-data` has no player-slot
or party concept (`grep -i "player\|slot\|party\|controlled"
crates/crpg-data/src/document.rs`: only dialogue `PlayerChoice`). Today the
embedded host derives grants from whatever the encounter binds
(`crpg-godot/src/core/authority.rs:647-675`, `first_encounter` at `:693`),
and the dedicated host from hand-typed runtime ids. No F0 row touches
`crpg-data`. As written F0j cannot compile a seat plan and AT16 cannot pass.
Fix: decide the source in the ADR. Either (a) an additive field in
`crpg-data` (for example `Campaign.entry` gains a `party` list of placement
ids, or a `controlled` flag on a placement) with its own F0 row (`crpg-data`,
before F0j; additive at the current schema tag per D32c), or (b) a stated
derivation rule with a test (for example "all placements whose creature
faction is the campaign's player faction"). Say how it relates to A2.1's
campaign-scope roster and GD4 (two sources of "who is in the party" must have
one precedence rule). Add a test: two seat plans from one campaign give two
different grant sets, and no host reads a runtime `EntityId` file.

**F-03 (high) R3's three high findings are not absorbed (A3.1, A3.4, A3.8).**
R3 finds, and the ADR omits entirely:
- R3 F1/O1: placement overrides (`/stats/<k>`, `/faction`, `/inventory`,
  `/model`) are validated by the editor and schema and never applied; the sim
  reads `placement.id`, `.prefab`, `.transform.position` only. A3.1 hoists
  encounter-spec assembly into `crpg-game` and is exactly where overrides get
  applied or refused. Fix: A3.1 gains "spec assembly applies placement
  overrides, or `compile` refuses an override it cannot apply, with a
  positioned error". Test: a placed creature with a `/stats/health` override
  fights with the override.
- R3 F2/O2: `Campaign.entry` (world, area, spawn) is never read; the host
  opens "the first encounter" (`crpg-godot/src/core/mod.rs:941-943`). A3.4's
  `start` says "the chosen start encounter or area" and never names `entry`.
  Fix: `start` reads `Campaign.entry`; rows 10.1, 15.2 and A.9 note it; test:
  two campaigns differing only in `entry` start in different areas.
- R3 F3/F4/O3: `crpgc validate` accepts what host start refuses (9 of 11
  triggers, 5 of 8 node kinds, unknown action ids, a death page with no
  subject). A3.8 fixes this inside `compile`, and says the editor shows the
  diagnostics "through `crpgc`" because `crpg-edit` cannot link `crpg-game`.
  R3's cheaper form, which also gives the editor's forms their list (ADR-0038
  E1, X5), is to declare the executable set in `crpg-data` next to
  `page_actions` (`ir.rs:279`) and pin it against the interpreter in a
  `crpg-script` test. Fix: A3.8 adopts that (the set in `crpg-data`; `compile`
  and `crpgc validate` both read it; the pin test), or says why not.
  Also: the `crpgc` command is `validate` (`crpg-cli/src/main.rs:265`); there
  is no `crpgc check` (R3 Conventions). A2.2, A3.8, AT12 and F0n all say
  `crpgc check`. Name the command or state that F0n adds it.

**F-04 (high) The persist walker adds an unapproved edge and breaks that
crate's invariant (A3.3, F0k; ADR:671-676, 1143, 1059-1067).**
A3.3 says `crpg-persist`'s "row allows core, data and sim". True of the
`ALLOWED` row (`tools/lint/deps.py:57`), but the manifest has none of those
edges: `crates/crpg-persist/Cargo.toml` depends on `blake3` and `zstd` only,
and `crates/crpg-persist/AGENTS.md` invariant 1 reads "Payload-neutral ... the
crate has no workspace path dependency", with "adding a public item ... needs
a new approved contract". A walker that returns `crpg_data::SourcePath` keys
(today `collect_campaign` returns `BTreeMap<SourcePath, Vec<u8>>`,
`authority.rs:272`) needs `crpg-persist -> crpg-data`. The ADR's dependency
section names only `crpg-game`'s edges and `blake3` as needing H-dep. Also new
and unmentioned: `crpg-godot -> crpg-persist`, `crpg-cli -> crpg-persist`
(neither has it today; `crpg-cli` has no `crpg-script` either), and the
game edges from `crpg-server`, `crpg-cli`, `crpg-godot`. AGENTS.md: "Do not
add dependencies without being asked."
Fix: list every new manifest edge in the Compatibility section (persist ->
data, godot -> persist, cli -> persist, server/cli/godot -> game) as one
H-dep ask; amend `crpg-persist/AGENTS.md` invariant 1 and
`docs/architecture/crpg-persist.md` in F0k, or return `(String, Vec<u8>)`
pairs and let `crpg-data` classify (no new edge; walker stays payload-neutral,
the refusal set is then split between the walker's fs refusals and data's
classifier refusals; say which carries `authority/tests.rs:389`). The
classifier faults today are `BridgeCode`s (godot-specific); the walker needs
its own error type.

**F-05 (high) A1.7 breaks page atomicity (ADR:488-494).**
A1.7: a page action may invoke an operation, which "enters A1.3". A1.3's step
7 is commit. A page slice today is atomic on a staged clone: a completion
publishes the whole staged world, a fault drops it (`crpg-script.md:121`). If
each `PageEffect::Operation` commits at A1.3 step 7, a page whose third action
faults leaves the first two committed. Separately "the page guard stays as it
is" (A1.4) means `script_only_change` keeps refusing any staged change outside
script state, so a page-called `rest.take` (which refills pools in
`creatures`) is `NotScriptChange` (R2 §2.1 Script row noted this). AT5 (page
and player give one hash) cannot catch either.
Fix: A1.7 states that a page's operations run A1.3 steps 1-6 against the
page's staged state and the page commits once (steps 7-8) at slice end; the
page's commit guard is the union of script state and the declared-change sets
of the operations the page called (the guard is extended, not "as it is").
Add test AT5b: a page whose second operation is refused applies neither; and a
page-called operation outside its declared set is `NotAllowedChange`.

### Medium

**F-06 (medium) Determinism lint: "two lists" is not enough (A3.2; ADR:648-653).**
`tools/lint/determinism.py:67-69` has `CRATES` and `NO_FLOAT_CRATES`, and the
f64-only branch is hard-coded: `elif crate_name == "crpg-sim"`
(`:275-276`). Adding `crpg-game` to `CRATES` alone gives it the `both` rules
(no HashMap, wall clock, thread, rand) and silently no `no-f64`, which is the
defang AGENTS.md warns about. Fix: A3.2 and F0j say the lint code changes
(`crate_name in ("crpg-sim", "crpg-game")`, or a named tuple), that
`test_determinism.py` gains a case proving a `f64` in `crpg-game` fails, and
add that to AT17. Also name the root `AGENTS.md` lines to edit (the
`HashMap` ban line and the `f32`/`f64` line list crates by name).

**F-07 (medium) A1.10 overclaims, and has no disclosure rule (ADR:513-530).**
(a) "After v5, a new mechanic is a new operation id and signature, never a new
tag or version" is true of intents only. Replicated state of a new mechanic
(R2 S6's "sixth entity family `equipment`") needs a fact or delta shape, and
A1.10 makes the campaign facts "a typed, bounded struct, not a map". v5 is
added once, before any T171 family exists (F0g precedes F2/F3), so the first
mechanic with its own replicated state forces v6. Fix: v5 carries a generic
declared-fact family (campaign and area variables flagged for replication
behind a grant, per A2.7; entity state rides stats, tags and item-instance
stats), and the ADR says plainly which state needs a new version. Test: a
test-registered operation and a test-declared replicated variable reach a seat
over v5 with no change in `crpg-net`.
(b) The presentation tables (names, sides, abilities) and the offered
operations (ids and targets) are sent per seat. R1 F7 asks for a *disclosed*
presentation field. As written a table for the whole campaign leaks the names
and sides of creatures a seat cannot see (T027b hidden invariance), and an
offered target list names them. Fix: tables and offered targets are limited to
entities in the seat's disclosure set; F0g/F0h are H-filter, not only S-set
(F5 already says H-filter for facts); test: a hidden creature's name, side and
target offer do not appear in the seat's bytes.
(c) Offered operations are advisory: A1.3 is the only gate. Say so, and test
that an op offered a tick ago and now illegal is refused, not applied.
(d) R3 F12/O5: odds preview (ADR-0029 U9, T143) has a sim function and no
host, wire or HUD. v5 freezes the wire; decide now whether preview rides the
operation result or needs its own message, or v5 will need an amendment.

**F-08 (medium) Campaign changes "journaled in the same commit" is undefined
(A2.3; ADR:566-568).**
Today quest sets commit zero events (`history.rs:722-740`), the journal is per
`HistoryWorld`, and `transfer_history_entity` documents "no global cross-area
sequence" (`area.rs:~229`). Capture records carry `history_start/history_end`
(`capture.rs:146-150`), single-journal sequence numbers. The ADR does not say
what a campaign-scope change journals, in which journal, what the capture
range means once a host holds several areas, or whether `Campaign` wraps
`HistoryWorld`s (with journals) or bare `World`s. Fix: A2.3 states (i) the
`Campaign` holds `HistoryWorld`s, (ii) a campaign-scope change journals one
`HistoryEvent::Operation` (or a named campaign event) in the journal of the
area that was loaded when it happened, or in a campaign journal, (iii)
capture ranges are per loaded area and the host names how a travel changes
the capture stream. Add a test for the atomicity sentence: an operation that
changes area and campaign state and then fails to commit leaves both
unchanged. No AT row tests this today.
Also name `HistoryEvent::Operation`'s payload bound against ADR-0017 ("core-
closed vocabulary", bounded retained storage, hand-written visitors): the
event carries the id, actor, target and a bounded canonical argument form,
not an open `DataValue` tree.

**F-09 (medium) `area.travel` mints a new `EntityId` (A2.4; ADR:572-581).**
`transfer_entity` allocates a new destination identity (`area.rs:196-205`,
`moved`; ADR-0020 "allocating a new destination identity"). Everything keyed
by the old id breaks on travel: the campaign roster (A2.1 puts it in
campaign scope), session control grants, offered operations, fact grants.
AT9 does not move a roster member or a controlled entity, so it would pass
with the defect. Fix: A2.4 states that `area.travel` returns the new id and
the roster is keyed by a stable record identity (the creature record's
authored id), and that the host re-keys controls and grants atomically with
the transfer. Test (host half, F11): a controlled entity travels and the same
seat still controls it.

**F-10 (medium) AT9 cannot be passed by its owner rows (ADR:1331; F0f, F11).**
AT9 is owned by F0c and F0f, but "travel on the host" is F11 (`ADR:1158`),
which depends on F4, T068 and F0l. F0f holds one loaded area. Split: AT9a
(F0c, sim: travel, unload, checkpoint, load of a `Campaign`), AT9b (F0f, host
save and load with the campaign section, one loaded area), AT9c (F11, host
travel). Same ownership problem for AT2 (needs a v5 session, F0h; F0b owns
only the sim half), AT5 (needs a host; F0i is `crpg-script`; add F0e) and AT12
(host-start half is F0l, not F0n).

**F-11 (medium) A2.2 refuses shapes that are valid today (ADR:548-556).**
`VariableScope::{World, Graph}` are accepted by `crpg_data::validate`
(`validation.rs:2224` walks `locals` without looking at scope), used as valid
in `crpg-data/tests/validation.rs:680`, `introspection.rs:508,525` and
`round_trip.rs:87-89`, and `EventGraph.locals` is a `Vec<VarDecl>`
(`ir.rs:36`) that a campaign may already carry. Making them an error is a
validation tightening that can invalidate released content (spec risk 13:
"campaigns authored in any released version load in all later versions";
D32c). Also the ADR reinterprets `World` as "state that outlives one
campaign"; the declaration's own doc says "World state" and `World.variables`
is the world document's list. Fix: refuse at *use* (a `var.set` or page
reference to a variable with scope `World` or `Graph`), or make it a
`crpgc validate` warning until the next campaign schema tag; if an error, list
the existing tests that change and say that changing the scope in them is not
weakening. Do not give `World` a meaning here that no document or spec states.

**F-12 (medium) A3.6 does not define hostility (ADR:701-706).**
`Faction.relations` is `Vec<{faction, disposition: i32}>`, "rules-interpreted"
(`document.rs:392-395`); `crpg-ai`'s `Sides` is a partition from entity to
`SideId` (`authority/v4.rs:155`). The ADR does not say (i) what disposition
counts as hostile, (ii) how an asymmetric or non-transitive relation becomes a
partition, (iii) what an absent relation means. Today every faction opposes
every other (R3 row 9), so (iii) decides whether existing fights change.
AT14 cannot be written without these. Fix: state that an absent relation is
hostile (keeps today's behaviour and every golden), name the threshold and
who owns it (engine constant or a ruleset field), and give the AI a pairwise
hostility predicate rather than a partition, or define the partition rule.
Test: a campaign with no relations behaves byte-identically to today.

**F-13 (medium) "The definition lends its interpreter to every host" (A3.4;
ADR:690-691).**
`crpg_script::Interpreter` has no `Clone` (`interpreter.rs:285`, no derive)
and `Host::bind_event_pages(interpreter: Interpreter, ..)` takes it by value
(`host.rs:1169-1176`). `PageVocabulary` extras are trusted handlers and may
not be `Clone` either. Either the definition builds one interpreter per host
(then "no host compiles pages" is false and parity needs the compile to be
deterministic and cheap), or `bind_event_pages` takes `Arc<Interpreter>`
(a `crpg-server` signature change that `crpg-godot` tests call). Fix: pick one
in A3.4 and name it in F0l.

**F-14 (medium) The content digest (A3.1, A3.4; ADR:621, 687-689).**
(a) A digest over "the document set" includes locale and asset-lock files, so
fixing a typo in a dialogue string refuses every existing save. (b) The save
identity header is a fixed binary layout (`save.rs:50-60`,
`HOST_SAVE_FIXED_BYTES = 22`), so adding a digest is a header change, and old
saves have none; the ADR does not say what `attach` does with a save that has
no digest. (c) `crpg-data` already computes blake3 digests (`asset_digest`,
`package.rs:242`), so `crpg-game` may not need its own `blake3` edge at all;
the ADR makes `blake3` an H-dep item (ADR:653-654, 1064-1065).
Fix: split the digest into an authoritative-content digest (rules, creatures,
placements, encounters, quests, triggers, ruleset) that gates `attach`, and
leave presentation documents out, or say the strict form is intended and why;
state the missing-digest rule (accept and stamp, or refuse); reuse
`crpg_data::Digest`; drop the `blake3` edge from the approval if reuse works.
Test (add to AT15): `attach` with an edited authoritative document is
refused.

**F-15 (medium) Several A items have no test that fails without them
(Acceptance table; ADR:1321-1339).**
Checked item by item. Covered with a test that would fail without the item:
A1.3 (AT3, single faults only), A1.4 (AT4), A1.5 (AT1), A1.6 (AT2), A1.8
(AT6), A1.10 (AT2 and AT8, partly), A2.4 (AT9), A2.5 (AT10), A2.6 (AT11), A3.1
(AT13), A3.2 (AT17), A3.4 (AT15, without the digest), A3.6 (AT14 once F-12 is
fixed), A3.8 (AT12), A3.9 (AT16). No test:
- A1.1: id grammar, length bound, header entity ids (an id with a space or 300
  bytes is refused).
- A1.2: the four construction faults ("each fault refuses construction with its
  own typed error" is in the text, not in AT1-AT17).
- A1.9: that pause, unpause, mode and move stay outside the operation path
  (a compile-time list or an inventory test).
- A2.2: the declared-type check on a write (writing an `Int` to a `Bool`
  variable is refused).
- A3.3: the walker's refusal set (the existing `authority/tests.rs:389` moves;
  say so, and that it passes for the single walker over both embeddings).
- A3.5: grants derive from content (two seat plans, two grant sets; no runtime
  id file).
- A3.7: the AI driver and preset: preset survives a restore (R1 F5), one
  pacing rule on both hostings (AT16's control (b) covers pacing only).
- X3 end to end: a game-registered operation runs over v5 with no engine edit
  (R2 S5's proving test; F13 has no AT).
Two-fault precedence is also missing from AT3 (an unknown id with an
uncontrolled actor must report step 1; wrong argument category with an
uncontrolled actor, step 2; an uncontrolled actor in an encounter-rest, step
3). Single-fault tests pass with the steps in any order.
Fix: add AT18-AT25 for these, each with an owner row.

**F-16 (medium) F0 dependency edges are missing or wrong (ADR:1133-1147).**
- F0j (`crpg-game`, depends on Acceptance only) compiles the operation
  signature table and refuses unknown operation ids (A3.1, A3.8), which needs
  the built-in ids and signatures from F0b, and "executors" from F0i. Add F0b
  and F0i (or split A3.8's compile into F0n's dependencies).
- F0n depends on F0j and F0k only; the refusal of unsupported triggers, nodes
  and operation ids needs F0b and F0i, and the seat/entry fields of F-02.
- F0g (net, v5 "added once") should depend on F0j's table field list and F-07
  (a); the v5 contents must be settled before F0g starts.
- F0i depends on F0b only; it needs F0c-2 (F-01).
- F0l and F0e are both `crpg-server` and the rule "rows on the same crate run
  in the order listed" (ADR:1129) already orders F0d, F0e, F0f, F0h, F0l, so
  "whichever of F0e and F0l lands second" (ADR:1144) contradicts it. Pick one.
- F0m is seven changes (walker, `SpecParts`, `NpcHook`, option reads, preset,
  `Walk.gd`, save and load). Split save and load (R1 F10, "thin once A3
  exists") and the v5-options half (needs F0h) into their own rows.
- F0n: A3.1 says the CLI's `CombatAdapter` spec copy and walker go; F0n does
  not say it deletes them (A3.3 says "both private walkers are deleted").
No cycle exists: I walked all edges (F0a -> F0b -> F0c; F0d -> F0e -> F0f ->
F0h; F0g from F0b/F0c; F0j, F0k -> F0l, F0n; F0h, F0m -> F0o) and found none.

**F-17 (medium) The nine RT rows R3 shows wrong, and the Context list, are
unchanged.**
See "R3 findings the ADR should absorb" below. Rows A.4 (D), A.8 (Ed), 5.5,
10.4 and 10.7 (Sim), 4.5/4.1/6.3 (Cli) are still as filed, X3 still says
extras "exist today" (ADR:212-218) although `PageEffect` has one variant,
and the "Closed since ADR-0029" list (ADR:49-58) still includes "sides from
factions" and "event pages ... running on the host" as closed (true for the
embedded host only; R1 F1). RT5's counts (ADR:1011-1019) must be recomputed
after the row edits; R3 did not recompute them.

**F-18 (medium) Sequencing of the dedicated-server guard (R1.2).**
R1 recommended an interim guard: the dedicated binary refuses to start when
the campaign has pages and none are bound, because it silently drops them
today. The ADR defers everything to F0l, which is last in a serial
`crpg-server` chain (F0d, F0e, F0f, F0h, F0l). Either add one small row
(`crpg-server`, early) or record that the silent drop stays until F0l and
that the manager accepts it.

### Low

**F-19 (low) R0 finding 3.2 was left out; it belongs in GD (ADR:283-335).**
R0 3.2 (evaluation row 3.2, "Partly") asked for no re-architecture and one
guard: a contract that adds a cost or timing rule names whether it changes the
clock, the scheduler or the action economy, so an action-point or
simultaneous-turn game is not blocked later. None of GD1-GD11 says it, and
the Supersession text (ADR:1352-1353) says "R0's other remedies are adopted",
which is not true of 3.2, 2.3 (custom document kind) or 2.1's remainder.
It belongs in GD because it is a tier-2 guard carried by the contract that
owns the seam, proven by T172 review, exactly what GD1-GD11 are. A2 makes it
more relevant: it creates a campaign clock (A2.1, GD10) beside the area tick
and the encounter timeline, so "which of the three" is now a real question.
Fix, text: "GD12. **Clock, scheduler and action economy stay separate**
(T171, every contract that adds a cost or a timing rule). The contract names
which of three it changes: the campaign clock (A2.1, GD10), the encounter
timeline and its advance policy (ADR-0029), or the action economy (pools and
costs). A rule that reads two of them says so. Unblocks FP 4 action-point and
simultaneous-turn games. Proof: review (T172 and each contract review)." Also
correct the Supersession line to list 3.2 and 2.3 as adopted-as-GD12 and
deferred respectively.

**F-20 (low) A1.3 step 8 and "a failure at any step" (ADR:444-449).** A
failure at publication (step 8) happens after commit, so "the authority hash
is then unchanged" is false for it. Say steps 1-7, and that publication
faults are host faults under the existing policy.

**F-21 (low) v1-v4 refusal precedence (A1.5; ADR:467-468).** A1.3's order (id,
args, authority, precondition) may differ from the order today's v1-v4 paths
use for combat intents, which changes which rejection code a doubly-bad intent
gets. AT1 covers goldens, not refusal codes. Add: A1.3's order applies to v5
operations; v1-v4 keep their current codes and precedence; test: the existing
host and QUIC refusal suites pass unchanged.

**F-22 (low) Wording that contradicts A2 (ADR:328-331, 539, 806-807, 1006-1007,
852, 826).** GD10 says "a World counter" and the Supersession reads it as the
campaign clock; say "a campaign-scope counter". A2.1's table adds "calendar"
(GD10 has none). Rows 3.3 ("roster in the World"), 3.9 ("world state") and
A.7 ("Party roster as world state") predate A2.

**F-23 (low) AT7 may already pass (A1.1; ADR:1329).** `crpg-sim/src/combat.rs`
has no `transform` reference, so an encounter without transforms very likely
resolves actions today; AT7 then proves nothing about A1.1. Keep it as a
regression guard, and say "proves R0 3.3" not "proves A1.1".

**F-24 (low) AT16's last bullet is a stored value (A3.9; ADR:740-741).**
"Compares its hash with the server test's value" is a per-target golden
(ADR-0012: each target generates its own, never compared across targets), with
H-golden review. Say so, and that the `crpg-godot` half runs on the targets
where that crate builds its tests.

**F-25 (low) Missing spec and open-question hooks.**
(a) Spec §2.4 says the `Campaign` object carries a message queue for
cross-area effects and "one `World` per loaded area". A2.3 makes `Campaign`
the owner of area worlds and of campaign state and defers the queue. That is
a spec change; add it to SP (an SP10) or to the Supersession list, not only
"realised by A2.3". (b) The README decision says the user confirms the
`crpg-game` placement at ADR acceptance; the ADR has no place for it. Add open
question 11 ("`crpg-game` below the server, or R1's P1 module in
`crpg-server`"; effect of each, including that P1 reverses T168's "no
`crpg-data` edge in the server" and P2 moves the dedicated binary).

**F-26 (low) F0d is the only F0 row with no goal-need.** R0 3.7 and token cost
justify it, and it is behaviour-preserving, but it sits on the critical path of
F0e, F0f, F0h and F0l (all `crpg-server`). Say that it may run in parallel
with F0a-F0c and that nothing but file conflicts waits on it, or drop the
dependency edges for rows that do not need the split.

**F-27 (low) A3.2 leaves the `ALLOWED` row open.** "On `crpg-nav` only if its
contract puts the nav bake in the definition" (ADR:639-641): decide the row now
(`{core, data, rules, sim, script}` plus `nav` or not), because F0j adds it and
AT17 tests it. R1's step 8 puts bounds and nav bake in the definition, so
`nav` is likely in.

**F-28 (low) Test placement for `crpg-game`.** `crpg-testkit` depends on
`crpg-server` (`crpg-testkit/Cargo.toml:34`), which will depend on
`crpg-game`; `crpg-game` therefore cannot dev-depend on testkit (AGENTS.md
rule and the `ALLOWED` row). Its cross-layer tests live in testkit, like the
sim's. Say so in F0j so the worker does not add the edge.

## Check by check (your seven points)

**(1) Every A item testable and proven?** No; see F-15. A0 is review-only,
which is acceptable for a process rule, but A0(b) has a cheap automated
partner (AT2's `match` with three arms) that could be extended to the host
`Intent` and the v5 `IntentBody` count.

**(2) A1/v5 vs the authority rule and frozen v1-v4.** Consistent on the
points that matter: clients submit ordinary intents, the server validates in
one function, v1-v4 bytes stay frozen, the embedded client reads offers from
its link not from `Host` (the R1 F6 defect). Defects: F-05 (pages), F-07
(facts, disclosure, advisory offers, preview), F-20, F-21. One observation, no
defect: the wire target is a `NetId` and A1.1's header target is an
`EntityId`; the host maps, as it does for v4 `DeclareAction`; the actor is the
envelope header's, as in v4.

**(3) A2 placement and the hash argument.** The reasoning for `Campaign`
above the area worlds is better than R2's `World.campaign` field: the
two-areas-loaded-at-once case (co-op players in different areas) really does
fail for a field of one `World`, and R2's own S2 conceded that travel must
carry the field between worlds. The absence-compatibility argument is sound
for what it states: with campaign state empty and one area held,
`authority_hash` is `history_hash` of that area byte for byte, so nothing
moves for a campaign that uses none of it; a campaign section absent when
empty keeps saves loading. What is not sound is the cost accounting: the quest
move changes `World`'s public API and JSON shape, breaks the readers in F-01,
and the "goldens move" sentence is probably empty while the real cost
(shape pins, four crates) is unstated. The move is justified (AT9 cannot pass
with quests in area A's `World`); it just is not a one-crate task. Also see
F-08 (journal), F-09 (ids), F-10 (AT9 ownership), F-11 (scope refusal).

**(4) A3 placement and approvals.** The placement is legal. `crpg-game`
depending on core, data, rules, sim, script (and nav) is acyclic and
upward-clean; `crpg-server`, `crpg-cli` and `crpg-godot` rows are
`(None, ...)` and allow it; no `crpg-game -> crpg-net`, `-ai`, `-persist`,
`-server` edge is needed. `crpg-game` has to be added to `ALLOWED` or
`deps.py` fails ("a crate missing from it is itself a failure"), and to
`IO_FREE_CRATES` (`deps.py:80`). `blake3 = "1"` is in the workspace
(`Cargo.toml:16`) and the lock (`Cargo.lock:39-40`, 1.8.7), used by
`crpg-data`, `crpg-persist`, `crpg-server`, `crpg-sim`; the claim is accurate,
though the dependency may be unnecessary (F-14). Incomplete or inaccurate:
F-04 (persist edge, other new edges), F-06 (lint code), F-14, F-27, F-28.

**(5) F0 rows.** Each fits one crate on paper except F0c (F-01), F0j (new
crate plus lint and root docs; acceptable for a new-crate task, as T152 did
for `crpg-ai`) and F0m (F-16). No cycle. Nothing in T171 can start before its
seam on the stated edges, except through F-16's missing edges (F0i/F0c-2,
F0g/F0j) and F-02 (seats). F2 (data) correctly needs only F0b;
F3 needs F0a, F0b, F0c; F5 needs F0h and F0i.

**(6) R0 3.2.** Left out; belongs in GD as GD12 (F-19, text given).

**(7) Overreach beyond tier-1 need.** Mostly none: A1, A2 and A3 each answer
a critical finding and each is used by a tier-1 row. Mild items: the
transform-less encounter (F-23; tier 2 in row 5.5, probably already true);
"calendar" in A2.1 (F-22); `World`-scope reinterpretation in A2.2 (F-11);
F0d on the critical path (F-26); the full `crpg-nav` option in A3.2 (F-27 is
the opposite problem: undecided). The decision not to build a general
subsystem lifecycle or an untyped custom store (A2.7) is correct and is the
right narrowing of R0 2.1.

## R3 findings the ADR should absorb

R3 was written after the draft; none is in the ADR (searched for
`override`, `entry`, `preview`, `locale`, `unsupported`, `not_executed`:
no hits besides unrelated text).

| R3 item | Where it lands | Status in ADR |
|---|---|---|
| F1/O1 placement overrides never applied (high) | A3.1 spec assembly; F0j | Missing (F-03) |
| F2/O2 `Campaign.entry` unread (high) | A3.4 `start`; rows 10.1, 15.2, A.9 | Missing (F-03) |
| F3/F4/O3 validate accepts what host refuses; "not executed" table (high) | A3.8; `crpg-data` executable set | Partly (A3.8 does it in `compile`; no data-side set, no warning class) (F-03) |
| F5/C2 UI document unreachable by the editor | Row A.8 Ed `S` -> `G`; F1 (T172) questions; F9 | Missing |
| F6 dialogue authorable, never run | F8 (T054 re-scope) plus a warning until then | F8 exists; the warning is missing |
| F7/C8 L1's "`crpgc` forms (W)" unmet; RT2's Ed `S` definition differs from L1 | Reconcile L1 bullet 4 and RT2; say L1's fourth bullet is unmet until T059d and T103f | Missing |
| F8/O8 variable scopes (four, plus graph locals) | A2.2 | Done, but see F-11 |
| F9/C5 `Faction.relations` unread; sides "closed" is half true | A3.6; Context list | A3.6 done but under-specified (F-12); Context list unchanged |
| F10/C1 no condition shape in `crpg-data`; row A.4 D is `G` not `S` | Row A.4; F2's list (add "conditions") | Missing |
| F11 `OnRest`, non-`Int` stat kinds, `Effect.grants`, `Item.stats`, `Creature.inventory` accepted and unread | F2/F3; a `validate` warning | F2/F3 cover the families; warning missing |
| F12/O5 odds preview has no host, wire or HUD | New F-row, or decide before v5 | Missing (F-07 d) |
| F13/O12 Godot surface exposes no pools, stats, effects, tags, timeline | F0o, F9 | Covered by F0o/F9 (row text should cite O12) |
| F14/O6/C7 X5 has no package slot (`crpg.actions/1`) and no trigger declaration; X3 overstated | X3, X5 text; F13 | Missing: X5 still says components "declare ... in its package" with no slot; X3 still says "exists today" |
| F15, F16, F17 (neighbours/ambience/asset keys; standalone graphs; two-area encounter) | `validate` warnings, F-row `not_executed` table | Missing (low) |
| F18 amend rows A.4 (D), A.8 (Ed), 5.5 and 10.4 (Sim), 4.5 (Cli), RT2 vs L1 | Range table | Missing (F-17) |
| C3 also 10.7 "Fixed dungeons" Sim `S` | Row 10.7 (ADR:924) | Missing; R3 named 5.5 and 10.4 only, 10.7 has the same cite |
| C4 4.1 Cli `S` vs 6.3 Cli `G` contradict | Rows 4.1 (ADR:838), 4.5 (ADR:842), 6.3 | Missing |
| C6 "event pages running on the host" listed as closed; "Still narrow" omits 9 of 11 triggers and 5 of 8 nodes | Context lists (ADR:57-58, 76-79) | Missing |
| C10 hook names in F14/11.7 (`OnMove`, `OnApplyEffect`, `OnRemoveEffect`, `OnActionDeclared`) are not `KernelHook` variants | F14 says "vocabulary"; fine | Already worded correctly |
| C11 5 of 8 node kinds, not 5 of 7 | Wherever R0's count is used | ADR does not repeat it; no action |
| F19 dedicated server executes none of this data (critical) | A3 | Done |
| O7, O9, O10, O11, O13 (graphs, locale merge, assets, stat kinds, two-area encounter) | `validate` warnings | Missing (low) |

## Not checked

- I did not run the lints, build or any test; AT1-AT17 are judged by what
  they would catch, not by running them. The mutation harness was not used:
  the tests do not exist yet.
- I did not recompute RT5 (row counts) and did not verify the cells outside
  the ones R3 names.
- I did not trace whether a zero-event v3 page is published (R2 also left it
  open), which matters to A1.6's `HistoryEvent::Operation` journaling.
- I did not check Linux build coverage of `crpg-godot` tests (F-24).
- I did not read ADR-0029 U9 or T143 beyond the cites above.

## Agent log

- 2026-12-06 (UTC) · claude-code (reviewer) + ADR-0039 section A review · Reviewed the foundations section, F0 rows and AT1-AT17 against the user's decisions, R0-R3, AGENTS.md and the code, so the architect can fix the quest-move breakage, the seat-plan gap, the approval scope and the unabsorbed R3 findings before acceptance.
