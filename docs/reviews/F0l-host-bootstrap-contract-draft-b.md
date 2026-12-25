# F0l host bootstrap — contract draft (blind draft b)

> Blind draft for the architect. Written from the fact pack
> `docs/reviews/F0l-host-bootstrap-facts.md` (base `19d65704`) and the code at that
> base; the author did not see the other draft. Every current-code claim cites
> file:line at that base. Where a choice was forced, it is flagged in
> [Open questions for the architect](#open-questions-for-the-architect).

## Header

- Row: ADR-0039 F0l **Host bootstrap** (`docs/adr/0039-crpg-range-and-scope.md:1811`).
- Crate cell: `crpg-server` (one task = one crate; cross-crate rows are listed in
  "Manager edits this contract implies").
- Kind: C, S. Parts are marked S or not below.
- Acceptance rows: AT12c, AT15, AT16 (server half), AT23, AT24 (server half), AT30.
- Depends on: F0e (T195), F0j-2 (T194), F0k, F0r (T183).
- Base commit for all citations: `19d65704d7262c0c5b0d2f66051964bc8eeccda9`.

## Task

F0l gives `crpg-server` one bootstrap for both hostings. A host is built from a
compiled `GameDefinition` in exactly two ways (ADR-0039 A3.4,
`docs/adr/0039-crpg-range-and-scope.md:1102-1116`):

- **`start`** — a fresh host at `Campaign.entry`: the entry area's world is
  created, the seat plan's members are placed at `entry.spawn`'s transform,
  and the entry area's start encounter starts (every encounter there with no
  `engage` list starts at `start`, first in document order if several;
  encounters with `engage` start from their trigger or a page). `start`
  finishes by running `attach`'s install phase, so a started host is always
  attached.
- **`attach`** — on a fresh or a restored host, binds the page interpreter
  (`GameDefinition::build_interpreter`, `crates/crpg-game/src/definition.rs:221`),
  the entry area's bounds and nav (baked from `area_bounds`,
  `definition.rs:159`), the settings preset (A3.7), and the operation registry
  (A1.2). `attach` is required after every restore: `Host::restore` leaves
  pages unbound (`crates/crpg-server/src/host.rs:1168-1187`; `pages: None`
  from `assemble` `host.rs:1162`). A host that must be attached and is not
  refuses operations; it never drops pages silently (15.2).

Both routes share one definition-bind phase (interpreter, bounds/nav, preset,
registry, digest) and one seat/grant derivation, and both run the same code
for the embedded (`LocalHost`) and the dedicated (`QuicHosting`) hosting. The
row also moves the one AI driver into `crpg-server`, puts the content digest
in a new save header form, reworks the dedicated binary onto a campaign
directory walked with A3.1's limits with `serve` lifted into the library and
F0x removed, and adds `game_parity`'s server half.

Acceptance rows owned here: AT12c (host start refuses the AT12a and AT12b
campaigns with the same codes), AT15 (save/restore/attach/continue equals an
uninterrupted run; no `attach` refuses the first operation; an edited
authoritative document is refused and an edited locale accepted; a save with
no digest attaches and is stamped), AT16 server half (both hostings end with
one authority hash, quest state and kept page runs; the three controls fail),
AT23 (two seat plans give two grant sets; no `players` gives today's grants;
`missing_seat_plan` surfaces; no host reads a runtime id file), AT24 server
half (a restored-and-attached host keeps its preset; both hostings pace one
real-time AI turn identically under one manual clock), AT30 (two campaigns
differing only in `entry` start in different areas).

## Parts

Seven implementer runs, in dependency order. Each leaves `cargo test
--workspace` green and `crpg-server --bin crpg-server` running. **S** marks a
part that changes a persisted or serialized shape (ADR-0039 "Compatibility,
hash and dependency impact", `:1626-1628`: a schema, the `World`, tick order
or the protocol) and therefore carries the S-set review; the rest do not.

| # | Part | Size (est.) | S | Depends on | Leaves green with |
|---|---|---|---|---|---|
| F0l-b | the digest save header form | ~250 lines + 12 tests | **S** (save schema) | — | v2 header written when a digest is attached, v1 still read |
| F0l-a | definition edge, `Host::start` / `Host::attach` core | ~900 lines + 20 tests | no | F0l-b | a started host at `Campaign.entry`; restore+attach round-trip |
| F0l-c | the operation registry at `attach` | ~300 lines + 8 tests | no | F0l-a | declared operations admitted, unbound ones refused closed |
| F0l-d | grants from the seat plan | ~700 lines + 15 tests | no | F0l-a | one grant derivation for both hostings; invitations name seats |
| F0l-e | the one AI driver in `crpg-server` | ~500 lines + 12 tests | **S** (tick order) | F0l-d | both hostings drive AI with one pacer, sides from the world |
| F0l-f | the dedicated binary on a campaign directory | ~1000 lines + 25 tests | no | F0l-b..e | `start`/`load` from a directory, F0x gone, `serve` in the library |
| F0l-g | `game_parity`, server half | ~600 lines + 10 tests | no | all above | E/D parity over one fixture, three failing controls |

F0l-b is first because `attach`'s digest check reads what the header carried
(`LoadedSave.digest`). F0l-c is separate from F0l-a because the registry's
fail-closed stub policy is a decision point of its own (T194 left it to F0l)
and can land without moving `start`'s placement behaviour. F0l-e is S-set
because it *decides* the AI's position in the cycle order and pins it, even
though the chosen position is the existing one (`crates/crpg-server/src/run.rs:186-190`).
No part touches `crpg-contracts`, `rust-toolchain.toml`, a golden directory or
another crate's source.

## Readings

1. Fact pack `docs/reviews/F0l-host-bootstrap-facts.md` (base `19d65704`), all
   sections; §13 is the risk list this draft answers.
2. ADR-0039 A3.4–A3.9 (`docs/adr/0039-crpg-range-and-scope.md:1102-1145`,
   `:1147-1182`, `:1216-1229`, `:1287-1301`), A3.1/A3.3 (`:937-1003`,
   `:1059`), A3.8 (`:1231-1285`), row F0l (`:1811`), rows F0m-1/F0m-2/F0f
   (`:1812-1815`), acceptance rows (`:1952-1970`), the dependency asks
   (`:1650-1676`).
3. "Manager edits this contract implies" of `tasks/T183.md:1031-1057`,
   `tasks/T184.md:1485-1507`, `tasks/T194.md:897-924`, `tasks/T195.md:700-708`,
   plus T195 Readings 10–11 (`tasks/T195.md:128-132`) and T183 Readings 10–11
   (`tasks/T183.md:156-172`).
4. Code at this base: `crates/crpg-server/src/host.rs` (constructors
   `:1112-1187`, `authority_hash` `:1220-1222`, `bind_event_pages`
   `:1227-1231`, `quest_count` `:1260`), `src/host/{operation.rs,ai.rs,grants.rs,
   bindings.rs,movement.rs,pacing.rs,pages.rs}`, `src/save.rs`, `src/checkpoint.rs`,
   `src/main.rs`, `src/run.rs`, `crates/crpg-server/AGENTS.md`; and
   `crates/crpg-game/src/{definition.rs,operations.rs,placed.rs,digest.rs}`.
5. Next consumers, for fit only (not designed here): rows F0m-1, F0m-2, F0f
   (`docs/adr/0039-crpg-range-and-scope.md:1812-1815`) and
   `crates/crpg-godot/src/core/{authority.rs,authority/v4.rs,mod.rs}`.

## Shared interface

All additions are in `crpg-server` (one crate). Public additions and one
public signature change are authorised by this contract (the crate rule is
"changing a public item needs an ADR" — `crates/crpg-server/AGENTS.md`
"Public surface"; F0l *is* the ADR row that names them).

```rust
// crates/crpg-server/Cargo.toml: one new workspace edge (H-dep, ADR-0039 F-04,
// docs/adr/0039-crpg-range-and-scope.md:1656). No external dependency.
crpg-game = { path = "../../crates/crpg-game" }

// src/save.rs
pub const HOST_SAVE_VERSION: u32 = 2;        // was 1; the newest form written
pub const HOST_SAVE_VERSION_MIN: u32 = 1;    // new; the oldest form still read
pub const HOST_SAVE_FIXED_BYTES: usize = 54; // was 22; +32 digest bytes
pub const MAX_HOST_SAVE_HEADER_BYTES: usize = 182; // was 150

pub struct LoadedSave {
    pub host: Host,
    pub engine_version: String,
    pub digest: Option<crpg_game::Digest>,   // new field; header-carried, or None
}
// encode_host_save keeps its signature and today's exact v1 bytes.
pub fn encode_host_save_v2(
    identity: &SaveIdentity,
    digest: &crpg_game::Digest,
    checkpoint: &[u8],
) -> Result<Vec<u8>, SaveError>;
// save_host_file keeps its signature: writes v2 iff host.definition_digest()
// is Some, else today's v1 bytes.

// src/host.rs (methods live in the child module their area names,
// docs/architecture/crpg-server.md "file map")
pub struct StartOptions { pub preset: HostPreset, pub handlers: Vec<HandlerBinding> }
pub struct AttachOptions { pub preset: HostPreset, pub handlers: Vec<HandlerBinding> }
pub enum AttachSaved { Digest(crpg_game::Digest), Absent, Unknown }
pub struct AttachReport { pub stamped: bool, pub seat_encounter: Option<Ulid> }
pub enum HostPreset { SinglePlayer, Multiplayer }

impl Host {
    // Fresh host at Campaign.entry; runs the whole attach install phase at the end.
    pub fn start(
        definition: &crpg_game::GameDefinition,
        config: HostConfig,
        now_ms: u64,
        options: StartOptions,
    ) -> Result<Self, StartError>;

    // Definition-bind for a fresh or restored host. Idempotent per definition.
    pub fn attach(
        &mut self,
        definition: &crpg_game::GameDefinition,
        saved: AttachSaved,
        options: AttachOptions,
    ) -> Result<AttachReport, AttachError>;

    pub fn definition_digest(&self) -> Option<&crpg_game::Digest>;
    pub fn attached(&self) -> bool;
    // Seat-grant derivation (F0l-d): one code path for both hostings.
    pub fn seat_grants(&self, slot: &str) -> Result<SeatGrants, HostError>;
    pub fn ai_grants(&self) -> SeatGrants;    // every creature no seat claims
    // F0l-e: signature change. Sides now come from the world (Sides::of_encounter);
    // actors stay the caller's fact (T141a trap stands).
    pub fn drive_ai(&mut self, actors: &[EntityId], budget: AiBudget)
        -> Result<AiReport, HostError>;
}

pub struct SeatGrants {
    pub control: ControlGrant,
    pub disclosure: DisclosureGrants,
    pub facts: FactGrants,
}

// src/run.rs or src/host/ai.rs (new public item)
pub struct AiDriver { /* pacer, gate, actors */ }
impl AiDriver {
    pub fn new(actors: Vec<EntityId>) -> Self;
    pub fn run(&mut self, host: &mut Host, now_ms: u64) -> Result<(), HostError>;
    pub fn into_hook(self) -> AiHook;          // the existing hook type
}

// src/lib.rs: `serve` lifted into the library (F0l-f).
pub mod serve; // or `pub fn run_dedicated(config: DedicatedConfig) -> Result<(), ServeError>`
```

