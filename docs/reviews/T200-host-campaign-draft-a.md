# T200 host holds the Campaign — draft a

## Readings

Facts are at base `88bbc747`; `serve.rs` and `main.rs` were re-checked
after T196g. The fact pack `docs/reviews/F0f-host-campaign-facts.md`
was read in full. No other `T200-*-draft-*` file was read.

1. **Host field.** `Host` holds one `campaign: Campaign` in place of
   `history: HistoryWorld` (`crates/crpg-server/src/host.rs:1065`). One
   loaded area is the contract until F11: `Campaign::new(history)` keys
   that area by `history.world().area()`, which may be `None` for an
   unbound legacy world (`crates/crpg-sim/src/campaign.rs`). No area
   loaded/unloaded mark is added (T184 Decision 1 A, T184 reading).
2. **Constructors.** `Host::new(seed, config, now_ms)` (`host.rs:1128`)
   wraps `HistoryWorld::new(seed)` in `Campaign::new`; the key is the
   world's `area()`, `None` when unset. `Host::from_history(history,
   config, now_ms)` (`host.rs:1135`) wraps `Campaign::new(history)` and
   keeps the `PendingHistory` refusal. `Host::restore`
   (`host.rs:1186`, crate-private) takes a `Campaign` and keeps its
   signature shape otherwise. None of these bind pages; attach is still
   separate.
3. **History routing.** Every `self.history`/`host.history` site in
   `host.rs`, `host/ops.rs`, `host/accept.rs`, `host/pages.rs` routes
   through the campaign's loaded area: `campaign.world()` (or the
   area-mut accessor) replaces `history` for tick, events, journal,
   capture and authority reads. The crate-private `Host::history()`
   (`host.rs:1294`, only `checkpoint.rs:151,161`) becomes
   `Host::campaign(&self) -> &Campaign` plus a crate-private
   `campaign_mut`. No public `&mut HistoryWorld` is added.
4. **Authority hash.** `Host::authority_hash` (`host.rs:1238–1240`)
   returns `campaign_hash(&self.campaign)`. `Campaign::campaign_hash`
   (`campaign.rs:662–686`) emits only the area wrapper when campaign
   state is empty, byte-equal to `history_hash` for one area (AT10,
   `campaign.rs:655–686`). No hash schema changes.
5. **Save section.** Checkpoints keep their existing field order
   (`checkpoint.rs:12–26`). Writing stays byte-identical to today
   whenever campaign state is empty and one area is loaded (AT10): a v1
   or v2 checkpoint is written exactly as now, with `"history"` only.
   When campaign state is non-empty, a new version 3 is written:
   `{"version":3,"incarnation":..,"protocol":..,"server_tick":..,
   "history":{..},"campaign":{..},"captured":[..],"capture_acknowledged":..}`
   (v2 adds `"host_records"` before `capture_acknowledged`). The
   `"campaign"` object carries the serialized `CampaignState` (serde
   omits empty state, `campaign.rs` serde), and the loaded area's key
   so restore can rebuild `Campaign::restore(state, areas)`. With one
   area, `"history"` is that area's `HistoryWorld`; the campaign section
   stores only state plus the key. Refuse a v3 where `"history"`'s
   `world().area()` disagrees with the campaign key. v1 and v2 loads
   rebuild `Campaign::new(history)` (empty state, area from history).
   Refusals: unknown version (existing rule), duplicate/missing fields,
   campaign state invalid, unordered/empty areas, `server_tick !=
   history.world().tick()` (existing check `checkpoint.rs:208–210`),
   `pending_len() != 0` (existing `:205`), size caps. The save header
   and `HOST_SAVE_VERSION`/`HOST_SAVE_DIGEST_VERSION` do not change.
6. **Page pass.** The two page tails (`host/ops.rs:229`,
   `host/accept.rs:65`) both call `pages::run_page_pass`
   (`host/pages.rs`), which today calls
   `self.history.run_script(|world| bound.interpreter.advance(...))`
   (`host/pages.rs:100`) and turns a refusal into
   `HostError::Invariant("page pass refused by the history")`
   (`host/pages.rs:115`). T200 runs the pass as
   `campaign.run_script(area, |staged|
   interpreter.advance_staged(staged, &events, limits))`, where the
   interpreter was built from
   `PageVocabulary::new(..).with_operations(registry.cloned())`
   (T191b). **One commit per pass** (T191b manager leaves this to
   T200): a pass's events and due continuations are staged together and
   committed once by `Campaign::run_script`; if any page slice or
   operation is refused, nothing in the pass applies. Reason: T191a's
   `run_script` is the only one-commit batch API and stages the whole
   pass; per-page commit would need a commit boundary T191a does not
   expose and would let an earlier page's state leak past a later page
   refusal inside one host step. Cost: two pages in one pass are no
   longer independently committed; AT5b only requires a refused second
   operation in one page to apply neither, which holds. This departs
   from row F0f's wording "one commit per page"; see Q1.
7. **Page vocabulary and registry.** `Host::assemble` installs
   `OperationRegistry::builtins()` (`host.rs:1148`). Attach
   (`host/bootstrap.rs`) builds the page vocabulary with
   `with_operations` from that registry (cloned; `with_operations`
   takes it by value, T191b) and calls
   `definition.build_interpreter(vocabulary)`
   (`crates/crpg-game/src/definition.rs:256–260`). Registry is host
   state, never saved (`host.rs:1066–1069`); the vocabulary is built
   at attach only.
8. **Journal and capture.** A committed page pass journals through
   `HistoryWorld::commit_script_batch` exactly as today; capture stays
   owned by `commit_accepted`/`complete_host_op` and the acknowledged
   range is unchanged. `Campaign::apply_operation` returns
   `CampaignApplied::{Area, Travel}` (`campaign.rs`); T200 maps it to
   the same journal/capture path as the world path, with `Travel`
   refused as a host fault until F11 (one area only). The capture
   stream is today's (ADR-0039: `:842`). No new capture record op is
   added.
9. **Quest reads.** `Host::quest_state` (`host.rs:1272`) and
   `Host::quest_count` (`host.rs:1278`) read through
   `Campaign::quest_state`/`Campaign::quests` (`campaign.rs:285–292`),
   not `World` accessors. `serve.rs` and tests keep their call sites;
   `quest_count` stays `pub`. Quest move step 3 ends here; step 4 is a
   later task.
10. **Attach gate extended.** T196e gated only v2 loads until attach
    (T196 Reading 7). T200 extends the gate to **every** load and
    restore: `load_checkpoint`/`load_checkpoint_from_reader` and
    `load_host_file` produce a host in the `NotAttached` state (unless
    assembled from a definition by `Host::start`, which attaches
    through the caller), and every operating entry checks
    `require_attached` before running. `Host::new` and
    `Host::from_history` are fresh construction, not restores, and keep
    today's behaviour only until attach? No — they are also restores of
    a kind only when constructed bare; decision: they remain ungated
    (T196 Reading 7 says they are not restores), callers attach before
    operating where they use the definition. Every caller that loads or
    restores now calls `attach`: `serve.rs:520–527` already does;
    `main.rs` verifies; the crpg-server tests that call
    `load_checkpoint`/`load_host_file`/`Host::restore` gain an attach
    or move to `Host::start`; `crpg-testkit`'s host tests need a
    companion edit (Q2) because T200 may not edit another crate.
11. **Failure rollback.** Each host step is one campaign commit: a page
    refusal returns the existing `Invariant`/refusal host error, the
    campaign and its journal are unchanged (A1.3 steps 1–7), and the
    authority hash is unchanged. Publication faults stay host faults
    after commit. Nothing is partially journaled or captured.
12. **Assumed of T191b.** T191b supplies `PAGES_CALL_OPERATIONS =
    true`, `PageEffect::Operation`, `PageVocabulary::with_operations`,
    `Interpreter::advance_staged`, and stages operations on
    `StagedState` (T191b contract, `tasks/T191b.md:190–267`). T200
    assumes the merged T191a+T191b base; no `crpg-script` signature
    changes.

## Parts

Each part is one implementer run (about 20 minutes) in `crpg-server`,
in this order. Only P3 and P1 touch saves and hashes (S-set).

| Part | Scope | Two keys |
|---|---|---|
| P1 | `Host.campaign`, constructors, routing of all `self.history` sites, `Host::campaign` accessor, `authority_hash`, quest reads | yes (`host_campaign.rs`) |
| P2 | Page pass via `Campaign::run_script` + `advance_staged`; attach builds vocabulary with `with_operations`; `CampaignApplied` mapping and `Travel` refusal | yes (`host_pages_operations.rs`) |
| P3 | Checkpoint v3 (`campaign` section), v1/v2 rebuild, validation, encode via `Host::campaign()` | yes (`host_save_campaign.rs`) |
| P4 | Attach gate on every load/restore, `require_attached` in operating entries, crpg-server callers/tests move to attach | yes (`attach_gate.rs`) |
| P5 | Capture/journal checks for page-operation passes, `host_reconnect` debug-string test update, source guards (`g21`, `run_source_rules`, `host_pages` fenced tokens) | no |
| P6 | AT5, AT5b (host half), AT9b, AT10 host tests and docs/architecture updates | yes (`host_campaign.rs` end-to-end) |

## Interface (Rust)

```rust
// crates/crpg-server/src/host.rs (private fields and crate API)
use crpg_sim::{Campaign, CampaignState};