`Host::new`, `Host::from_history`, `Host::restore`, `load_checkpoint`,
`load_host_file` and `decode_host_save` keep their signatures exactly, so the
349 constructor/load call sites in 58 files (fact pack §3) compile untouched;
`Host::start` is a new associated constructor over the same private
`assemble`, and `Host::attach` is a new method (fact pack §3: neither exists
at base — `grep -rn "fn attach\|fn start(" crates/crpg-server/src` finds none
on `Host`). `LoadedSave` gains one field; nothing constructs that struct
outside `save.rs`.

## F0l-a — definition edge and `Host::start` / `Host::attach` core

### Interface

The shared-interface block is normative. Notes:

- `HostPreset` is the A3.7 preset choice: `SinglePlayer` installs
  `HostSettings::single_player()` (`host.rs:487-495`) and `Multiplayer`
  `HostSettings::multiplayer()` (`host.rs:498-505`). The *caller* (the
  hosting) knows its kind; the definition contributes the seat count (a
  one-seat plan is what single-player binds). `attach` re-applies the preset,
  so a restore keeps it (A3.7, `:1222-1224`) even though settings are never
  persisted (crate trap: "Pause and settings are never persisted").
- `AttachSaved` is what the loader found: `Digest(d)` from a v2 header,
  `Absent` from a v1 header, `Unknown` when the caller has no save at all
  (fresh `attach` before `start`, and F0m-2's route).
- `StartError` / `AttachError` are new public enums; their variants and check
  order are in "Errors" below.

### Behaviour

1. **`Host::start` check order** (all read-only; the first fault wins and
   nothing is built):
   0. the seat plan exists (`Seats::slots()` non-empty or
      `implicit_encounter()` `Some`, `crates/crpg-game/src/seats.rs:102-107`)
      — `StartError::MissingSeatPlan`. This is a defensive repeat:
      `crpg_data::validate_runnable` already errors `missing_seat_plan` at
      `/players` (`crates/crpg-data/src/runnable.rs:465-475`), so `compile`
      refuses the campaign first and the binary reports it at the
      `campaign` stage with that code (AT23);
   1. the entry area's bounds exist in `definition.area_bounds()`
      (`definition.rs:159-161`) — `StartError::MissingAreaBounds { area }`;
   2. every seat-plan placement names a creature placement
      (`GameDefinition::placed_creature`, `definition.rs:169-171`) —
      `StartError::SeatNotCreature { placement }` (the `crpg-data` validator
      already refuses this (`crates/crpg-data/src/validation.rs:1794-1835`);
      this is the host's own fail-closed repeat, AT23's refusal half);
   3. `attach`'s check phase (below), run against `AttachSaved::Unknown`.
   Then the build, in one pass: `assemble` (the private path of
   `host.rs:1130-1162`, with `registry` replaced per F0l-c) creates the
   `HistoryWorld`; the seat plan's members are placed in `entry.area` at
   `entry.spawn`'s transform (`Entry { world, area, spawn, transform }`,
   `definition.rs:31-40`; `compile.rs:132-137`) as creature records/entrants
   keyed by placement id; the start encounter is started from
   `GameDefinition::spec_tables()` (`definition.rs:194-196`) so its
   `hostility` table arrives (`placed.rs:198` — `Some(self.hostility)`,
   which is T183f's fill already landed at this base; no T183f work is
   needed here whatever T183 Decision 2 says); the opening envelopes are
   acknowledged exactly as the embedding does today
   (`crates/crpg-godot/src/core/mod.rs:1014-1016`,
   `history.acknowledge(history.last_sequence())`), which is the route that
   satisfies `Host::from_history`'s non-empty-journal refusal
   (`host.rs:1119-1127`); then `attach`'s install phase runs and the seat
   grants (F0l-d) are derived. `Host::start` is one call; it never leaves a
   half-built host (a failure before the install phase returns the error with
   no host).
2. **Encounter-start rule (A3.4 `:1106-1113`).** In the entry area, every
   encounter with no `engage` list starts at `start`, the first in document
   order if several; encounters with `engage` start from their trigger or a
   page (the host's `advance` already evaluates `crpg_sim::engagement_due`,
   crate trap "Engagement belongs to `advance`, after its own tick"). The old
   rule "the first encounter in the campaign"
   (`crates/crpg-godot/src/core/authority.rs:691-699`) is not used and is
   retired by F0m-1. **Shipped-campaign and golden list (H-golden):** of the
   four shipped campaigns only `campaigns/demo/adventure` has an `engage`
   list (`campaigns/demo/adventure/encounters/first-blood.json:2`, a proximity
   rule), so its opening changes: its one encounter no longer starts at
   `start`, it starts when the proximity engage fires or a page starts it.
   `campaigns/demo/walk`, `campaigns/fixtures/combat_basic` and
   `campaigns/fixtures/combat_srd` have no `engage` and keep today's opening
   (first document-order entry-area encounter starts at `start`). No stored
   golden moves: the only stored goldens are `crpg-testkit/goldens/*` and
   `crpg-sim/tests/goldens` (fact pack §12), which this row never feeds;
   every in-process authority-hash comparison that moves is listed in its
   part's test section.
3. **`Host::attach` check order** (read-only phase; the first fault wins and
   the host is byte-identical afterwards — same `authority_hash`, same
   settings, same `attached()`):
   1. digest: `AttachSaved::Digest(d)` and
      `definition.identity().digest != d` → `AttachError::DigestMismatch
      { saved: d, found }`;
   2. bounds: the entry area (and, for `start`, every area the seat plan
      touches) has authored bounds → `AttachError::MissingAreaBounds { area }`;
   3. interpreter: `definition.build_interpreter(vocabulary)`
      (`definition.rs:221-231`; it parses and validates no document, every
      fault it can raise was raised by `compile`) →
      `AttachError::Interpreter(Vec<PageProblem>)`;
   4. registry: F0l-c's build → `AttachError::Registry(RegistryError)`;
   5. nav bake: `area_mesh(min, max)` over the entry area's bounds, the same
      bake `bind_area_bounds` runs (`host/movement.rs:66-76`) →
      `AttachError::NavBake(..)`.
   The install phase then runs only infallible steps in this order:
   `bind_event_pages(interpreter, Limits::DEFAULT)` (its signature is kept,
   `host.rs:1227-1231`), `bind_nav_mesh` with the pre-baked mesh (which may
   place off-mesh movers, `movement.rs:37-52` — a mutation, hence strictly
   after every fallible step), `set_settings(preset)`, the registry swap
   (F0l-c), the digest record, and the `attached` flag. **A failed `attach`
   therefore leaves the host exactly as it was**: unattached (or previously
   attached to the same definition), pages as before, nav as before, settings
   as before, no digest stamped. A second `attach` with the same definition
   is idempotent (it rebuilds an identical interpreter, registry and mesh).
4. **The not-attached refusal.** `Host::attach` sets `attached = true` and
   `bind_event_pages` (the legacy route the 349 call sites and the embedding
   use) also clears the refusal, so no existing test changes. While the
   refusal is up, `enter_operation` (`host/operation.rs:48`) refuses every
   operation with `HostError::NotAttached` *before* the registry step, and
   the page pass runs nowhere. The refusal is up iff the host was restored
   and either (a) its save carried a digest (v2: a definition governs it) or
   (b) its world holds page state — `Host::quest_count() > 0`
   (`host.rs:1260-1262`), or non-empty continuations/dialogues — so page
   state is never advanced with pages unbound (15.2, "no silent drop"; this
   is F0x's guard promoted into the host). A host built by `Host::new` or
   `Host::from_history` with no save is never refused (the 349 call sites and
   every `Host::new` test are untouched).
5. **The 349 constructor calls stay untouched** because none of
   `Host::new` (`host.rs:1112`), `from_history` (`:1119`), `assemble`
   (`:1130`, private), `restore` (`:1168`, `pub(crate)`), `load_checkpoint`,
   `load_host_file`, `decode_host_save` changes signature, and `start` and
   `attach` are new names that no old call site uses. `assemble` gains two
   private fields (`definition_digest`, `attached`, plus F0l-c's registry
   input) — a private change. The only signature change in the row is
   `Host::drive_ai` (F0l-e).
6. **AT30.** `Host::start` reads `definition.entry().area`
   (`definition.rs:154-156`); two definitions differing only in `entry`
   therefore start in different areas and with different spawn transforms.

### Tests

- `start_places_the_seat_plan_at_the_entry_spawn` — a definition whose seat
  plan names two placements: after `start`, both placements are live in
  `entry.area` at `entry.spawn`'s transform, and `authority_hash` equals a
  hand-built host with the same placement sequence.
- `start_runs_the_attach_install` — after `start`, `attached()` is true,
  `event_pages_bound()` is true when the definition has pages, `nav_revision()`
  is `Some`, and `settings()` is the chosen preset.
- `start_with_several_start_encounters_takes_the_first` — a fixture with two
  `engage`-less entry-area encounters starts only the first in document
  order.
- `start_leaves_engage_encounters_unstarted` — a fixture whose only entry
  encounter has `engage` starts no encounter at `start` (the demo/adventure
  opening change, pinned here as the H-golden listing).
- `attach_binds_pages_bounds_nav_preset` — a fresh host, `attach`, then each
  binding is present and the preset is re-applied.
- `attach_is_idempotent` — two `attach`s of one definition leave
  `authority_hash` equal to one `attach`.
- `attach_refuses_a_foreign_digest_and_changes_nothing` — (also in F0l-b)
  the host's `authority_hash`, settings and `attached()` are unchanged after
  the refusal.
- `attach_accepts_an_edited_locale_file` — the same authoritative documents
  plus a changed locale file (excluded from the digest,
  `crates/crpg-game/src/digest.rs:17-42`) attach successfully (AT15).
- `attach_refuses_an_edited_authoritative_document` — one changed byte in an
  authoritative document is `DigestMismatch` (AT15).
- `restore_without_attach_refuses_the_first_operation` — save from a started
  host, `load_host_file`, first `enter_operation` is
  `HostError::NotAttached`; after `attach` the same operation succeeds and
  the continued run's `authority_hash` equals an uninterrupted run's (AT15).
- `restore_with_page_state_refuses_operations` — a v1 save whose world holds
  one quest entry refuses its first operation until `attach`.
- `restore_of_a_v1_save_without_page_state_needs_no_attach` — the old
  behaviour for legacy saves (no `Host::new` test changes).
- `a_save_with_no_digest_attaches_and_is_stamped` — (F0l-b's stamping test,
  asserted here through `attach`) (AT15).
- `attach_failure_leaves_the_host_byte_identical` — for each of the five
  check faults, `authority_hash` before and after are equal.
- `start_refuses_a_seat_naming_an_item` — `StartError::SeatNotCreature`.
- `start_refuses_a_definition_without_entry_bounds` —
  `StartError::MissingAreaBounds`.
- `two_entries_start_in_different_areas` — (AT30) two compiles of one fixture
  differing only in `entry` start with `world().area()` equal to each
  entry's area.
- `check_order_is_pinned` — a definition that fails digest *and* bounds *and*
  interpreter reports the digest fault; bounds+interpreter reports bounds;
  and so on down the five checks.

### Owns

`crates/crpg-server/src/host.rs` (the two new public entry points, the two
private fields), `src/host/pages.rs` (the attach-time bind helper),
`src/host/movement.rs` (the pre-baked install), `src/host/pacing.rs` (the
preset application helper), `src/checkpoint.rs` (nothing public: only the
restore path hands the loaded digest back through `LoadedSave`), the new
`src/host/tests/g25_bootstrap.rs` group file, and the
`crates/crpg-server/Cargo.toml` `crpg-game` edge.

## F0l-b — the digest save header form

### Interface

Signature block above. One new enum variant is not added: a digest-length or
structure fault stays `SaveError::Malformed` (`save.rs:117`). The header
layout, by version (module docs `crates/crpg-server/src/save.rs:7-15` are
extended, not rewritten for v1):

```text
v1 (unchanged, still read; written only when no digest is attached):
  0  4  save_version = 1 (u32 LE)                  (frozen prefix, save.rs:17-18)
  4  16 campaign_id (Ulid, big-endian u128)
  20 1  cv_len (1..=64)
  21 cv_len campaign_version (version-alphabet ASCII)
  21+cv_len     1  ev_len (1..=64)
  22+cv_len     ev_len engine_version
  22+cv_len+ev_len  checkpoint (verbatim)

v2 (new; written whenever the host carries a definition digest):
  0  4  save_version = 2
  4  16 campaign_id (unchanged offset)
  20 1  cv_len (1..=64)
  21 cv_len campaign_version
  21+cv_len     32 definition digest (crpg_game::Digest raw bytes,
                 crates/crpg-data/src/types.rs:74-82)
  53+cv_len     1  ev_len (1..=64)
  54+cv_len     ev_len engine_version
  54+cv_len+ev_len checkpoint (verbatim)
```

Offsets 0..21 are identical in both forms; the digest is a fixed 32-byte field
with no length byte (`Digest` is `[u8; 32]`), placed before the engine version
so `ev_len` keeps its role as the last length byte before the checkpoint.
`HOST_SAVE_FIXED_BYTES` is 22 (v1) and 54 (v2); the header ceiling is 150
(v1) and 182 (v2), each `FIXED + 2 * MAX_VERSION_TEXT_BYTES`
(`save.rs:49-51`).

### Behaviour

1. **Write.** `save_host_file(path, host, identity)` (`save.rs:272-284`) writes
   the v2 form iff `host.definition_digest()` is `Some`, i.e. after a
   successful `attach`/`start`, and the digest written is the *attaching
   definition's* digest. Otherwise it writes today's v1 bytes byte for byte
   (the `payload_layout_matches_hand_built_bytes` pin,
   `crates/crpg-server/tests/host_save.rs:758-779`, keeps passing on
   `encode_host_save`, which is unchanged).
2. **Read.** `decode_host_save` (`save.rs:196-269`) keeps its "frozen prefix"
   rule: `payload[0..4]` is read first and versions other than 1 or 2 are
   refused `UnsupportedVersion { version }` (`save.rs:213-220`) *before* any
   layout assumption. Version 1 parses exactly as today and yields
   `LoadedSave.digest == None`. Version 2 parses the digest field and yields
   `Some(digest)`; every structural check keeps its order and text (caps,
   `cv_len`/`ev_len` ranges, alphabet, identity mismatches, then
   `load_checkpoint`).
3. **Mismatch.** The header carries no check of its own; `Host::attach`
   refuses a definition whose `identity().digest` differs from the saved one
   (`AttachError::DigestMismatch { saved, found }`, R1 F2). A load never
   refuses on the digest: loading is identity-only, as today
   (`save.rs:255-258`).
4. **Stamping.** A v1 save (no digest) attaches successfully;
   `AttachReport.stamped` is `true`, the host records the definition's digest
   in its never-saved `definition_digest` field, and the next
   `save_host_file` writes the v2 form stamped with it (D86 "A defaults"). A
   v2 save whose digest matches does not stamp (`stamped == false`).
5. **Caps.** The v2 header shares `crpg-persist`'s 16 MiB payload cap exactly
   as today (`save.rs:171-176`), 32 bytes narrower for the checkpoint. No
   checkpoint byte, and no `CHECKPOINT_VERSION`, changes: the digest is a
   header fact and never enters the checkpoint JSON (crate trap, AGENTS
   "Save identity never goes into the checkpoint JSON").

### Tests

Named functions, each with input and expected result (in
`crates/crpg-server/tests/host_save.rs` unless noted):

- `v2_layout_matches_hand_built_bytes` — a hand-built v2 payload (campaign id
  `01..10`, cv `1.2.3-rc.1+b7`, digest `0x11`*32, ev `0.2.0`, checkpoint
  `[9,9]`) equals `encode_host_save_v2` output byte for byte.
- `v1_layout_is_unchanged` — `encode_host_save` output for the same inputs
  equals today's pinned bytes (the existing `:758` case kept verbatim).
- `v2_reads_back_its_digest` — decode of the hand-built v2 payload returns
  `digest == Some(Digest::from_bytes([0x11; 32]))` and loads the checkpoint.
- `v1_reads_with_no_digest` — a v1 payload decodes with `digest == None` and
  an unchanged `engine_version`.
- `versions_outside_two_are_refused_first` — payloads whose first four bytes
  are 0, 3 or `u32::MAX` are `UnsupportedVersion` before any structural
  check (moves `header_refusals`'s `:969-983` case).
- `v2_version_2_cv_len_zero_is_malformed` — a version-2 payload with
  `cv_len == 0` is `Malformed` (was `UnsupportedVersion` when 2 was foreign).
- `v2_truncation_is_malformed` — every strict prefix of the v2 header is
  `Malformed` (the `:957-961` sweep, run on both forms).
- `header_ceiling_moves_with_the_form` — `HOST_SAVE_FIXED_BYTES == 54`,
  `MAX_HOST_SAVE_HEADER_BYTES == 182` (and the v1 pair asserted as 22/150
  through the v1 path).
- `payload_cap_accounts_for_the_digest` — a checkpoint of
  `MAX_PAYLOAD_BYTES − header_len` is accepted and one byte more is
  `TooLarge` (`:917-946`, run for both forms).
- `attach_refuses_a_foreign_digest` — save with digest A, definition with
  digest B: `attach` is `DigestMismatch { saved: A, found: B }`, the host is
  unchanged (`authority_hash` equal before and after).
- `attach_stamps_a_digest_free_save` — a v1 save attaches
  (`AttachReport.stamped == true`), and the next `save_host_file` output
  decodes as v2 with the definition's digest.
- `save_identity_and_error_texts_stay_pinned` — the existing
  `identity_validation`, `identity_refusals`, `envelope_refusals_pass_through`,
  `checkpoint_refusals_pass_through` and `error_display_strings_are_pinned`
  run unchanged, with one new pinned text for `AttachError::DigestMismatch`
  in the host test file.

### Owns

`crates/crpg-server/src/save.rs` (layout, writer, reader, constants) and the
`host_save` suite. It owns no `crpg-persist`, `crpg-game` or `crpg-data`
change: `Digest` is named through `crpg_game`'s re-export
(`crates/crpg-game/src/lib.rs:18-21`), so `crpg-server` keeps no direct
`crpg-data` edge (`crates/crpg-server/AGENTS.md` "Allowed dependencies").

## F0l-c — the operation registry at `attach`

### Interface

No new public type: `OperationRegistry`, `HandlerBinding` and `RegistryError`
are `crpg-sim`'s (`crates/crpg-sim/src/operation/registry.rs:33-51, 240-270`).
The host's inputs are `AttachOptions.handlers` / `StartOptions.handlers`
(F13's extension API will fill them; empty today). The bundle id is a private
host constant `HOST_BUNDLE_ID: Ulid = Ulid::from_u128(1)` — "a bundle id of
its choosing" (`tasks/T194.md:910-916`); `OperationRegistry::builtins()`
uses `Ulid::from_u128(0)` (`registry.rs:164-165`), so the host's game bundle
is distinct from the built-ins-only one and the registry's `identity()`
changes when a definition binds (it is never saved or hashed — T195
Reading 10, `tasks/T195.md:128-132`).

### Behaviour

1. **Build.** At `attach` (and inside `start`), the host builds
   `OperationRegistry::new(HOST_BUNDLE_ID, definition.operations().declared_signatures(),
   bindings)` (`crates/crpg-game/src/operations.rs:106-112` returns the
   declared signatures ascending by id). `bindings` is `options.handlers`
   plus, for every declared id no handler serves, one **fail-closed stub**
   `HandlerBinding` whose `precondition` always refuses
   `HandlerRefusal::Rule("operation.unbound")` and whose `changes` is empty.
2. **A declared operation with no handler** therefore never refuses host
   construction (which is what `OperationRegistry::new` would do with
   `SignatureWithoutHandler`, `registry.rs:138-146`) and never executes: any
   call is refused at step 4 with the stub's typed text, journaled as a
   refused operation, changing nothing. This is A3.8's "the host adds only
   handler binding, which fails closed" (`:1274`) read literally. When F13's
   registration API lands, a real handler replaces the stub in the same
   build; a stub survives only when no handler is registered for that id.
   `HandlerWithoutSignature` is unreachable (bindings are built from the
   declared set), and duplicates are impossible (one binding per id).
3. **`TooManyOperations`** (`registry.rs:100-106`) surfaces as
   `AttachError::Registry(RegistryError::TooManyOperations)` at `attach`,
   before any install. **`compile` does not gain the same check in this
   crate** (F0l owns `crpg-server`; `crpg-game` is another crate cell). A
   manager-edit row below asks for the `crpg-game` pre-check so the fault
   surfaces at compile; until it lands, `attach` is the first refusal and
   `crpgc validate` is not.
4. **Install.** The registry replaces `assemble`'s `OperationRegistry::builtins()`
   (`host.rs:1134`) exactly once per definition bind. T195's trap "the
   registry is built in `assemble` and never replaced" (T195b,
   `crates/crpg-server/AGENTS.md`) is amended with a dated note, not
   contradicted silently: it stays true that there is no setter, that the
   registry is never saved, hashed or checkpointed, and that a host built by
   the plain constructors keeps the built-ins-only registry (so every one of
   the 349 call sites sees the registry it sees today). "Built at start,
   never changed" (A1.2) means: built when the definition binds, never
   changed afterwards; `start`'s bind is the constructor T195 asks for
   ("F0l builds the game's registry and adds the constructor that takes it",
   `tasks/T195.md:130-131`), realised as `StartOptions.handlers` plus the
   private build.
5. **Combat and travel built-ins keep winning.** `builtin_table()` rows come
   first in the store (`registry.rs:147-153`), so `crpg.*` engine namespaces
   stay refused to the game (`EngineNamespace`, `registry.rs:117-124`) and
   every pin that counts built-ins (`the_table_is_ascending_and_complete`
   and the registry contract tests in `crpg-sim`) is untouched.

### Tests

- `attach_builds_the_registry_from_declared_signatures` — a definition with
  two declared operations: after `attach`, `enter_operation` for each reaches
  step 4 (a handler refusal from the stub), not the unknown-id path.
- `a_declared_operation_without_a_handler_is_refused_closed` — the stub's
  refusal text is `operation.unbound`, the host is byte-identical after the
  call, and the operation journals no `Operation` event (a refusal at step 4
  mutates nothing).
- `a_registered_handler_wins_over_the_stub` — `AttachOptions.handlers` with
  one real handler for one of the two ids: that id runs, the other stays
  stubbed.
- `too_many_operations_surfaces_at_attach` — a definition whose declared
  signatures exceed `MAX_ACTION_SIGNATURES − builtins` is
  `AttachError::Registry(TooManyOperations)` and leaves the host unchanged.
- `the_plain_constructors_keep_the_builtins_registry` — `Host::new` then
  `enter_operation` of a declared id is refused exactly as today (unknown to
  the built-ins registry); no existing g-series or integration test moves.
- `the_bundle_id_is_pinned` — the registry's `identity()` of an attached host
  equals `ActionBundleIdentity` for `Ulid::from_u128(1)` and the declared
  signatures in ascending id order (so a later bundle change is a visible
  pin move).
- `attach_twice_rebuilds_an_identical_registry` — two attaches produce equal
  `identity()`s and equal refusals.
- `the_stub_declares_no_store` — a stubbed operation that a future handler
  would stage cannot pass step 6: the stub stages nothing and refuses at
  step 4 first (pinned precedence).

### Owns

`src/host/operation.rs` (the build and the stub), `src/host.rs` (the
registry field's one replacement site) and the new unit-test group
`src/host/tests/g26_registry.rs`. It owns no `crpg-sim` change: `RegistryError`
variants and `OperationRegistry::new`'s precedence are used as they are.

## F0l-d — grants from the seat plan

### Interface

```rust
// src/host/grants.rs (public; one derivation used by both hostings)
pub struct SeatGrants {
    pub control: ControlGrant,        // host.rs:171-174
    pub disclosure: DisclosureGrants,  // host.rs:205-221
    pub facts: FactGrants,            // host.rs:260-269
}
impl Host {
    pub fn seat_grants(&self, slot: &str) -> Result<SeatGrants, HostError>;
    pub fn ai_grants(&self) -> SeatGrants;
    pub fn seat_slots(&self) -> &[String]; // seat ids, document order
}
```

No new `bind_*` method: the adapters keep calling `bind_v4_peer` /
`bind_snapshot_peer` / `bind_peer` (`host/bindings.rs:31-250`) with the
derived values, so every session, fence, retry-cache and delivery rule is
untouched.

### Behaviour

1. **Seat to placement to runtime id.** `GameDefinition::seats()`
   (`crates/crpg-game/src/seats.rs:24-27, 102-107`) gives `Seat { slot,
   controls: Vec<Ulid> }` — placement ids, in authored order. `Host::start`
   places the members and keeps the placement → `EntityId` map (never saved
   beyond what the creature records already carry: a record's placement is
   its own key, `crates/crpg-game/src/placed.rs:63-64`). `seat_grants(slot)`
   maps the slot's placements, **in the seat's authored order**, to live
   entity ids: `ControlGrant { actors }` with that exact order (order is
   pinned because `plan_map`/`normalize_control` (`host/grants.rs:35-115`)
   derive each session's entity map from it).
2. **Disclosure and fact grants.** For each slot the disclosure grant is
   today's embedded grant set for the bound entities
   (`crates/crpg-godot/src/core/authority.rs:647-675`: every bound entity
   present/health/spawn/despawn/died/action_actor/action_target/
   action_outcome/action_damage/turn_start true) extended with the encounter
   id the seat's encounter uses; the fact grant is the pools-only own-pools
   grant over the slot's own actors (the `own_pools` shape,
   `crates/crpg-godot/src/core/mod.rs:772-790`) in multiplayer, and the same
   in single-player (the definition decides the seats; the preset decides
   pause rights and settings only). `ai_grants()` is the same derivation over
   "every live combatant no seat claims" (non-seat participants of the
   running encounter, and the members of seats with no bound client), so
   **single-player and dedicated run one code path**: the sole seat is the
   player's, everything else is the AI session's, exactly today's
   `player_actors`/`npc_actors` split (`mod.rs:1022-1030`) but keyed by the
   seat plan instead of display text.
3. **Client counts.** *Too few clients*: a seat with no bound client keeps
   its grants unclaimed; its creatures fall into `ai_grants()` at drive time
   and the AI session controls them. *Too many clients*: the invitations file
   names one slot per credential and its validation refuses a duplicate slot
   (typed `invitation slot {slot} named twice`) and a `slot` no seat plan
   declares (`invitation slot {slot} is not a seat`); a client without a
   valid invitation is refused by the existing authentication path
   (`crates/crpg-server/src/quic.rs:1523-1548`) before any bind. A seat is
   never shared by two live sessions (the host's per-session map and
   `MAX_PEERS` bound already enforce one binding per handle).
4. **Reconnect.** The seat is a property of the invitation record, not of a
   connection: a reconnecting credential rebinds through the existing
   resume/grace path (`Host::{issue_resume_ticket, begin_grace, resume_peer}`
   crate surface) with the same `slot`, so it re-derives the same
   `SeatGrants`. A seat's grants are derived fresh at each bind from the live
   map, so a member that died while the client was away is simply absent
   from `actors` (grants name what is live; `normalize_control` already
   validates that).
5. **No runtime id files.** The invitation entry's `control: Vec<EntityId>`
   and the whole `grants`/`facts` blocks are removed from the file
   (`crates/crpg-server/src/main.rs:214-226, 292-425`); an entry is
   `{ "credential": <64 hex>, "slot": <slot id> }` plus the optional
   `"rights"` (pause rights, kept an operator choice; default: full pause
   rights for the single seat in `HostPreset::SinglePlayer`, none in
   multiplayer). The AI file is removed entirely (its `sides` and its
   `controlled` are both derived now), so **no host reads a runtime `EntityId`
   file** (AT23's last clause; R1 F3).

### Tests

- `two_seat_plans_give_two_grant_sets` — one campaign, two `players` lists:
  `seat_grants` differs in `control.actors` per slot and the union of the
  two runs equals the same entity set (AT23).
- `no_players_gives_todays_grants` — a campaign with no `players` and one
  entry-area start encounter: the implicit slot (`IMPLICIT_SLOT`,
  `crates/crpg-game/src/seats.rs:11`) controls the first participant's side
  (or the same no-faction prefab), and `ai_grants()` covers the other side —
  equal to the `BridgePresentation`/godot split pinned in
  `crates/crpg-testkit/tests/game_definition.rs:345-395` (AT23).
- `no_players_with_an_engage_only_entry_area_keeps_todays_grants` — the
  demo/adventure shape (the seat encounter is the first entry-area encounter
  in document order, A3.5 NEW-3) (AT23).
- `missing_seat_plan_surfaces_with_its_code` — a campaign whose entry area has
  no encounter and no `players`: `compile` refuses it as `missing_seat_plan`
  at `/players` (`crates/crpg-data/src/runnable.rs:465-475`), the binary's
  `campaign` stage reports that same code, and `Host::start`'s defensive
  repeat is `StartError::MissingSeatPlan` for any definition built without
  the runnable pass (AT23).
- `the_same_campaign_with_players_validates_and_grants` — the same campaign
  plus a `players` list grants from it (AT23).
- `no_host_reads_a_runtime_id_file` — a source test (in
  `tests/server_binary.rs` or `run_source_rules.rs`) asserting `main.rs`
  parses no `EntityId` from any file and no `sides`/`controlled` AI file
  remains (AT23).
- `seat_order_is_authored_order` — a slot with three placements: `actors` is
  in the seat's order, not sorted.
- `unclaimed_seats_fall_to_the_ai` — two seats, one client: `ai_grants()`
  covers the second seat's creatures at drive time.
- `a_reconnect_rebinds_the_same_seat` — bind, drop (grace), resume with the
  same credential: the rebound session's grants equal the first's.
- `duplicate_and_unknown_slots_are_refused` — the invitations-file
  validation cases, with their exact texts.
- `single_player_and_dedicated_share_the_derivation` — the same definition
  driven through `LocalHost` and through `QuicHosting` produce equal
  `SeatGrants` bytes for each slot (the AT24/AT16 precondition).

### Owns

`src/host/grants.rs` (the derivation), `src/host/bindings.rs` (nothing
public: only the seat-map bookkeeping), `src/main.rs` (the invitation and AI
file shapes), `src/quic.rs` (the invitation record carries `slot` instead of
`control`/`grants`), and the new unit-test group
`src/host/tests/g27_seats.rs`.

## F0l-e — the one AI driver in `crpg-server` (S: tick order)

### Interface

```rust
// src/host/ai.rs (beside drive_ai, which names crpg_ai today)
pub struct AiDriver { /* actors, AiPacer, gate state */ }
impl AiDriver {
    pub fn new(actors: Vec<EntityId>) -> Self;
    pub fn run(&mut self, host: &mut Host, now_ms: u64) -> Result<(), HostError>;
    pub fn into_hook(self) -> AiHook;   // run.rs:238's existing hook type
}
// Host::drive_ai loses its `sides` parameter (public signature change):
pub fn drive_ai(&mut self, actors: &[EntityId], budget: AiBudget)
    -> Result<AiReport, HostError>;
```

`AiPacer` (`crpg-godot/src/core/authority/v4.rs:124-150`) and `ServerAiHook`
(`v4.rs:182-239`) are *added* here as `AiDriver`'s internals; the
`crpg-godot` copies stay until F0m-1 deletes them and installs this one
(one task = one crate; `crpg-godot` is not in F0l's cell).

### Behaviour

1. **Where it lives and who calls it.** `crpg-server/src/host/ai.rs`. Both
   hostings install it with `set_ai(driver.into_hook())` — `LocalHost::set_ai`
   (`run.rs:397`) for the embedded and `QuicHosting::set_ai` (`run.rs:898`)
   for the dedicated (the dedicated's `QuicAiHook` wrapper
   (`main.rs:821-827`) becomes `AiDriver::run` through
   `QuicHost::drive_ai`'s pass-through (`quic.rs:2734-2748`), or the driver
   is installed directly on `QuicHosting`; either way one implementation).
   `HostLoop::run_cycle` runs the hook once per cycle **after `intake` and
   before `advance`** (`run.rs:186-190`) — this position is unchanged and is
   now contractually pinned (this is why the part is S-set: the tick/cycle
   order is serialized territory).
2. **Sides from the world.** `Host::drive_ai` derives sides internally with
   `crpg_ai::Sides::of_encounter(self.history.world())` (T183 Reading 11,
   `tasks/T183.md:167-172`) instead of taking a caller-built table. The
   godot `ai_sides` display-string table (`v4.rs:155-170`) and the operator
   AI file's `sides` (`main.rs:338-356, 739-753`) are retired (godot's copy
   by F0m-1, the file by F0l-d). `actors` stay the caller's fact (T141a trap
   stands): the driver's actor list is `ai_grants()`'s union (F0l-d), which
   is grant bookkeeping, not AI policy, and is read at construction.
3. **Pacing.** One `AiPacer` with today's rule (`AI_STEP_DELAY_MS = 600`,
   `v4.rs:120-149`): arm one step ahead when it is the AI's turn, fire once
   at `now_ms >= due`, disarm otherwise. The dedicated hosting gains the
   pacer it lacks today (`main.rs:821-827` has none), which is exactly the
   gap AT24 closes: "the embedded and the dedicated hosting pace one real-time
   AI turn identically under one manual clock". The gate is unchanged:
   `!host.legal_intents(..)?.is_empty() || host.ai_due(&actors)`
   (`v4.rs:225-231`), expressed over the host's own reads
   (`awaiting_orders`, `host/ops.rs:125-160`).
4. **Delivery and captures.** The driver holds the AI session's `PeerHandle`
   (the session bound from `ai_grants()`, F0l-d) and drains and acknowledges
   its delivery exactly as `ServerAiHook::run` does today
   (`v4.rs:217-233`: `take_delivery_entries(npc)`, acknowledge the last),
   so the capture ledger keeps retiring and the 4,096-record admission cap
   (crate trap) is not hit by the AI's own operations.
5. **One turn-based step per call** (`drive_ai`'s existing rule,
   `host/ai.rs:180-232`) is unchanged: the pacer decides the *when*, the
   driver decides at most one turn-based step per run.

### Tests

- `both_hostings_pace_one_real_time_turn_identically` — one manual clock,
  one fixture encounter, `LocalHost` and `QuicHosting` each with an
  `AiDriver`: the sequences of AI decision `now_ms` values are equal
  (AT24 server half).
- `a_restored_attached_host_keeps_its_preset` — save, restore, `attach` with
  `HostPreset::SinglePlayer`: `settings() == HostSettings::single_player()`
  (AT24 server half; the existing pins `host_pause.rs:551,606` move only in
  the new test's favour — see "tests that must change").
- `drive_ai_derives_sides_from_the_world` — an encounter with two factions
  and one hostile relation: `drive_ai` decides only across the hostile pair;
  the same fixture with a peace relation decides nothing (`Sides::of_encounter`
  + `Hostility` path).
- `the_pacer_fires_once_per_interval` — manual clock steps of 599 ms and
  600 ms: exactly one drive at the boundary, none below it.
- `the_gate_ignores_a_turn_that_is_not_the_ais` — the AI's turn false:
  no drive regardless of `ai_due`.
- `the_driver_acks_its_own_delivery` — after N AI actions, the AI session's
  captures are acknowledged and `executions()` moved N times.
- `the_ai_file_is_gone` — the binary refuses an `ai` key with its typed
  config text and the `sides`/`controlled` shapes appear nowhere in
  `main.rs`.
- `drive_ai_error_is_the_loop_error` — (kept from
  `run_dedicated.rs:748 fa_8`) the hook's error is the loop error, on the new
  signature.

### Owns

`src/host/ai.rs` (driver + pacer), `src/run.rs` (no change to the cycle; the
hook types stay), `src/main.rs` (the AI file goes), and the new test files
`tests/host_ai_driver.rs` plus the `run_dedicated.rs` updates named below.

## F0l-f — the dedicated binary on a campaign directory

### Interface

**Arguments** (unchanged forms): `crpg-server --config <path>`, `--help`,
`--version`; `--unbound-pages` is **removed**; any other argument is the
existing usage error (exit 2). `USAGE` (`main.rs:49-50`) becomes
`Usage: crpg-server --config <path>\n       crpg-server --help | --version\n`.

**Configuration** (`Config`, `main.rs:174-200`, `deny_unknown_fields` kept):

| Key | Before | After |
|---|---|---|
| `listen`, `certificate`, `private_key`, `invitations`, `save`, `log_file`, `movement` | as today | unchanged |
| `campaign_id`, `campaign_version` | required (`:187-190`) | **removed** — the compiled definition's `GameIdentity` (`definition.rs:20-27`) is the identity; the save keeps refusing mismatches (`SaveError::CampaignMismatch`, `save.rs:255`) |
| `area` | optional bounds (`:192, 202-210`) | **removed** — `attach` binds `area_bounds` from the definition |
| `ai` | optional AI file (`:194`) | **removed** (F0l-d/e) |
| `campaign` | — | **new, required**: the campaign directory path |
| `mode` | — | **new, required**: `"start"` or `"load"` |

`serve` is **lifted into the library** (the row's words): the stage machine
of `main.rs:644-869` moves to `crpg-server/src/serve.rs` as
`pub fn serve(config: Config, running: ...) -> Result<(), ServeError>` (or a
`DedicatedConfig` equivalent), and `src/main.rs` becomes the thin OS adapter
it already claims to be (`crpg-server/AGENTS.md`: "a wiring shell: no host
policy lives there"), keeping only `parse_args`, the config read, the
`ctrlc` handler, `finish`, `die` and `process::exit`. The library gains no
clock, no thread and no socket beyond what `quic.rs`/`runner.rs` already own
(crate invariant 7).

### Behaviour

1. **Walking the campaign directory (A3.1's limits).** `serve` walks
   `config.campaign` with `crpg_persist::walk_campaign` /
   `walk_campaign_with_paths` (`crates/crpg-persist/src/walk.rs:396-426`)
   and `RealFs`, classifying with the classifier `crpg-game` re-exports
   (`campaign_document_path`, `crates/crpg-game/src/lib.rs:18-21`), with
   `WalkLimits` copied field for field from `CAMPAIGN_LIMITS`
   (`crates/crpg-data/src/loader.rs:22-27`: 16 MiB/file, 65,536 entries,
   128 deep, 256 MiB total — the fact pack §6 note that `WalkLimits` and
   `CampaignLimits` have no conversion is respected by one named copy in
   `serve.rs`, pinned by a test against the four constants). A walk fault is
   the typed `WalkError` (its `Display`), reported at the `campaign` stage.
   The bytes go to `crpg_game::compile(files, ENGINE_VERSION)`
   (`compile.rs:85-88`); `compile`'s `Invalid` diagnostics are reported with
   their codes and positions, so **AT12c** holds by construction: host
   start refuses the AT12a campaigns (`unsupported_trigger`,
   `unsupported_node`, `unknown_action`, `missing_subject`,
   `mixed_area_encounter`) and the AT12b campaigns (unknown operation id, a
   page setting a `Graph` variable) with the same codes `crpg_data::validate`
   and `crpgc validate` report (`compile.rs:100-118` runs both validators;
   the codes travel unchanged in `CompileError::Invalid(Vec<Diagnostic>)`).
2. **Modes.** `mode: "start"` calls `Host::start`; if the `save` file exists
   the start is refused (`crpg-server: error save: a save already exists at
   {path}; use mode load`, exit 1) so an operator never clobbers a run.
   `mode: "load"` calls `load_host_file` (the identity is checked against the
   compiled definition's by the existing `CampaignMismatch` /
   `CampaignVersionMismatch` refusals) and then `Host::attach` with
   `AttachSaved` from the load; no save file is
   `crpg-server: error load: no save at {path}`, exit 1. The sidecar
   (`spend_incarnation`, `main.rs:610-636`) keeps its order — written before
   the load (crate trap), and, new, **not** spent when `mode: "start"` finds
   a save or `mode: "load"` finds none (the cheap checks run first, as the
   trap already requires).
3. **F0x removal.** The `pages` stage (`main.rs:767-776`), the
   `--unbound-pages` flag (`:94-99`) and the `pages=unbound` start-line token
   (`:863`) are deleted, as `crpg-server/AGENTS.md:44-50` and
   `docs/architecture/crpg-server.md:1447-1458` already announce. Their
   protection is not weakened but promoted: the not-attached refusal (F0l-a)
   covers every page state, not just quests, and the binary always attaches
   (step 2), so no page state is ever dropped — 15.2 "no silent drop" holds
   *more* strongly than the stopgap did (which saw only `World::quests()`,
   AGENTS: "waiting continuations and open dialogues are not counted").
   `Host::quest_count` (`host.rs:1260-1262`) stays (F0l-a's mark uses it).
4. **Start line and error text.** The start line becomes
   `crpg-server: start listen={addr} incarnation={incarnation} pin={pin}
   nav=bound ai=on|off pages=bound|none invitations={count}[ movement=on]`
   — `pages=unbound` is replaced by `pages=bound|none` (bound when the
   definition has pages), `nav=bound` is now always `bound` (attach bakes
   it) unless the definition has no bounds for the entry area, which `start`
   refuses. Every other log line (`reject t=...`, `stop reason=... saved=...`,
   `error {stage}: ...`) keeps its exact text (crate binary-surface
   contract). Exit codes keep 0 (clean), 1 (everything else), 2 (usage);
   the `pages` stage's exit-1 path disappears with its stage.
5. **Tests that must change, and why they are not weakened** (each keeps or
   strengthens its assertion):
   - `server_binary.rs:33-34 USAGE`, `:395 help_and_version` — text change
     only: the flag is gone from the usage line; `--help`/`--version`
     semantics unchanged.
   - `server_binary.rs:427-467 usage_errors` — the `--unbound-pages` cases
     become "unknown argument" cases with the same exit 2 (the flag no
     longer exists; the duplicate-flag cases move to another repeated flag,
     e.g. `--config`).
   - `server_binary.rs:488-569 quest_progress_refuses_the_start` — replaced
     by `quest_progress_needs_attach` in the library (F0l-a's
     `restore_with_page_state_refuses_operations`): the *stronger* claim —
     the server still cannot silently drop quest state, and now it can also
     serve it after `attach`, which the old guard could not.
   - `server_binary.rs:572-620 no_quest_progress_starts_with_pages_unbound` /
     `unbound_pages_flag_starts_and_keeps_the_quests` — replaced by
     `start_line_reports_pages_bound` and `load_after_start_keeps_the_quests`:
     the quests survive because pages now run, not because the operator
     waved a flag.
   - `server_binary.rs:365-370` and the start-line pins at
     `server_binary_movement.rs:323`, `dedicated_smoke.rs:185,765` — token
     change `pages=unbound` → `pages=bound|none`, same structure and
     position.
   - `server_binary.rs:137-189` (config cases), `dedicated_smoke.rs:383-434,
     626, 1115`, `run_dedicated.rs:68-438` — the config fixtures gain
     `campaign`/`mode` and drop `campaign_id`/`campaign_version`/`area`/`ai`;
     each still proves its original claim (save loads, quit saves, embedded
     save runs dedicated) on the real binary.
   - `host_script_state.rs:281-344 quest_count_counts_quest_entries` —
     unchanged (the mark uses `quest_count`).
   - `host_pause.rs:551,606` (restored hosts are `multiplayer()`) — unchanged
     for hosts that do not `attach`; the attached single-player case is F0l-e's
     new test.
   - `run_dedicated.rs:627 fa_3 / :716 fa_7 / :748 fa_8 / :771 fa_9` — move to
     the `AiDriver` with identical assertions (budget pass-through, one hook
     run per step, hook error is the loop error, `set_ai(None)` clears).
   - `host_ai.rs`, `host_ai_contract.rs` — mechanical: `drive_ai` gains no
     `sides` parameter; every behavioural assertion stands.

### Tests

- `start_mode_compiles_the_campaign_directory` — a directory holding the
  fixture campaign starts, and the start line reports `pages=bound`.
- `at12a_campaigns_are_refused_with_their_codes` — five fixtures, one per
  AT12a fault: exit 1 and the error text names the same code and position
  `crpgc validate` prints (AT12c).
- `at12b_campaigns_are_refused_with_their_codes` — the two AT12b fixtures
  (AT12c).
- `start_refuses_an_existing_save` / `load_refuses_a_missing_save` — the two
  typed errors with their texts.
- `load_attaches_and_keeps_the_quests` — start, play a quest step, quit;
  `mode: load` serves and the quest state survives (replaces the F0x tests).
- `walk_limits_are_the_campaign_limits` — the four `CAMPAIGN_LIMITS` numbers
  equal the `WalkLimits` the walker uses; an over-deep tree is refused with
  `WalkError`'s `Depth` text at the `campaign` stage.
- `the_sidecar_is_not_spent_on_a_refused_mode` — a refused `start` (save
  exists) and a refused `load` (no save) leave `<save>.incarnation` untouched.
- `unknown_arguments_and_usage_exit_two` — the removed flag and friends.
- `serve_is_callable_without_the_binary` — a test in `tests/` calling
  `crpg_server::serve`'s library entry on an in-process config (the lift's
  proof).

### Owns

`src/serve.rs` (new; the stage machine), `src/main.rs` (thin adapter),
`src/save.rs`/`src/checkpoint.rs` (call sites only), `tests/server_binary*.rs`,
`tests/dedicated_smoke.rs`, `tests/run_dedicated.rs`, and the
`crpg-server/AGENTS.md` + `docs/architecture/crpg-server.md` surface
updates (with dated entries).

## F0l-g — `game_parity`, server half

### Interface

One new test file `crates/crpg-server/tests/game_parity.rs` plus its fixture
campaign `crates/crpg-server/tests/fixtures/game_parity/` (one campaign with
a death page, a quest and two factions — A3.9 `:1288-1289` — compiled in the
test with `crpg_game::compile` from the checked-in files; no walker needed).
No production interface: the test drives `Host::start`, `LocalHost`,
`QuicHosting` over loopback (`crpg_net_quic` test rig
`tests/support/quic_host_rig.rs`), and `runner`'s manual clock.

### Behaviour

1. **What it compares.** Host E (`LocalHost`) and host D (`QuicHosting`
   over loopback), each built through `Host::start` on the same compiled
   definition, the same injected manual clock, the same seat plan and the
   same scripted command sequence, end with equal
   - `Host::authority_hash` (`host.rs:1220-1222`, `history_hash` — never
     changed in this row),
   - quest state (`Host::quest_state` reads), and
   - kept page runs (the `PageRun` records both hosts report, in order,
     `host.rs` `take_page_runs`).
2. **The three controls must fail** (each is a negative test asserting the
   parity harness detects the divergence):
   - D restored **without** `attach` diverges (its first operation is
     `NotAttached`, so the runs cannot match);
   - D driven with **a different AI pacer in real time** diverges (the
     command timestamps and hence the journal differ);
   - **a changed faction relation** (the fixture's two-faction table edited
     in one definition) diverges (the hostility table enters
     `spec_tables()`, `placed.rs:198`, and changes the AI's targets and the
     fight's liveness).
3. **Where the server half lives**: this file, in `crpg-server`, because both
   hostings and the driver are `crpg-server` types and the row's crate cell
   is `crpg-server`. The `crpg-godot` half (open the embedding with the
   manual clock and compare its hash with a stored per-target golden,
   H-golden) is F0m-1's; the golden it stores is not created here
   (ADR-0012: per-target goldens, never compared across targets).
4. **Determinism.** The parity run compares inside one process on one target
   (crate trap: "Never compare save bytes, digests or hashes across
   targets"); no golden file is added in this crate.

### Tests

- `embedded_and_dedicated_end_with_one_hash` — the E/D run; equal
  `authority_hash`, quest state and page-run lists (AT16 server half).
- `control_restore_without_attach_fails_parity` — the first control.
- `control_different_pacer_fails_parity` — the second control (real-time
  mode, one `AiDriver` at 600 ms and one at 300 ms: the hashes differ).
- `control_changed_relation_fails_parity` — the third control.
- `the_fixture_campaign_compiles_with_one_death_page_a_quest_and_two_factions`
  — the fixture's own compile assertions (so the fixture cannot rot).

### Owns

`tests/game_parity.rs`, `tests/fixtures/game_parity/`, and nothing else. It
changes no production code; if it cannot pass, the fault belongs to one of
F0l-a..f and is fixed there.

## Errors

Typed errors, in the order each is checked (first fault wins). Nothing here
adds a variant to `SaveError`, `CheckpointError`, `RegistryError`,
`QuicHostError` or `LoopError`; `HostError` gains exactly one variant.

| Error | Variant / text | Raised by | Order |
|---|---|---|---|
| `SaveError::UnsupportedVersion { version }` | `save.rs:119` (text unchanged) | `decode_host_save` | before any layout read (`save.rs:213-220`) |
| `SaveError::Malformed` | `save.rs:117` | both header forms' structural checks | after the version, before identity |
| `SaveError::{CampaignMismatch, CampaignVersionMismatch}` | `save.rs:255-258` | load | after structure; now fed by the definition's identity |
| `StartError::MissingSeatPlan` | `start: no seat plan (missing_seat_plan)` | `Host::start` | 0 (defensive; `compile` refuses first) |
| `StartError::MissingAreaBounds { area }` | `start: no authored bounds for area {area}` | `Host::start` | 2 |
| `StartError::SeatNotCreature { placement }` | `start: seat placement {placement} is not a creature` | `Host::start` | 3 |
| `AttachError::DigestMismatch { saved, found }` | `attach: save digest {saved} does not match definition digest {found}` | `Host::attach` | 1 (of 5) |
| `AttachError::MissingAreaBounds { area }` | `attach: no authored bounds for area {area}` | `Host::attach` | 2 |
| `AttachError::Interpreter(Vec<PageProblem>)` | `attach: {n} page problems` (each problem's own text) | `Host::attach` | 3 |
| `AttachError::Registry(RegistryError)` | the sim's `Display` verbatim (`registry.rs:276+`) | `Host::attach` | 4 |
| `AttachError::NavBake(BakeError)` | the nav bake's text | `Host::attach` | 5 |
| `HostError::NotAttached` (new) | `host is not attached to a definition` | `enter_operation` | before the registry step |
| binary `campaign` stage | `crpg-server: error campaign: {walk or compile diagnostic, codes and positions verbatim}` | `serve` | before `incarnation`/`load` |
| binary `save` / `load` stages | `crpg-server: error save: a save already exists at {path}; use mode load` / `crpg-server: error load: no save at {path}` | `serve` | before the sidecar spend |

Exit codes: 0 clean (unchanged), 2 usage (unchanged; the removed flag now
falls under `unknown argument {a}`), 1 everything else (unchanged), with the
`pages` stage gone. `StartError::Attach(..)` wraps `AttachError` unchanged so
one text serves both routes.

## What must not change

- **The 349 constructor/load call sites** (fact pack §3) and the signatures of
  `Host::new`, `Host::from_history`, `Host::restore`, `load_checkpoint`,
  `load_host_file`, `decode_host_save`, `encode_host_save`, `save_host_file`,
  `Host::bind_event_pages` (`host.rs:1227-1231`, A3.4 keeps it).
- **`Host::authority_hash` is `history_hash`** (`host.rs:1220-1222`); no
  hash, replay, `state_hash`, `history_hash` or golden file moves. Every
  in-process authority-hash comparison that this row's behaviour touches is
  named in its part's tests (the demo/adventure opening change is the only
  shipped-content change, listed under F0l-a).
- **v1 save bytes.** `encode_host_save` output and every byte of a v1 save is
  unchanged and still read; the digest framing and `CONTENT_DIGEST_TAG`
  (`crates/crpg-game/src/digest.rs:7-11`) are untouched — a digest change
  would invalidate saves.
- **Checkpoint versions** (`checkpoint.rs:54-56`) and the checkpoint JSON:
  the digest is a header fact only (crate trap).
- **The tick/cycle order** (`run.rs:186-190`) and the sim's `run_systems`
  order: F0l-e pins the existing position, it does not move it.
- **Every `crpg-sim`, `crpg-game`, `crpg-data`, `crpg-script`, `crpg-net`
  public item**; no source file outside `crpg-server` is edited. `crpg-contracts`
  and `rust-toolchain.toml` are untouched.
- **No `HashMap`/`HashSet`, no `f32`/`f64`, no `unsafe`, no new external
  dependency, no new dev-dependency**; `#![forbid(unsafe_code)]` stays on both
  crate roots (`deps.py` gates).
- **Existing exit codes and the surviving log lines' text** (`reject t=...`,
  `stop reason=...`, `error {stage}: ...`), the sidecar-before-load trap, and
  `finish` exiting while holding the lock.
- **Weakening a test is forbidden**: every named change in F0l-f keeps or
  strengthens the assertion (above).

## Dependency edges

- `crpg-server` → `crpg-game` (path): one new manifest edge, already asked as
  H-dep in ADR-0039 F-04 (`docs/adr/0039-crpg-range-and-scope.md:1656`) and
  allowed by `tools/lint/deps.py:72` (the `crpg-server` row is `None` minus
  `crpg-godot`/`crpg-edit`). `crpg-server/AGENTS.md` "Allowed dependencies"
  gains it with a dated entry.
- No `crpg-server` → `crpg-data` edge (A3.2): `Digest`, `ActionSignature`,
  `CampaignLimits` are named as types that arrive through `crpg-game`/
  `crpg-sim` APIs, and the walker's classifier and limits come from
  `crpg-game`'s re-exports (`crates/crpg-game/src/lib.rs:18-21`).
- **`Cargo.lock` changes**: yes, exactly once and only in workspace-edge
  metadata (`crpg-server`'s dependency list gains `crpg-game`); no version
  moves, no new package, no checksum change. **No external dependency is
  added** (nothing from crates.io; `ctrlc` and `rustls-pki-types` stay as they
  are).

## Definition of done

Each part: `cargo fmt --all`, `cargo clippy -p crpg-server --all-targets
--locked -- -D warnings`, `cargo test -p crpg-server --locked`, the crate's
named gates (`host_capture`, `host_save`, `host_quic`, `host_quic_move`,
`server_binary`), `cargo build --release --locked -p crpg-server --bin
crpg-server`, `python tools/lint/deps.py`, `python tools/lint/determinism.py`,
`python -m unittest discover -s tools/lint -p "test_*.py"`, `cargo deny check`
(the crate's DoD, `crates/crpg-server/AGENTS.md`), plus root `cargo test
--workspace` at each part boundary. The row is done when AT12c, AT15, AT16
(server half), AT23, AT24 (server half) and AT30 each have at least one test
named above and green, `game_parity`'s three controls fail as specified, F0x's
stage/flag/token are gone from code and docs, `serve` is reachable from the
library, and the AGENTS/architecture surface entries are dated.

## Next consumers (fit only; not designed here)

- **F0m-1 (`crpg-godot` on the definition)** needs: `Host::start`/`attach`
  with `HostPreset::SinglePlayer`; `seat_grants`/`ai_grants` to replace the
  display-text side split (`core/mod.rs:995-1030`); `AiDriver` to replace
  `ServerAiHook`/`NpcHook`/`ai_sides` (`authority/v4.rs:55-239`) and `Walk.gd`;
  `spec_tables()` hostility (already carried, `placed.rs:198`) to replace
  `SpecParts` (`authority.rs:763-830`); the shared walker
  (`crpg-persist::walk_campaign` + `crpg-game`'s classifier/limits) to
  replace its private one (`authority.rs:191-370`); `first_encounter`
  (`authority.rs:691-699`) retired by F0l-a's start rule; and the parity
  golden half (F0l-g's fixture and compare shape).
- **F0m-2 (`crpg-godot` save/load)** needs: `save_host_file`/`load_host_file`
  plus `Host::attach` with `AttachSaved` (the crate has no save path today,
  fact pack §12), and `attach` re-applying `HostPreset::SinglePlayer` after a
  restore (AT24's embedding half).
- **F0f (`Host` holds the `Campaign`)** needs: `start`/`attach` to leave a
  seam for a `Campaign` value beside `HistoryWorld` (F0l-a's placement and
  page passes must not assume a single area forever); `authority_hash` to
  remain composable into `campaign_hash`; the save section's shape for
  unloaded areas (T184's manager edit names F0f's decision) to be built on
  F0l-b's header without another header version; and the operation entry
  (`enter_operation`) to keep routing through one registry so
  `Campaign::apply_operation` replaces the apply step, not the entry.

## Out of scope

Any code, `tasks/` contract or ADR edit made by this draft; `crpg-godot`,
`crpg-cli`, `crpg-data` and `crpg-game` changes (each is its own row, below);
the `crpg-godot` half of `game_parity` and AT24; `crpgc validate`/`play`
(F0n); the host extension API (F13); the campaign save section and
`campaign_hash` (F0f/F0c-2b); protocol v5 (F0g/F0h); any change to a stored
golden or to `crpg-contracts`.

## Manager edits this contract implies (not made here)

- `tasks/BACKLOG.md`: one row `T196` split into T196a–T196g in the part order
  above (F0l-b, F0l-a, F0l-c, F0l-d, F0l-e, F0l-f, F0l-g), e.g.
  `| T196b | next | — | ADR-0039 F0l part a: start/attach core (crpg-server; kind C) |`
  with T196b (the save form) marked **S** and T196e marked **S**.
- **The `/relations` `not_executed` row** (`crates/crpg-data/src/runnable.rs:301-304`,
  owner `F0l`, pinned verbatim at `crates/crpg-data/tests/runnable.rs:948-970,
  1314` and `runnable_contract.rs:1039`): its one-line deletion is a
  `crpg-data` row of its own — one task = one crate, and F0l's cell is
  `crpg-server`. When T196a lands and a host first starts an encounter from
  `GameDefinition::spec_tables()` (relations arrive, `placed.rs:198`), the
  manager schedules that `crpg-data` change exactly as A3.8 describes
  (`docs/adr/0039-crpg-range-and-scope.md:1265-1268`); until it lands the row
  stays and its warning is simply stale.
- **A `crpg-game` row**: `compile` pre-refuses a definition whose declared
  signatures exceed `MAX_ACTION_SIGNATURES − builtins` with a `TooManyOperations`
  diagnostic, so the fault surfaces at compile (T194's question,
  `tasks/T194.md:913-916`); F0l-c covers the gap at `attach` until then.
- **A `crpg-godot` note for F0m-1's contract**: `ServerAiHook`, `AiPacer`,
  `NpcHook` and `ai_sides` (`authority/v4.rs:55-239`) are deleted there when
  F0m-1 installs `crpg-server`'s `AiDriver`; the display-text side rule and
  `first_encounter` go with them. T183's manager edit (F0l takes
  `Sides::of_encounter`; `ai_sides` and the operator `sides` go) is satisfied
  on the server side by F0l-d/e and on the bridge side by F0m-1.
- **ADR-0039 dated notes** (cite drift at this base, fact pack §13):
  `restore` is `host.rs:1168-1187`, `bind_event_pages` is `host.rs:1227-1231`,
  presets are `host.rs:487/498`, the runtime-id-file code is
  `main.rs:214-226, 702-737`; and a note that T195's "registry built in
  `assemble`, never replaced" trap is amended by T196c (built when the
  definition binds; never saved; no setter).
- **`crpg-server/AGENTS.md` and `docs/architecture/crpg-server.md`** surface
  entries for every public addition here, each with a dated entry on the
  commit that lands it (crate rule).

## Decisions for the user

1. **A save format change (yes/no).** The host save header gains a new form
   (version 2) that carries the 32-byte content digest, and this build writes
   it from the moment a host is attached to a definition. Saves written
   before this change (form 1) are still read and are stamped with the digest
   the first time they are saved again; a save whose digest does not match the
   campaign directory is refused at attach, which is what makes "wrong
   content for this save" a typed error instead of a corrupted world.
   **Recommendation: yes** — it is additive (old saves keep working), the
   alternative is silently running a save against edited content.
2. **The dedicated server's configuration changes (yes/no).** `campaign_id`,
   `campaign_version`, `area` and `ai` are removed (all four are now read from
   the campaign directory), and `campaign` (the directory) and `mode`
   (`start`/`load`) are added. Existing configs must be edited once.
   **Recommendation: yes** — one source of truth beats four hand-copied
   values; the old keys are refused loudly by `deny_unknown_fields`.
3. **F0x goes away (yes/no).** `--unbound-pages`, the `pages` stage and the
   `pages=unbound` token are removed. The protection is stronger than before:
   no page state is advanced with pages unbound, quests included, instead of
   the old flag that let an operator drop page state on purpose.
   **Recommendation: yes** (the ADR already requires it; this asks you to
   confirm the operator-visible text changes).
4. **The invitations and AI files change (yes/no).** Invitations name a seat
   slot instead of hand-typed runtime entity ids, and the AI file is removed
   (sides come from the world, actors from the seats). Old invitation/AI files
   stop working. **Recommendation: yes** — AT23 requires that no host reads a
   runtime id file.
5. **One public signature changes.** `Host::drive_ai` loses its `sides`
   parameter (sides now come from the world). Callers outside the workspace
   would need a one-line edit. **Recommendation: yes.**
6. **One shipped campaign's opening changes (H-golden).**
   `campaigns/demo/adventure`'s encounter has a proximity `engage`, so it no
   longer starts at server start; it starts when the trigger fires or a page
   starts it. **Recommendation: accept** (it is A3.4's rule; the other three
   shipped campaigns keep their openings).

## Open questions for the architect

1. **When must a restored host attach?** Options: (a) only when the save
   carried a digest; (b) only when page state is present; (c) always. **Pick:
   (a) or (b), either suffices** (F0l-a §4) — it keeps legacy saves usable and
   makes AT15's refusal test pass. (c) would break `Host::new`-style tests.
2. **Does `bind_event_pages` clear the refusal?** Options: yes (legacy route,
   no test churn) / no (attach is the only door). **Pick: yes.**
3. **Registry construction.** T195 asks for "the constructor that takes it"
   while the F0l row says `attach` builds it. Options: (a) `start`/`attach`
   take `HandlerBinding`s and build internally (pick); (b) a public
   `Host::start_with_registry(OperationRegistry, ..)` constructor. **Pick:
   (a)**, with (b) trivially derivable when F13 needs it.
4. **A declared operation with no handler.** Options: fail-closed stub
   (pick), refuse `attach`, or extend `crpg-sim`'s registry with an unbound
   entry kind. **Pick: stub** — it is inside this crate, fails closed
   (A3.8 `:1274`), and does not refuse a campaign for content F13 will bind.
5. **`TooManyOperations` at compile** needs a `crpg-game` row (manager edit).
   **Pick: attach-level now, compile-level as a follow-on row.**
6. **Bundle id**: `Ulid::from_u128(1)` (pick), a fixed constant of the
   architect's choosing, or a value derived from the definition identity
   (rejected: it would change `identity()` per campaign and move call pins).
7. **v2 layout details**: fixed 32-byte digest before `ev_len` (pick), or
   length-prefixed, or after `engine_version` (rejected: keeps no prefix
   similarity). Constant split `HOST_SAVE_VERSION = 2` +
   `HOST_SAVE_VERSION_MIN = 1` (pick) vs one constant.
8. **Write policy**: v1 bytes when no digest is attached (pick, keeps the
   hand-built byte pin) vs always v2 (rejected: moves every v1 pin and every
   legacy save's bytes).
9. **Preset rule**: caller-supplied `HostPreset` with the definition's seat
   count as the single-player shape (pick) vs deriving "single-player iff the
   seat plan has one slot" (rejected: the ADR says the preset follows "the
   host kind *and* the definition", and a dedicated host with one seat is not
   single-player).
10. **`start`/`attach` as methods on `Host`** (pick) vs free bootstrap
    functions returning a `HostBuilder` for F13. The options structs leave
    the seam either way.
11. **Check order**: digest first (pick, cheapest and the R1 F2 refusal) vs
    interpreter first. The pinned multi-fault test follows whichever the
    architect picks.
12. **Pause rights**: keep the invitation's optional `rights` key with a
    preset default (pick) vs derive pause rights from the preset only.
13. **AI actors**: keep `actors` the caller's fact with `ai_grants()` as the
    one derivation (pick; preserves the T141a trap) vs make `drive_ai` take
    no actors at all (cleaner, but changes the trap's wording).
14. **AI session shape**: one session for the union of unclaimed seats (pick)
    vs one session per unclaimed seat (more faithful per-seat disclosure,
    more bindings).
15. **Driver position in the cycle**: keep after-`intake`/before-`advance`
    (pick; no behaviour change) vs move it after `advance` (rejected: changes
    observed order and every cycle pin).
16. **Binary mode selection**: explicit `mode` key (pick; no clobbering) vs
    auto (save exists → load). And whether `start` should overwrite a save
    under a `force` key (pick: no force).
17. **Identity keys**: remove `campaign_id`/`campaign_version` (pick) vs keep
    them as checked assertions against the definition.
18. **`serve` shape**: `pub mod serve` with `serve(config, ..)` (pick) vs a
    `DedicatedServer` struct with a builder. Either satisfies "lifted into
    the library".
19. **AT12c surface**: the binary's `campaign` stage reports `compile`'s
    codes (pick) vs `Host::start` taking raw files and compiling itself
    (rejected: `compile` is pure and `Host::start` should take a definition).
20. **The not-attached mark's breadth**: quests + continuations + dialogues
    (pick; "no silent drop" in full) vs quests only (what F0x saw).
21. **`game_parity` fixture location**: `tests/fixtures/game_parity/` in
    `crpg-server` (pick; both hostings are this crate's) vs `campaigns/`
    (rejected: a shipped campaign's opening is not a test fixture).

## Agent log
- 2026-12-25 (UTC) · opencode-go/mimo-v2.6-pro + T196-draft-b · Blind draft of the F0l host-bootstrap contract from the fact pack and the code at base `19d65704`, settling the parts, `start`/`attach`, the registry, seat grants, the AI driver, the save header, the dedicated binary and `game_parity`, with every forced choice listed for the architect.