pub struct Host {
    // replaces `history: HistoryWorld`
    campaign: Campaign,
    // registry/attached/saved_digest unchanged shape
}

impl Host {
    pub fn new(seed: u64, config: HostConfig, now_ms: u64) -> Result<Self, HostError>;
    pub fn from_history(history: HistoryWorld, config: HostConfig, now_ms: u64)
        -> Result<Self, HostError>;
    pub(crate) fn restore(
        config: HostConfig,
        campaign: Campaign,
        captures: Vec<CaptureEntry>,
        capture_acknowledged: u64,
        now_ms: u64,
    ) -> Self;
    pub fn authority_hash(&self) -> [u8; 32]; // campaign_hash(&self.campaign)
    pub fn quest_state(&self, quest: Ulid) -> Option<Ulid>;
    pub fn quest_count(&self) -> usize;
    pub(crate) fn campaign(&self) -> &Campaign;      // replaces history()
    pub(crate) fn campaign_mut(&mut self) -> &mut Campaign;
    pub(crate) fn loaded_area_key(&self) -> Option<AreaId>; // host-internal, from campaign
}
```

Checkpoint encode/decode internally gains version 3 and the optional
`"campaign"` section; `CheckpointError` and public load signatures do
not change. `Host::attach` signature is unchanged; it builds the page
vocabulary with the host registry and calls `build_interpreter`.

## Behaviour

Numbered per part. Every item has a test in **Tests**.

**P1 — Campaign field and reads**
1. `Host::new` holds a `Campaign` with one area keyed `None` when
   `HistoryWorld::new` has no area, and `server_tick` reads that area.
2. `Host::from_history` wraps a non-empty `HistoryWorld` as one area and
   still refuses `PendingHistory` with the journal untouched.
3. `authority_hash` equals `campaign_hash`; for a host with no campaign
   state and one area it equals the old `history_hash` (AT10).
4. `quest_state`/`quest_count` return what the campaign's loaded area
   records, including after a page or operation commit.
5. `Host::restore` rebuilds from a `Campaign` and starts paused with
   `PauseReason::Restore`, as today.

**P2 — Page pass and operations**
6. A bound page pass calls `Campaign::run_script` once with
   `advance_staged`; a pass with no page effect commits once and its
   journal/capture are byte-equal to the pre-T200 adapter path.
7. A page action returning `PageEffect::Operation` for `rest.take`
   commits through A1.3 and produces the same authority hash as a
   player `rest.take` from the same state (AT5 page half).
8. A page whose second operation is refused applies neither operation
   and leaves the authority hash unchanged (AT5b host half); the host
   returns the existing refusal/fault path.
9. A page operation outside the handler's declared change set is
   refused as `NotAllowedChange` and nothing in that pass commits.
10. `attach` gives the interpreter a vocabulary carrying the host
    registry; an operation id present only in that registry is accepted
    by `advance_staged`, and an unknown id is refused.
11. `CampaignApplied::Travel` from a page operation is a host fault
    (one-area host) and rolls the pass back; `Area` maps to the normal
    journal/capture path.
12. Capture acknowledgement and retained capture records after a
    page-operation pass are the same shape as for an accepted player
    command; no new record op appears.

**P3 — Save section**
13. A checkpoint written with empty campaign state has today's v1/v2
    bytes verbatim (AT10); old v1 and v2 checkpoints load into a host
    whose campaign has the area from history and empty state.
14. A checkpoint with campaign state writes version 3 with `"campaign"`
    after `"history"`; loading it restores the variable and the quest
    state (AT9b, single loaded area).
15. Version 3 refuses a campaign key that disagrees with the loaded
    history area's key, refuses unknown or duplicate fields, refuses an
    empty or out-of-order area list, and refuses `server_tick` not
    equal to the loaded area tick.
16. Save header versions and digests are unchanged; a v2 save with
    campaign state carries it inside the checkpoint payload, not in the
    header.
17. A checkpoint whose campaign state is empty still selects v2 when
    host records exist and v1 otherwise, preserving `host_records`
    order.

**P4 — Attach gate**
18. `load_checkpoint`, `load_checkpoint_from_reader` and
    `load_host_file` return a host that refuses operating entries with
    `NotAttached` until `attach` runs, for v1, v2 and v3 alike.
19. `attach` binds the definition, pages and vocabulary once; a second
    attach keeps today's behaviour (existing refusal/replace rule) and
    never changes saved state.
20. `serve.rs` load path attaches before any host operation; a v1
    save no longer operates unattached (legacy line still printed).
21. `Host::start` produces an attached host through the serve caller
    and behaves as today at the entry area.

**P5 — Guards and reporting**
22. The source guards still pass with the new children and no globs;
    `g21_operation_entry` allows only `operation.rs` to call
    `apply_operation`, now also covering `Campaign::apply_operation`
    through the accepted entry.
23. The `host_reconnect` debug-string assertion is updated to the new
    field name and keeps checking host identity.

## Errors and limits

- Existing `HostError` variants stay; new gating reuses `NotAttached`
  (T196e) and `HostError::Invariant` for a page pass refusal as today
  (`host/pages.rs:115`), unless T196 already maps page faults; no new
  public error string if avoidable. Page-operation refusals surface the
  A1.3 refusal reason as data where the current path allows.
- `CheckpointError` gains no variant: a bad campaign section maps to
  `Malformed`, invalid campaign authority to `AuthorityInvalid`,
  unsupported version to `UnsupportedVersion { version }`.
- Caps unchanged: checkpoint ≤ `MAX_CHECKPOINT_BYTES` (16 MiB), save
  header caps 150/182, capture 4096 records/8 MiB/16 KiB/3–4 new
  events, `MAX_HISTORY_EVENTS`/`MAX_HISTORY_PAGE`.
- One loaded area; a second area or `Travel` is refused until F11.
- Version 3 growth is bounded by the existing checkpoint cap; the
  campaign state JSON is bounded inside it.

## Tests

Each numbered Behaviour item has one named test.

- `host_campaign.rs`: `p1_new_host_keys_unbound_area_none`,
  `p1_from_history_refuses_pending_journal`,
  `p1_authority_hash_is_campaign_hash_and_matches_history_hash`,
  `p1_quest_reads_route_through_campaign`,
  `p1_restore_pauses_with_restore_reason`.
- `host_pages_operations.rs`:
  `p2_pass_commits_once_and_bytes_match_adapter`,
  `at5_page_rest_take_matches_player_hash`,
  `at5b_second_operation_refused_applies_neither_host_side`,
  `p2_undeclared_page_operation_is_not_allowed_change`,
  `p2_attach_vocabulary_uses_host_registry`,
  `p2_travel_campaign_applied_is_fault_and_rolls_back`,
  `p2_capture_after_page_operation_matches_player_command`.
- `host_save_campaign.rs`:
  `at10_empty_campaign_checkpoints_byte_identical_v1_v2`,
  `at9b_v3_roundtrip_keeps_variable_and_quest_one_area`,
  `p3_v3_refuses_key_mismatch_duplicate_fields_empty_unordered_areas_bad_tick`,
  `p3_save_header_versions_and_digests_unchanged`,
  `p3_v3_with_host_records_keeps_v2_record_order`.
- `attach_gate.rs`: `p4_every_load_refuses_until_attach_v1_v2_v3`,
  `p4_attach_once_keeps_saved_state`,
  `p4_serve_load_attaches_before_operating`,
  `p4_start_host_is_attached_at_entry`.
- Guards: existing `run_source_rules`, `g21_operation_entry`,
  `host_pages` token fence, updated to cover a new `campaign` child if
  one is added; `p23_host_reconnect_debug_identity`.
- AT10 host test checks authority hash, v1/v2 save bytes and capture
  bytes against pre-change fixtures for a campaign with no quest,
  variable, standing, roster or clock.
- AT5b host test exercises a two-operation page through `run_script`;
  AT9b loads with `load_host_file` plus `attach` and reads the
  variable and quest after reload.

## Existing tests that change

- `crates/crpg-server/tests/host_pages.rs` (page pass and refusal
  tests, incl. fenced-token check `:1315–1335`): pass now goes through
  `Campaign::run_script`; expected journal/capture stays the same except
  the per-pass commit rule; fence list extended for any new tokens.
- Checkpoint version pins `host_records.rs:487–488` and sibling
  checkpoint tests: v3 becomes the version written only when campaign
  state is non-empty; existing v1/v2 cases keep asserting 1/2 (why not
  weakened: the pinned values still guard old byte formats).
- `host_save.rs:1347` (`HOST_SAVE_VERSION == 1`): unchanged; save
  header remains 1/2.
- `g21_operation_entry.rs:593–640`: the 34-file scan must include
  `host/bootstrap.rs`/`host/campaign` if added and must still pin
  `apply_operation` to `operation.rs`; update the file list, not the
  rule (why not weakened: the invariant is the same, the scan just
  covers new files).
- `run_source_rules.rs`: requires every host child listed, no globs,
  and `host.rs` ending in `#[cfg(test)] mod tests;`; add new children.
- `host_reconnect.rs:630–632`: asserts a Debug string containing the
  host field name; rename `history` to `campaign` in the assertion
  (why not weakened: it still identifies the restored host).
- All crpg-server tests calling `load_checkpoint`/`load_host_file` and
  then operating (21 files named in `F0f-host-campaign-facts.md` §3)
  gain `attach` or `Host::start`; these are mechanical caller moves,
  not assertion changes.
- `serve.rs:520–527` already attaches; `main.rs` already attaches on
  load, so no behaviour test weakens.
- `docs/architecture/crpg-server.md`/`AGENTS.md` if they still say the
  host owns `HistoryWorld`; agent-edit signature required.

## Owns

`crates/crpg-server/` source and the crpg-server tests whose callers
move to attach; `crates/crpg-server/AGENTS.md` and
`docs/architecture/crpg-server.md` edits implied by this task. Nothing
in `crpg-sim`, `crpg-script`, `crpg-game`, `crpg-godot`,
`crpg-testkit` or `crpg-cli` is owned (Q2 for testkit).

## What must not change

- `crpg-sim` `Campaign`, `CampaignState`, `StagedState`, `run_script`,
  `campaign_hash`, `Campaign::restore` signatures.
- `crpg-script` `PageVocabulary::with_operations`/`operations`,
  `advance_staged`, `PageEffect::Operation`.
- Existing v1/v2 checkpoint byte formats and all v1/v2 fixtures.
- Save binary headers and `HOST_SAVE_VERSION` = 1,
  `HOST_SAVE_DIGEST_VERSION` = 2, digest size 32.
- `authority_hash` output for an empty-state one-area campaign (AT10).
- Capture wire/record formats, acknowledgement rules, queue caps.
- Pages remain off until attach; no host ships operating unattached.
- No `HashMap`/`HashSet`; no `f64`; no upward dependency edges.

## Used from T184, T185, T190, T191 and T196

- T184 (F0c-1): `Campaign::new(HistoryWorld)`, `Campaign::restore`,
  `campaign_hash` and the unbound-key `None` area allowance (AT10
  proof). T184 Q15 on unloaded-area save shape is answered in Reading 5
  (one area stored now; campaign section stores state+key).
- T185 (F0c-2a): `Campaign::{quests, quest_state, run_script,
  script_only_change}` and the staged batch all-or-nothing rule.
- T190 (F0i-1): `StagedState` and `advance_staged`; the `&mut World`
  adapter is no longer called by the host after T200.
- T191a/T191b (F0i-1/F0i-2): `PageEffect::Operation`,
  `PageVocabulary::with_operations`, `advance_staged` staging
  operations, the single `run_script` commit, and the "one commit per
  page vs per pass" question delegated to T200 (answered Reading 6/Q1).
- T196 (F0l): `attach`/`Bootstrap`, `NotAttached` gating for v2
  (Reading 7), registry ownership and the A3.4 attach rule, extended
  here to every restore.

## Out of scope

- Second loaded area, `area.travel` on the host, unload/travel/grant
  re-keying (F11), capture across travel.
- Host v5 sessions, offered operations/facts/previews (F0h).
- Storage move/offline save tools (F0c-2d).
- Deleting the `Interpreter::advance(&mut World)` adapter (F0c-2b2).
- Quest move step 4 in `crpg-godot` (F0c-2c).
- Authored page operation calls and the acting creature (T191b D1(a)
  later row).
- Roster/faction/clock content beyond what T184 placed in
  `CampaignState`.

## Open questions for the architect

1. **Commit granularity in a page pass.** Pick one commit per pass
   (Reading 6, `run_script` around the whole pass) or one per page
   (needs a new commit boundary in T191a). **Pick: per pass**, because
   it is the only staged API T191a exposes, it satisfies AT5b, and
   per-page commit would let a later page's refusal leave an earlier
   page applied inside one host step. Row F0f wording says "one
   commit per page"; if the architect insists, add a T191a follow-up
   before T200.
2. **crpg-testkit companion edit.** Extending attach gating to v1 and
   `load_checkpoint` breaks `crpg-testkit/tests/host_movement.rs`
   (T196 Reading 7), which T200 cannot edit under the one-crate rule.
   Options: (a) a small companion T200b in `crpg-testkit` adding
   `attach`; (b) follow T196's wording and gate every load/restore
   only inside crpg-server tests? That does not gate library hosts.
   **Pick: (a), companion task merged in the same batch**, because the
   A3.4 rule is about the library, not tests.
3. **Checkpoint version 3.** Pick writing v3 only when campaign state
   is non-empty, keeping v1/v2 bytes for AT10 and keeping the save
   header at 1/2. **Pick: yes**; alternative always-v3 moves every
   save and breaks AT10.
4. **v3 shape for areas.** Pick `"history"` = the one loaded area's
   `HistoryWorld` plus `"campaign"` = state and area key, refusing a
   key mismatch; alternative a full areas array duplicates history
   bytes. **Pick: first**; F11 can widen the section.
5. **`Host::restore` parameter.** Pick taking a `Campaign` (crate
   private); alternative `(CampaignState, Vec<HistoryWorld>)` makes
   `Campaign::restore` validation duplicated. **Pick: `Campaign`**.
6. **`Host::new`/`from_history` and attach.** T196 Reading 7 says they
   are not restores. Pick leaving them ungated (callers that operate
   through a definition attach explicitly), so existing embedding tests
   keep working; alternative gating them breaks crpg-godot's
   `Host::from_history` open path and adds scope. **Pick: ungated**.
7. **Which creature acts in a page operation.** T191b D1(a) ships
   script support; the host test binds a trusted page action, no
   authored actor. **Pick: trust the page-provided operation as T191b
   defines; no host-side actor rule in T200.**
8. **Travel from a page operation.** Pick treating
   `CampaignApplied::Travel` as a host fault on a one-area host until
   F11; alternative ignore/refuse as `NotAllowedChange`. **Pick: host
   fault, rolled back** (A1.3 step 8).
9. **Page pass refusal error surface.** Pick keeping today's
   `HostError::Invariant("page pass refused by the history")` message
   unless T196 already added a typed page fault; alternative add a new
   `HostError` variant. **Pick: first** (no public error change).
10. **Guard scans in P5.** Pick adding new host child files to
    `run_source_rules.rs`/`g21_operation_entry.rs` lists rather than
    avoiding new files; **Pick: add files to lists**, preserving the
    no-glob rule.
11. **Docs edits inside T200.** `docs/architecture/crpg-server.md` and
    `crates/crpg-server/AGENTS.md` must state campaign ownership and
    attach gating; **Pick: update in P6 with the agent log signature**.
12. **Does a page operation's `rest.take` hash equality need a fresh
    fixture?** AT5 compares page vs player from one state in one test;
    no stored hash golden exists in crpg-server. **Pick: in-test
    equality only**, no new stored golden.

## Agent log

- 2026-12-30 (UTC) · opencode/deepseek-v4.1-flash-free + T200-draft-a · Drafted the T200 host-holds-Campaign contract from the fact pack and base `88bbc747`, settling save v3/AT10, per-pass page commit, page vocabulary via T191b, attach gating for every restore, and quest/capture routing, with open points for the architect.
