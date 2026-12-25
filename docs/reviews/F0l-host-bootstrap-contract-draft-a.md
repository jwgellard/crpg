# T196-draft-a — host bootstrap (`crpg-server`; ADR-0039 row F0l) — blind draft

Status: **draft** for the architect to compare with draft b; not a contract.
Base commit `a0d07539` (the `T196-facts` merge; `crates/` equals the fact
pack's `19d65704`). Date: 2026-12-25 (UTC).
Written from ADR-0039 row F0l (`docs/adr/0039-crpg-range-and-scope.md:1811`),
A3.4 (`:1102–1145`), A3.5 (`:1147–1182`), A3.7 (`:1216–1229`), A3.9
(`:1287–1301`), A1.2/A1.3, A2.1, acceptance rows AT12c/AT15/AT16/AT23/AT24/
AT30 (`:1952–1970`), the fact pack
`docs/reviews/F0l-host-bootstrap-facts.md`, T183/T184/T194/T195's manager
edits, T168 (`tasks/T168.md:243–247`), and the code at this base. It does not
look for or use the other draft.

Notation. `u(n)` is `Ulid::from_u128(n)`. `cargo` claims are from the fact
pack's count: 349 `Host::*`/`load_*` call sites in 58 files
(`docs/reviews/F0l-host-bootstrap-facts.md:415–478`).

## Task

Give `crpg-server` one host bootstrap for a compiled `GameDefinition`
(`crates/crpg-game`): `start` builds a fresh host at `Campaign.entry` (A3.4)
and `attach` binds a fresh or restored host's page interpreter, area bounds
and nav, settings preset, operation registry and seat grants (A3.4, A3.5,
A3.7). Move the one server-side AI driver into the crate (A3.7). Put the
definition's content digest in a new save header form while still reading
today's form (A3.4 F-14). Move the dedicated binary onto a campaign
directory walked with A3.1's limits, lift `serve` into the library, and remove
the F0x guard, its flag and its start-line token (row F0l). Prove host parity
(`game_parity`, A3.9). This draft is `crpg-server` only; one input it needs is
in `crpg-game` (see "Prerequisite gap" below and Q1).

**Prerequisite gap (must be settled before T196b).** `GameDefinition`
exposes no encounter list, no entry-area start encounter and no
placement-to-ruleset lookup at this base: its public methods are
`identity`, `campaign`, `manifest`, `variables`, `pages`, `entry`,
`area_bounds`, `placed_creatures`, `placed_creature`, `creature_spec`,
`spec_tables`, `relations`, `seats`, `presentation`, `operations`,
`build_interpreter` (`crates/crpg-game/src/definition.rs:129–231`); `Seats`
exposes `slots()` and `implicit_encounter()` (`seats.rs:102–108`);
`SpecTables` exposes only `encounter(ulid)` (`placed.rs:187–200`). So
`crpg-server` cannot find the entry area's start encounter (A3.4), cannot
find a seat member's ruleset to call `creature_spec`/`register_creature`
(A3.5), and cannot enumerate loaded encounters for disclosure abilities. I
recommend a small companion `crpg-game` task (Q1) adding
`GameDefinition::{start_encounter, seat_encounter, ruleset_for_placement}`
before T196b. This draft's signatures assume those three accessors.

## Parts

| Part | Crate | Scope | S-set? | Depends on | Estimate | Proves |
|---|---|---|---|---|---|---|
| T196a | `crpg-server` | `crpg-game` edge (`Cargo.toml`, `Cargo.lock`); `host/bootstrap.rs`: `HostKind`, `HostExtensions`, `AttachReport`, `SeatGrant`, `BootstrapError`, `Host::attach`, `Host::is_attached/awaiting_attach/attached_digest/seat_grants`; `HostError::NotAttached`; the one-time registry install; `serve::load_definition` + `LoadDefinitionError`; `pub mod serve;` | no | — | ~450 prod + ~350 tests | A3.4 attach, A1.2 registry, A3.8 AT12c's host half; AT15 (attach refusal halves) |
| T196b | `crpg-server` | `Host::start` at `Campaign.entry`; start encounter selection (no `engage`); seat member placement; seat grant derivation (control, disclosure, facts); `Host::seat_grants` populated at start/attach; AT30; AT23 host half | no | T196a, `crpg-game` accessors (Q1) | ~350 prod + ~300 tests | A3.4 start, A3.5, AT23, AT30 |
| T196c | `crpg-server` | one AI driver: `host/ai_driver.rs` with `AI_STEP_DELAY_MS`, `AiPacer`, `ServerAi` (sides from `Sides::of_encounter`, gate `ai_due`, pace 600 ms) and helpers `Host/QuicHost::drive_ai_world`, `Host::ai_actors`; no `crpg-godot` edit | no (tick order unchanged: `run.rs:186–190`) | T196a (attached seats for AI actors) | ~300 prod + ~250 tests | A3.7 driver; AT24 server half |
| T196d | `crpg-server` | save header v2 with the 32-byte digest; v1 still read; v1 attaches and is stamped on next write; v2 restore sets `awaiting_attach`; `host_save` pins and `save.rs` docs | **yes — S-set** (saved header shape) | T196a | ~250 prod + ~380 tests | A3.4 F-14, AT15 |
| T196e | `crpg-server` | `Config` on a campaign directory; invitations name a seat slot; AI boolean; `serve` + `Config`/`Log`/`Failure`/`Running`/`finish` lifted into `serve.rs`; `main.rs` thin; F0x guard, `--unbound-pages` and `pages=unbound` removed; binary tests rewritten | no (no save/tick shape change beyond T196d) | T196a–T196d | ~550 prod + ~500 tests | row F0l binary; AT12c; AT23 "no id file"; AT15 end to end |
| T196f | `crpg-server` (tests + tiny helper) | `tests/game_parity.rs` and its fixture; three negative controls; `crpg-godot` half left to F0m-1 | no | T196b, T196c, T196e | ~500 tests + fixture, ≤80 prod | A3.9 AT16 server half |

Order: T196a, T196b, T196c, T196d, T196e, T196f, one commit per part, one
batch. Parts a–d touch no `main.rs`, so the dedicated binary keeps its old
configuration and passes its old tests until T196e; after T196e it runs on a
campaign directory. T196d may be implemented before T196b/c if preferred; its
only dependency is T196a.

## Readings

1. **Shipped campaigns' opening under A3.4.** `campaigns/demo/adventure` has
   one entry-area encounter with a proximity `engage`
   (`campaigns/demo/adventure/encounters/first-blood.json:2`) while
   `demo/walk`, `fixtures/combat_basic` and `fixtures/combat_srd` have none.
   A3.4 starts, at `start`, only an entry-area encounter whose `engage` is
   absent. So `campaigns/demo/adventure`'s opening **changes**: today the
   embedded bridge starts `first_encounter` (document order) regardless of
   `engage` (`crates/crpg-godot/src/core/authority.rs:691–699`,
   `core/mod.rs:942–950`); under F0l the encounter does not start at `start`
   and only its seat members are placed as records. Its grants do not change
   (A3.5 implicit seat falls back to the first entry-area encounter).
   No stored golden moves: the only stored goldens are sim/testkit
   combat, replay and `srd_lite` files
   (`crates/crpg-testkit/goldens`, `crates/crpg-sim/tests/goldens`);
   `crpg-godot`'s embedding tests that open `demo/adventure` will move in
   F0m-1. The new `crpg-godot` per-target `game_parity` golden is H-golden
   (F0m-1).
2. **`crpg_game` public surface read at this base** (`definition.rs`,
   `compile.rs:25–88`, `digest.rs:11`, `seats.rs`, `operations.rs:106–112`,
   `placed.rs:187–200`); no outside reader exists yet for
   `start/attach`'s needed accessors (see Prerequisite gap).
3. **Constructors stay unchanged.** `Host::new` (`host.rs:1112`),
   `from_history` (`:1119`), private `assemble` (`:1130`), private `restore`
   (`:1168`), `checkpoint::load_checkpoint` (`checkpoint.rs:176`),
   `save::{encode_host_save, decode_host_save, save_host_file,
   load_host_file}` (`save.rs:165,196,272,287`), `LoadedSave` (`:98–103`),
   `Host::bind_event_pages` (`host.rs:1227–1231`) and every `bind_*_peer`
   keep their signatures and fields; new state is private `Host` fields
   with defaults, so the 349 call sites are untouched.
4. **Registry split.** T195 has `Host::assemble` set
   `registry: OperationRegistry::builtins()` (`host.rs:1134`;
   `tasks/T195.md:128–131,267–269`), while F0l's row says `attach` builds
   the registry. Resolution: `assemble` keeps the built-ins as the
   placeholder for every legacy constructor; `start`/`attach` construct the
   definition's registry once through `OperationRegistry::new` and install
   it in the private field; a second `attach` is `AlreadyAttached`; there is
   still no public setter. T195's trap text is amended to say so.
5. **Declared operation without a handler.** `OperationTable::
   declared_signatures()` returns declared rows (`operations.rs:106–112`);
   `OperationRegistry::new` refuses `SignatureWithoutHandler`
   (`crates/crpg-sim/src/operation/registry.rs:138–148`) and
   `TooManyOperations` (`:100–105`). F0l fails closed at `start`/`attach`
   with `BootstrapError::Registry(RegistryError::SignatureWithoutHandler {
   id })`; `compile` is not changed here (one crate), so `TooManyOperations`
   is only caught at start/attach; a `crpg-game` compile check is listed as
   a manager edit.
6. **Bundle id.** `OperationRegistry::new(bundle, ...)` (`registry.rs:84`).
   F0l uses the fixed `HOST_OPERATION_BUNDLE = Ulid::from_u128(0)`, the same
   bundle `OperationRegistry::builtins()` uses (`registry.rs:162`), until
   F13's `crpg.actions/1` supplies a package id; the derived revision still
   distinguishes signature sets.
7. **Save header today and pins.** `save.rs:7–28,38–58`; v1 layout
   `HOST_SAVE_VERSION = 1`, `HOST_SAVE_FIXED_BYTES = 22`,
   `MAX_HOST_SAVE_HEADER_BYTES = 150`; `decode_host_save` refuses any
   version != 1 before layout (`save.rs:211–220`). Pins in
   `tests/host_save.rs:758–779` (exact bytes, 150), `:917–946`
   (payload cap), `:950–1048` (versions `[0, 2, u32::MAX]` incl. the
   `version_2_cv_len_0` case), `:1289–1312` (Displays), `:1347`
   (`HOST_SAVE_VERSION == 1`). `digest.rs:7–11` makes the digest framing
   durable once saved; it is not changed.
8. **Restore is unbound.** `Host::assemble` sets `nav: None` (`host.rs:1157`)
   and `pages: None` (`:1162`); `restore` does not bind them
   (`:1168–1187`); the mesh is not saved (`host.rs` trap;
   `movement.rs:66–76`); `World` saves the nav revision
   (`crates/crpg-sim/src/world.rs:116`), and `World::bind_nav` returns
   without change when the revision is already set
   (`crates/crpg-sim/src/movement.rs:713–716`). Binding the same bounds on
   restore therefore leaves the authority hash unchanged; binding different
   bounds would change it.
9. **Presets and host kind.** `HostSettings::single_player()`
   (`host.rs:487–496`), `multiplayer()` (`:498–507`), `assemble` always sets
   `multiplayer()` (`:1153`); no production caller of `single_player()`;
   settings are never saved (`host.rs:467–469`); `set_settings`
   (`host/pacing.rs:34–52`) checks `Closed`, `TimeRegression`,
   `InvalidSettings`. A3.7 says the preset "follows the host kind and the
   definition"; the `crpg.campaign/1` document has no preset or host-kind
   field (`crates/crpg-data/src/document.rs:15–65`). I use host kind alone
   and record the ambiguity as Q2.
10. **Bounds and nav.** `GameDefinition::area_bounds` (`definition.rs:159`)
    is unread outside `crpg-game`; `Host::bind_area_bounds` bakes then
    delegates to `bind_nav_mesh` (`host/movement.rs:66–76`), whose only
    errors are `Closed`, `NavBake`, and unreachable `Invariant`
    (`movement.rs:28–64`). Entry area is `definition.entry().area`
    (`definition.rs:29–40`); a restored host's loaded area is
    `world.area()` (`crates/crpg-sim/src/world.rs:1019`).
11. **Seats and grants.** `Campaign.players` and `PlayerSlot`
    (`crates/crpg-data/src/document.rs:44–58`); `seat_plan`
    (`crates/crpg-data/src/runnable.rs:381–397`); `Seats`/`Seat`
    (`crates/crpg-game/src/seats.rs:11–20,32–99,102–108`); today's embedded
    grants (`crpg-godot/src/core/authority.rs:647–675`), and the player/NPC
    split by display-text side (`core/mod.rs:995–1030`) is retired by A3.5.
    `ControlGrant`/`DisclosureGrants`/`FactGrants`/`EntityDisclosure`
    (`host.rs:171–269`); `bind_*_peer` normalize (`host/grants.rs:35–54`).
12. **AI driver today.** `ServerAiHook`, `AiPacer`, `AI_STEP_DELAY_MS =
    600`, `ai_sides` (`crpg-godot/src/core/authority/v4.rs:119–239`);
    `NpcHook` (`:55–117`); `Host::drive_ai(sides, actors, budget)`
    (`host/ai.rs:85–137`), `ai_due` (`host/ops.rs:160`), `HostLoop`
    order intake → AI → advance → deliver (`run.rs:186–190`), `Hosting::
    drive_ai` (`run.rs:46,659–664,934–939`), dedicated hook unpaced
    (`main.rs:821–827`); `Sides::of_encounter(world)`
    (`crates/crpg-ai/src/sides.rs:126–140`).
13. **Dedicated binary today.** `main.rs:49–50` USAGE, `:174–200` `Config`
    with `deny_unknown_fields`, `:214–226,292–425` invitations with
    `control`/`grants`, `:338–356` AI file with `sides`/`controlled`,
    `:644–869` `serve` stages, `:767–776` F0x guard, `:861–868` start line,
    `:919–949` exit codes and error line. `Walk` and limits:
    `crpg-persist/src/walk.rs:396–426`, `CAMPAIGN_LIMITS`
    (`crpg-data/src/loader.rs:22–27`), `campaign_document_path`
    (`crpg-data/src/validation.rs:344`), `crpg-game` re-exports
    (`crates/crpg-game/src/lib.rs:17–32`). `crpg-persist` is already a
    server edge (`crates/crpg-server/Cargo.toml:34`); `crpg-game` is not
    (`:16–56`), and `tools/lint/deps.py:72` allows it.
14. **Source and lint guards that move.** `src/lib.rs` is seven modules, no
    glob (`lib.rs:8,43–52`); `crates/crpg-server/AGENTS.md` says a new
    public item needs an ADR and invariant 7 fences filesystem I/O to
    `save.rs`; `tests/run_source_rules.rs:152,184–245` scans `src/`;
    `quest_count` (`host.rs:1258–1262`) is kept (its test
    `host_script_state.rs:281` stays).
15. **`/relations` row.** `crates/crpg-data/src/runnable.rs:301–304` says
    "no run time reads faction relations yet; owner: F0l", pinned at
    `crates/crpg-data/tests/runnable.rs:948–970,1314` and
    `runnable_contract.rs:1039`. F0l's host does read relations (via
    `GameDefinition::spec_tables` and `Sides::of_encounter`), but F0l is
    `crpg-server` only: the row is deleted by a manager-scheduled
    `crpg-data` follow-up (see Manager edits), as A3.8 says for `not_executed`
    rows. Until then compile reports it as a warning, which does not refuse.
16. **`game_parity`.** No `game_parity` exists at base
    (`docs/reviews/F0l-host-bootstrap-facts.md:679`). R1's shape puts the
    server half in `crates/crpg-server/tests/game_parity.rs`
    (`docs/reviews/architecture-2026-12/R1-host-parity.md:338–342`).

## Shared interface

New private child `crates/crpg-server/src/host/bootstrap.rs` (re-exported by
`host.rs`; a new `Host` method lives there per AGENTS's file-map rule):

```rust
/// Which hosting builds a host; selects the settings preset (A3.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostKind { SinglePlayer, Dedicated }
impl HostKind { pub fn preset(self) -> HostSettings; } // single_player / multiplayer

/// The trusted registrations a bootstrap adds beyond the definition (F13 extends).
pub struct HostExtensions {
    pub handlers: Vec<crpg_sim::HandlerBinding>,   // empty in F0l
    pub vocabulary: crpg_script::PageVocabulary,   // PageVocabulary::builtin()
}
impl Default for HostExtensions; // handlers: vec![], vocabulary: PageVocabulary::builtin()

/// What `Host::start` takes besides the definition.
#[derive(Debug, Clone)]
pub struct StartOptions {
    pub config: HostConfig,   // protocol, incarnation
    pub kind: HostKind,
    pub seed: u64,
    pub now_ms: u64,
}

/// What `attach` did (A3.4, A3.7): returned once per host lifetime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachReport {
    pub digest: crpg_game::Digest,                 // the definition's, now attached
    pub saved_digest: Option<crpg_game::Digest>,   // what the load found (None: fresh/v1)
    pub stamped_legacy: bool,                      // saved_digest.is_none()
    pub pages_bound: bool,
    pub kind: HostKind,
}

/// One seat's grants over the host's live entities (A3.5), in slot order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatGrant {
    pub slot: String,
    pub placements: Vec<Ulid>,          // Seat.controls, authored order
    pub control: ControlGrant,
    pub disclosure: DisclosureGrants,
    pub facts: FactGrants,
}

/// Why `start` or `attach` refused; order in Behaviour, one variant per check.
#[derive(Debug)]
pub enum BootstrapError {
    Host(HostError),                                        // Closed, TimeRegression, NavBake, ...
    AlreadyAttached,
    DigestMismatch { saved: crpg_game::Digest, definition: crpg_game::Digest },
    Registry(crpg_sim::RegistryError),
    Pages(Vec<crpg_script::PageProblem>),
    MissingBounds { area: Ulid },
    MissingStartEncounterSpec { encounter: Ulid },
    MissingRuleset { placement: Ulid },
    Sim(crpg_sim::HistoryError),
}

/// The fixed bundle id `OperationRegistry::new` is called with in F0l (Reading 6).
pub const HOST_OPERATION_BUNDLE: Ulid = Ulid::NIL;

impl Host {
    /// A fresh host at the definition's entry (A3.4).
    pub fn start(definition: &crpg_game::GameDefinition, options: StartOptions,
                 extensions: HostExtensions) -> Result<Host, BootstrapError>;
    /// Binds interpreter, bounds/nav, preset, registry and seats on a fresh or
    /// restored host (A3.4, A3.5, A3.7). Once per host lifetime.
    pub fn attach(&mut self, definition: &crpg_game::GameDefinition, kind: HostKind,
                  now_ms: u64, extensions: HostExtensions) -> Result<AttachReport, BootstrapError>;
    pub fn is_attached(&self) -> bool;
    pub fn awaiting_attach(&self) -> bool;          // true only after a v2 save load
    pub fn attached_digest(&self) -> Option<crpg_game::Digest>;
    pub fn saved_digest(&self) -> Option<crpg_game::Digest>; // from the loaded save, if any
    pub fn seat_grants(&self) -> &[SeatGrant];      // empty until attached
}
```

`HostError` gains one variant: `NotAttached` (Display `NotAttached at
host/admission`). Since `OperationRejection` is private (`host/operation.rs:25`),
`Host::enter_operation` gains `NotAttached` as its first refusal when
`awaiting_attach()`; `as_performed` maps it to `Err(HostError::NotAttached)`.

New private child `src/host/ai_driver.rs`, re-exported from `host`:

```rust
pub const AI_STEP_DELAY_MS: u64 = 600;          // moved from crpg-godot v4.rs:120
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiPacer { /* due: Option<u64>, delay_ms: u64 */ }
impl AiPacer {
    pub fn new(delay_ms: u64) -> Self;
    pub fn step(&mut self, now_ms: u64, ai_turn: bool) -> bool;
}
#[derive(Debug, Clone)]
pub struct ServerAi { /* pacer */ }
impl ServerAi {
    pub fn new() -> Self;                        // AiPacer::new(AI_STEP_DELAY_MS)
    pub fn with_pacer(pacer: AiPacer) -> Self;   // the control (b) hook
    pub fn step_host(&mut self, host: &mut Host, now_ms: u64) -> Result<(), HostError>;
    pub fn step_quic(&mut self, quic: &mut QuicHost, now_ms: u64) -> Result<(), QuicHostError>;
    pub fn into_hook(self) -> crate::run::AiHook;
    pub fn into_quic_hook(self) -> crate::run::QuicAiHook;
}
```

Internal helpers (`pub(crate)` in `host/ai.rs`/`quic.rs`):
`Host::drive_ai_world(&mut self, actors, budget)` computes
`let sides = crpg_ai::Sides::of_encounter(self.history.world());` and calls
the unchanged `Host::drive_ai(&sides, actors, budget)`;
`Host::ai_actors(&self) -> Vec<EntityId>`; `QuicHost::drive_ai_world`.

New public module `src/serve.rs` (`pub mod serve;` in `lib.rs`):

```rust
/// Walked with CAMPAIGN_LIMITS and compiled with crpg_game::ENGINE_VERSION.
pub fn load_definition(campaign_dir: &Path) -> Result<GameDefinition, LoadDefinitionError>;
#[derive(Debug)]
pub enum LoadDefinitionError {
    Walk(crpg_persist::WalkError<crpg_game::DataError>),
    Compile(crpg_game::CompileError),
}
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub listen: SocketAddr, pub certificate: PathBuf, pub private_key: PathBuf,
    pub invitations: PathBuf, pub save: PathBuf, pub campaign: PathBuf,
    #[serde(default)] pub mode: RunMode,   // Load (default) | Start
    #[serde(default)] pub seed: u64,       // Start only, default 0
    #[serde(default)] pub ai: bool,        // default false
    #[serde(default)] pub log_file: Option<PathBuf>,
    #[serde(default)] pub movement: Option<bool>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunMode { Load, Start }
#[derive(Clone)] pub struct Log; // new(), attach(file), line(&str)
pub struct Failure { pub stage: &'static str, pub detail: String }
#[derive(Clone, Copy)] pub enum Reason { Quit, Signal } // word() -> "quit" | "signal"
pub struct Running { pub handle: RunnerHandle<QuicHosting>, pub save: PathBuf,
                     pub identity: SaveIdentity, pub log: Log }
pub type Shared = Arc<Mutex<Option<Running>>>;
pub fn serve(config_path: &Path, log: &Log) -> Result<Shared, Failure>;
pub fn finish(shared: &Shared, reason: Reason) -> !;
```

New public save items (`src/save.rs`; existing names keep their values):

```rust
pub const HOST_SAVE_VERSION: u32 = 1;                  // v1 form, still read/written w/o digest
pub const HOST_SAVE_VERSION_DIGEST: u32 = 2;           // v2 form, carries the digest
pub const HOST_SAVE_DIGEST_BYTES: usize = 32;
pub const HOST_SAVE_DIGEST_FIXED_BYTES: usize = 54;    // 22 + 32
pub const MAX_HOST_SAVE_DIGEST_HEADER_BYTES: usize = 182; // 54 + 2*64
pub fn encode_host_save_digest(identity: &SaveIdentity, digest: &Digest,
                               checkpoint: &[u8]) -> Result<Vec<u8>, SaveError>;
```

`encode_host_save`, `decode_host_save`, `save_host_file`, `load_host_file`
and `LoadedSave` keep their signatures. `save_host_file` writes v2 iff
`host.attached_digest().is_some()`, else v1; `decode_host_save` accepts both
versions. `Digest` is named through `crpg_game::Digest` (no `crpg-data` edge).

## T196a — bootstrap core: `attach`, registry, `load_definition` (`crpg-server`)

### Interface
`HostKind`, `HostExtensions`, `AttachReport`, `SeatGrant`, `BootstrapError`,
`HOST_OPERATION_BUNDLE`, `Host::{attach, is_attached, awaiting_attach,
attached_digest, saved_digest, seat_grants}`, `HostError::NotAttached`,
`serve::{load_definition, LoadDefinitionError}`, `pub mod serve`.
New private host state: `attachment: Option<Attachment>` (`digest`, `kind`,
`seats: Vec<SeatGrant>`, `encounter: Option<Ulid>`, `has_pages: bool`),
`saved_digest: Option<Digest>`, `awaiting_attach: bool`. `Host::assemble`
initialises these to `None`/`false`, `Vec::new()` and `registry:
OperationRegistry::builtins()` (`host.rs:1134`) unchanged. Dependencies:
`crpg-server/Cargo.toml` gains `crpg-game = { path = "../crpg-game" }`.

### Behaviour
- **B1. `load_definition`.** `serve::load_definition(dir)` copies
  `CAMPAIGN_LIMITS`' four fields into `WalkLimits`
  (`crpg-data/src/loader.rs:22–27`; no `From` exists), calls
  `crpg_persist::walk_campaign(&crpg_persist::RealFs, dir, &limits,
  crpg_game::campaign_document_path)`, then
  `crpg_game::compile(&files, crpg_game::ENGINE_VERSION)`. A walk failure is
  `LoadDefinitionError::Walk(e)`; a compile failure is `Compile(e)`. Its
  `Display` delegates to the inner error's `Display`, so a
  `CompileError::Invalid` names the first finding's code in `[code]` form
  (`crates/crpg-data/src/validation.rs:262–283`). This is the single
  campaign-directory entry both the binary and AT12c use.
- **B2. `attach` check order.** In order, before any host mutation:
  1. `Closed` -> `BootstrapError::Host(HostError::Closed)`;
  2. already attached -> `AlreadyAttached`;
  3. `now_ms < last_now_ms` -> `Host(HostError::TimeRegression)`;
  4. a saved digest present and `!= definition.identity().digest` ->
     `DigestMismatch { saved, definition }`;
  5. build `OperationRegistry::new(HOST_OPERATION_BUNDLE,
     definition.operations().declared_signatures(), extensions.handlers)`;
     `Err(e)` -> `Registry(e)` (so a declared op with no handler is
     `SignatureWithoutHandler { id }`);
  6. `definition.build_interpreter(extensions.vocabulary)`; `Err(problems)`
     -> `Pages(problems)`;
  7. `area = world.area().or(Some(definition.entry().area))`; look it up in
     `definition.area_bounds()`; absent -> `MissingBounds { area }`;
  8. bake `crate::nav::area_mesh(min, max)`; `Err(e)` ->
     `Host(HostError::NavBake(e))`.
- **B3. `attach` apply.** Only after B2 succeeds: bind the baked mesh
  (`bind_nav_mesh`, same revision on a restored host leaves the authority
  hash unchanged, Reading 8), `bind_event_pages(interpreter,
  Limits::DEFAULT)`, set `settings` to `kind.preset()` (record `now_ms` as
  `set_settings` does; timer is `None` so `InvalidSettings` cannot fire), set
  `registry` to the one built in B2, store `attachment` (seats computed in
  T196b; empty here), clear `awaiting_attach`, and set `now_ms` as
  `last_now_ms`. `AttachReport.digest = definition.identity().digest`,
  `saved_digest = host.saved_digest`, `stamped_legacy = saved_digest.is_none()`,
  `pages_bound = true`, `kind`. A failed `attach` leaves `is_attached()
  false`, `seat_grants()` empty, `event_pages_bound()` unchanged,
  `nav_revision()` unchanged, `settings()` unchanged, and `authority_hash`
  unchanged.
- **B4. `attach` refuses a second call.** On an attached host any `attach`
  returns `AlreadyAttached` with no mutation (`attach is called once per
  host lifetime`).
- **B5. Awaiting attach.** `awaiting_attach` starts `false` for every
  legacy constructor; only `decode_host_save` of a v2 payload sets it true
  (T196d). While it is true, `is_attached()` is false, `attach` is the only
  mutator that succeeds; `enter_operation`, `host_action`, `tick`, `advance`,
  `drive_ai` and `enter_operation`'s callers refuse with
  `HostError::NotAttached` and change nothing. Read APIs (`quest_state`,
  `authority_hash`, `read_captures`, `is_closed`) still work. A successful
  `attach` clears it.
- **B6. `AttachReport` reports a legacy save once.** `stamped_legacy` is
  true exactly when the host carried no digest at attach; `attach` is once
  per host lifetime, so the fact is reported once. The binary (T196e) logs
  one line when `stamped_legacy` is true; the host itself prints nothing.
- **B7. `load_definition` diagnostics equal the compile codes.** For the
  AT12a and AT12b campaigns, `LoadDefinitionError::Compile(CompileError::
  Invalid(findings))` carries the same `DiagnosticCode`s `crpg_data::validate`
  and `crpg_game::compile` produce (`unsupported_trigger`, `unsupported_node`,
  `unknown_action`, `missing_subject`, `mixed_area_encounter`,
  `unsupported_variable_scope`); no code is rewritten or dropped.
- **B8. Registry is installed once; no setter.** The private `registry`
  field is `builtins()` until attach; B2/B3 installs the definition's
  registry; after that no method changes it. A declared operation with no
  handler refuses at B2 (Reading 5), never at step 1 later.

### Tests (`crates/crpg-server/tests/host_bootstrap.rs`)
- `load_definition_refuses_at12a_campaigns_with_compile_codes` (B7): five
  fixture copies each with one AT12a defect; `load_definition` returns
  `LoadDefinitionError::Compile` whose `Display` contains the matching
  `DiagnosticCode::as_str()` and pointer.
- `load_definition_refuses_at12b_campaigns_with_compile_codes` (B7): a
  `crpg.actions/1` fixture campaign exporting an operation called from a
  page in an engine namespace -> `unknown_action`; a page calling a `Graph`
  variable -> `unsupported_variable_scope`.
- `attach_binds_pages_bounds_and_single_player_preset` (B2, B3): fresh
  `Host::from_history` fixture host in the entry area; `attach(def,
  SinglePlayer, 0, default)` -> `Ok(report)` with `digest ==
  def.identity().digest`, `pages_bound`, `kind == SinglePlayer`,
  `event_pages_bound()`, `nav_revision() == Some(revision of
  area_mesh(entry bounds))`, `settings() == HostSettings::single_player()`,
  `is_attached()`.
- `attach_dedicated_applies_multiplayer_preset` (B2, B3): same fixture,
  `Dedicated` -> `settings() == HostSettings::multiplayer()`.
- `attach_refuses_digest_mismatch_and_changes_nothing` (B2): host with
  `saved_digest = Some(d1)`, definition digest `d2 != d1` -> `Err(
  DigestMismatch { saved: d1, definition: d2 })`; hash, `is_attached`,
  settings, pages, nav, seats unchanged.
- `attach_refuses_a_declared_operation_without_a_handler` (B2, B8): fixture
  definition declaring `mygame.open` in `actions/`; `attach` with empty
  handlers -> `Err(Registry(SignatureWithoutHandler { id: "mygame.open" }))`;
  with a `HandlerBinding` for it -> `Ok`.
- `attach_refuses_missing_bounds_and_bad_bake` (B2): definition whose area
  id is not in bounds -> `MissingBounds { area }`; inverted min/max bounds
  -> `Host(NavBake(_))`; both leave the host unchanged.
- `attach_refuses_a_second_time` (B4): `attach` ok then `attach` ->
  `AlreadyAttached`; hash and report state unchanged.
- `attach_refuses_closed_host_and_time_regression_in_order` (B2): closed host
  -> `Closed`; `now_ms < last_now_ms` -> `TimeRegression`; with both a
  digest mismatch and a time regression, `TimeRegression` wins (order 3
  before 4).
- `awaiting_attach_refuses_operations_until_attach` (B5): a host marked
  awaiting (constructed through T196d's decode in the same test file, or
  `saved_digest = Some(d)` setter is `#[cfg(test)]` only) -> `host_action`,
  `tick`, `advance`, `drive_ai` and a peer operation each return
  `Err(HostError::NotAttached)`; `authority_hash` unchanged; after `attach`,
  the same calls proceed.
- `legacy_host_never_needs_attach` (B5): `Host::new`, `from_history` and
  `restore` hosts have `awaiting_attach() == false` and their operations
  succeed without `attach`.
- `load_definition_walks_with_campaign_limits` (B1): a campaign tree with a
  file over 16 MiB (or a synthetic limit passed via a `#[cfg(test)]`
  helper), cap+1 entries, 129 depth -> `Walk(WalkError::Limit { .. })`;
  the shipped fixtures compile to `Ok(definition)`.

### Owns
`crates/crpg-server/Cargo.toml`, `Cargo.lock` (package dependency list only),
`crates/crpg-server/src/lib.rs`, `src/serve.rs` (creation with
`load_definition`), `src/host/bootstrap.rs`, `src/host.rs` (private field and
re-exports), `src/host/operation.rs` (NotAttached), `src/host/ops.rs` /
`ai.rs` guards, `src/save.rs` (saved-digest field setter), `tests/host_bootstrap.rs`,
`docs/architecture/crpg-server.md`, `crates/crpg-server/AGENTS.md` (public
surface + invariant 7 exception for `serve.rs`; registry trap amendment).

## T196b — `start` at entry and seat grants (`crpg-server`)

### Interface
`Host::start(definition, StartOptions, HostExtensions) -> Result<Host,
BootstrapError>`; `Host::seat_grants() -> &[SeatGrant]` populated by
`start` and `attach`. No other public item.

### Behaviour
- **B1. `start` check order.** Before building a world: run the same pure
  registry (`Registry`), interpreter (`Pages`), bounds (`MissingBounds`)
  and bake (`Host(NavBake)`) steps as `attach` on `options.entry-area`
  (`definition.entry().area`); then resolve `definition.start_encounter()`
  (Q1 accessor: the first entry-area encounter in document order whose
  `engage` is absent; `None` if none or if every entry-area encounter has
  `engage`); if `Some(e)` and `definition.spec_tables().encounter(e)` is
  `None`, `MissingStartEncounterSpec { encounter: e }`. For every placement
  in the seat plan's `controls` (any slot, authored slot order then authored
  control order, first occurrence kept), resolve its ruleset through
  `definition.ruleset_for_placement(placement)`; absent ->
  `MissingRuleset { placement }`.
- **B2. World built at `entry.area`.** `HistoryWorld::new_in_area(seed,
  definition.entry().area)` (`crates/crpg-sim/src/history/world.rs:45`).
  If a start encounter exists: `start_encounter_in_mode(&spec,
  kind.preset().initial_mode)` on the definition's `SpecTables` encounter
  spec (relations arrive through `EncounterSpec.hostility = Some(..)`,
  `placed.rs:198`), journaling participants and the initial turn; then
  `history.acknowledge(history.last_sequence())` so `Host::from_history`
  accepts the wrapper (its `PendingHistory` refusal is `host.rs:1124`).
  With no start encounter (including `demo/adventure`), no encounter is
  started.
- **B3. Seat members are placed.** For every seat-plan placement that is
  not already a live combatant or creature record, in the B1 order, call
  `history.register_creature(&definition.creature_spec(placement, ruleset)
  .expect("B1 resolved it"))`, journaling `Spawned`, then acknowledge. The
  creature record sits at the placement's authored transform; for the
  placement named `entry.spawn` that transform is `entry.transform`
  (`compile.rs:381–395`), the spawn point. Placements already spawned by the
  start encounter are not registered twice (`PlacementInUse` is never
  triggered). No member is moved after registration.
- **B4. `start` wraps and attaches.** Wrap through `Host::from_history
  (history, options.config, options.now_ms)` (the `HostError` maps to
  `Host(HostError)`; only an invariant can fail), then perform attach's B2/B3
  apply with `definition`, `kind`, `now_ms`, extensions, without re-running
  the pre-checks; the returned host is unpaused, attached, `awaiting_attach`
  false, `digest` = definition digest.
- **B5. Seat grants.** For each `definition.seats().slots()` in authored
  order: `placements = seat.controls.clone()` (authored order);
  `control.actors` = the live `EntityId`s of those placements in that order
  (combatants first, then creature records; a placement not live is skipped);
  `disclosure` = today's embedded shape (`crpg-godot/core/authority.rs:647–675`):
  every live entity in the loaded area whose placement is a creature
  placement of the definition, with all ten `EntityDisclosure` flags true,
  `abilities` = the ruleset abilities of the **seat encounter** (the implicit
  seat's `Seats::implicit_encounter()` when implicit, else the active
  encounter, else the start encounter; in `ruleset.abilities` order),
  `encounters` = that encounter id (or empty), `turn_round`,
  `encounter_end`, `turn_state` true; `facts` = `FactGrants` with one
  `EntityFactGrant { entity, pools: true, effects: false, stats: false,
  tags: false }` per controlled entity in ascending `EntityId`, and default
  encounter/host grants. `attach` computes the same grants from the
  restored world (after T196a it is the same function on the attached
  definition). Explicit `players` slots therefore differ in `control` and
  `facts`; an implicit plan's single slot has id `IMPLICIT_SLOT` ("player",
  `seats.rs:11`). Seats are recomputed only at `start`/`attach`; until F10
  that is the party (A3.5).
- **B6. Entry differs only by `entry`.** Two definitions differing only in
  `Campaign.entry` (area/spawn) start worlds whose area identity and starting
  entities differ (AT30): `Host` built from each has `world.area() ==
  entry.area` internally and different `authority_hash`; a save of either
  restores into its own area.
- **B7. No runtime-id file.** `start` and `attach` read no file and accept
  no entity ids; control comes only from placements (`ulid`s) through the
  seat plan. (The only file I/O in the crate remains `save.rs` and
  `serve.rs`.)
- **B8. Missing seat plan.** A definition compiled from a campaign whose
  entry area has no encounter and no `players` cannot exist
  (`crpg_data::validate` refuses `missing_seat_plan`,
  `runnable.rs:381–397`); if a hand-printed definition had `Seats::slots()`
  empty, `start` produces a host with no seats and empty `seat_grants()`
  (no invented slot).

### Tests (`crates/crpg-server/tests/host_bootstrap.rs` or `host_seats.rs`)
- `start_loads_entry_area_and_no_engage_encounter` (B2): compiled
  `walk`-like fixture (no `engage`) with `seed = 7`; `start` -> world area
  equals `entry.area`, combat exists with all participants as combatants,
  journal acknowledged (`authority_hash` is deterministic across two starts
  with the same seed).
- `start_with_engage_encounter_starts_none` (B2, Reading 1): the
  `campaigns/demo/adventure` fixture; `start` -> no active encounter;
  implicit seat members exist as creature records, enemies absent; a second
  start after adding a no-`engage` encounter starts that one only.
- `start_registers_seat_members_not_spawned_by_the_encounter` (B3): an
  explicit `players` plan with one placement outside the start encounter ->
  record exists at its placement transform; placements inside the encounter
  are combatants and not duplicated (`PlacementInUse` not hit).
- `start_uses_the_entry_spawn_transform` (B3): the entry spawn placement's
  world position equals `definition.entry().transform.position`.
- `start_attaches_preset_and_digest` (B4): `start(SinglePlayer)` has
  `settings() == single_player()`, `is_attached()`, `attached_digest() ==
  definition digest`, `awaiting_attach() == false`, `paused() == None`.
- `seat_grants_from_two_explicit_plans_differ` (B5, AT23): one campaign,
  two `players` fixtures (different placements per slot) -> different
  `control.actors`/`facts.entities` per slot, `disclosure` equal, slots in
  authored order, entities matched by placement; each `control.actors` is a
  subset of the slot's placements' live entities.
- `seat_grants_implicit_plan_keeps_todays_grants` (B5, AT23): no `players`
  -> one slot `"player"`, controls the seat encounter's first participant's
  side (faction match), disclosure has every live entity with all ten flags
  and the seat encounter's abilities/encounter id; also for the
  `demo/adventure` fixture whose only encounter has `engage`.
- `seat_grants_explicit_plan_without_encounter` (B5, B8): fixture with a
  `players` list and no entry-area encounter -> validates and compiles,
  `start` places the listed placements and grants from them; no invented
  slot.
- `seat_grants_empty_before_attach_and_on_unattached_host` (B5): fresh
  `Host::from_history` host `seat_grants()` is empty; after `attach` it is
  the definition's seats.
- `two_entries_start_in_two_areas` (B6, AT30): two definitions differing
  only in `entry.area`/`entry.spawn` -> different `authority_hash`, each
  save/load round-trip keeps its area.
- `start_reads_no_entity_id_file` (B7): the dedicated config schema has no
  `control`/`grants`/`sides` fields (compile-time by fields) and `start`
  has no path parameter; test asserts the `SeatGrant`s contain only entities
  derived from the definition's placements.
- `start_refuses_missing_ruleset_and_spec_with_typed_errors` (B1): fixture
  placement with no encounter and two rulesets -> `MissingRuleset`; fixture
  encounter with absent ruleset -> `MissingStartEncounterSpec`; registry
  and bounds errors precede these (order test with two faults at once).

### Owns
`src/host/bootstrap.rs` (start, seat grants), `src/host.rs`, `src/host/ai.rs`
(none), `tests/host_bootstrap.rs` or new `tests/host_seats.rs`,
`docs/architecture/crpg-server.md`, `crates/crpg-server/AGENTS.md`.

## T196c — the one AI driver (`crpg-server`)

### Interface
`AI_STEP_DELAY_MS`, `AiPacer::{new, step}`, `ServerAi::{new, with_pacer,
step_host, step_quic, into_hook, into_quic_hook}` in `host`; crate-private
`Host::drive_ai_world`, `Host::ai_actors`, `QuicHost::drive_ai_world`.
`Host::drive_ai(sides, actors, budget)`, `AiBudget`, `AiReport`, `AiStep`,
`MVP_AI_BUDGET` (`host/ai.rs:20–137`) and `run.rs`'s hook types are
unchanged, so the existing `host_ai`/`host_ai_contract` suites stay
untouched (the driver is the new entry that derives sides).

### Behaviour
- **B1. One driver, one gate.** `ServerAi::step_host(host, now_ms)`:
  `host.is_closed()` -> `Err(HostError::Closed)` first; compute
  `actors = host.ai_actors()` (every live combatant whose placement is not
  in any `SeatGrant.placements` of the attached definition, ascending
  `EntityId`; empty when not attached); `ai_turn =
  host.ai_due(&actors)`; `self.pacer.step(now_ms, ai_turn)`; if it fires,
  `host.drive_ai_world(&actors, MVP_AI_BUDGET)` once, discard the report;
  otherwise do nothing. `step_quic` is the same over `QuicHost` through
  `QuicHost::drive_ai_world` (closed check first). No `PeerHandle`, no
  display strings, no caller-supplied sides or actor list.
- **B2. Sides come from the world.** `drive_ai_world` builds
  `crpg_ai::Sides::of_encounter(host.world)` (`crates/crpg-ai/src/sides.rs:
  126–140`) at each call and calls the existing `drive_ai(&sides, actors,
  budget)`; `crpg-ai`'s `decide` and `Host::drive_ai`'s decision mapping are
  unchanged. Sides and hostility therefore come from the encounter spec's
  `Hostility` (from `Relations`, `placed.rs:187–200`), never from
  presentation text.
- **B3. Pacing.** `AiPacer::new(delay_ms)` starts disarmed; `step(now_ms,
  false)` disarms and returns false; `step(now_ms, true)` arms
  `now_ms.saturating_add(delay_ms)` when disarmed (returns false) and fires
  once when armed and `now_ms >= due`, disarming. `ServerAi::new()` uses
  `AI_STEP_DELAY_MS = 600`, the value today in
  `crpg-godot/src/core/authority/v4.rs:120`. Pacing state is session only,
  never saved or hashed.
- **B4. Position in the cycle.** The driver is installed through the existing
  `LocalHost::set_ai` (`run.rs:397`) and `QuicHosting::set_ai`
  (`run.rs:898`) hooks; `HostLoop::run_cycle` calls it once per cycle after
  `intake` and before `advance` (`run.rs:186–190`). `HostLoop` is not
  changed; the AI stage order (intake -> AI -> advance -> deliver ->
  retire) is unchanged. Both hostings use the same driver and the same
  `AiPacer`.
- **B5. Actors are the non-seat side.** With an implicit slot, seat members
  are the seat encounter's first-side participants, so the opponent side is
  AI-driven, matching today's `npc_actors` selection
  (`crpg-godot/core/mod.rs:1022–1030`) without display text. With two
  explicit slots, creatures not listed in any slot are AI-driven; a slot
  with no bound peer stays idle, not AI. Only live combatants are candidates
  (`drive_ai` still applies its own `fight_is_live`, dead filters and turn
  head checks).
- **B6. `into_hook` / `into_quic_hook`.** Box the moved driver so the
  hosting installs `LocalHost::set_ai(Some(driver.into_hook()))` or
  `QuicHosting::set_ai(Some(driver.into_quic_hook()))`; a driver error is
  the loop's error, as today (`run.rs:659–664,934–939`).

### Tests (`crates/crpg-server/tests/host_ai_driver.rs`)
- `pacer_arms_delays_and_fires_once_at_600` (B3): `AiPacer::new(600)`;
  step(0,true)=false, step(599,true)=false, step(600,true)=true,
  step(600,true)=false (disarmed), step(1200,true)=true; step(100,false)
  disarms.
- `server_ai_drives_the_opponent_side_in_turn_based` (B1, B2, B5): a started
  fixture (seat = player side) with `ServerAi::new()`; `step_host(host, 600)`
  after arming -> one `drive_ai` applied to a non-seat combatant; authority
  hash equals the same call with a hand-built `Sides::of_encounter(world)`.
- `server_ai_uses_world_sides_not_labels` (B2): fixture with two factions
  with a non-hostile relation set -> AI does not target the non-hostile
  faction; changing only `Presentation` text names changes no decision.
- `server_ai_respects_the_gate_and_closed` (B1): not AI's turn -> no pacer
  firing, no change; closed host -> `Err(Closed)` before draining anything.
- `server_ai_acts_only_for_non_seat_combatants` (B5): two explicit slots;
  slot-controlled combatants are never decided by `ServerAi`; an unlisted
  combatant is.
- `server_ai_hook_runs_once_per_host_loop_cycle_before_advance` (B4):
  `LocalHost` + `ServerAi::into_hook` under a manual-clock `HostLoop`; at
  each `step(now)` the AI acts after intake and before the tick's clock
  advances; count via host records/captures equals one per pacer fire.
- `quic_hosting_driver_paces_like_the_local_host` (B4, B6, AT24 server
  half): two started hosts from one definition/seed, one `LocalHost`, one
  `QuicHosting` over loopback, each with `ServerAi::new()` and one manual
  clock; real-time encounter; step the clock by 50 ms; both fire their
  first real-time AI turn at the same `now_ms` (600) and end with equal
  `authority_hash`.
- `server_ai_with_a_different_pacer_differs` (B3, control): same fixture
  with `AiPacer::new(0)` vs `AiPacer::new(600)` under the same manual clock
  -> different `authority_hash` (used by T196f control (b)).

### Owns
`src/host/ai_driver.rs` (new), `src/host/ai.rs` (`drive_ai_world`,
`ai_actors`), `src/host.rs` (re-export), `src/quic.rs`
(`drive_ai_world`), `tests/host_ai_driver.rs`, `docs/architecture/
crpg-server.md`, `crates/crpg-server/AGENTS.md` (AI driver surface/trap).
`crates/crpg-godot` is not edited; F0m-1 removes `ServerAiHook`, `AiPacer`,
`ai_sides` and `NpcHook` and installs this driver.

## T196d — the digest in the save header (`crpg-server`; **S-set**)

### Interface
`HOST_SAVE_VERSION_DIGEST = 2`, `HOST_SAVE_DIGEST_BYTES = 32`,
`HOST_SAVE_DIGEST_FIXED_BYTES = 54`, `MAX_HOST_SAVE_DIGEST_HEADER_BYTES = 182`,
`encode_host_save_digest`. Existing `HOST_SAVE_VERSION = 1`,
`HOST_SAVE_FIXED_BYTES = 22`, `MAX_HOST_SAVE_HEADER_BYTES = 150` keep their
v1 values. `decode_host_save` still returns `LoadedSave { host,
engine_version }`; host fields `saved_digest: Option<Digest>` and
`awaiting_attach: bool` are set internally. No checkpoint, `HISTORY_VERSION`
or `CHECKPOINT_VERSION` change.

### Behaviour
- **B1. v1 form unchanged.** `<save>` with version 1 is exactly today's
  bytes (`save.rs:7–20`), written by `encode_host_save` and by
  `save_host_file` whenever `host.attached_digest()` is `None`. Every existing
  save test that writes through an unattached host stays byte-identical.
- **B2. v2 byte layout.** In order: 4-byte LE `2`; 16-byte big-endian
  campaign id; 1-byte `cv_len` + campaign version; 1-byte `ev_len` + engine
  version; 32 raw digest bytes (`Digest::as_bytes`); checkpoint verbatim.
  Offsets: version 0..4, campaign id 4..20, `cv_len` at 20, `cv` at 21,
  `ev_len` at `21+cv_len`, `ev` at `22+cv_len`, digest at
  `22+cv_len+ev_len` (fixed 32 bytes), checkpoint at
  `54+cv_len+ev_len`. Fixed bytes 54; max header `54+2*64 = 182`;
  `encode_host_save_digest` checks `checkpoint.len() <= MAX_PAYLOAD_BYTES -
  header_len` and returns `TooLarge { len }` otherwise (header shares the
  16 MiB payload cap, `save.rs:171–176`; `crates/crpg-server/AGENTS.md` save
  trap).
- **B3. Reader accepts both, refuses others first.** `decode_host_save`:
  caller identity (`InvalidIdentity`), payload cap (`TooLarge`), shorter than
  4 (`Malformed`), read version: if not 1 and not 2 ->
  `UnsupportedVersion { version }` before any layout assumption; parse the
  shared prefix (`campaign_id`, `cv`, `ev`) structurally exactly as today;
  for version 2 require 32 more bytes (`Malformed` if short) and read the
  digest; then identity checks (`CampaignMismatch`,
  `CampaignVersionMismatch`), then `load_checkpoint(&payload[header_len..])`.
  Engine version is recorded and never enforced, as today.
- **B4. Load sets the digest state.** A v1 payload leaves
  `saved_digest = None` and `awaiting_attach = false` (a legacy host may
  operate without attach, preserving every existing `load_host_file` test).
  A v2 payload sets `saved_digest = Some(digest)` and `awaiting_attach =
  true` (the host refuses operations until `attach`, T196a B5).
- **B5. Writer stamps at attach.** `save_host_file` writes v2 iff
  `host.attached_digest().is_some()`, using that digest; after `attach` on a
  fresh or v1-loaded host, the next `save_host_file` writes a v2 header
  carrying the attaching definition's digest (A3.4 F-14). A host never
  attached keeps writing v1.
- **B6. Digest comparison is attach's.** `attach` compares
  `host.saved_digest` with `definition.identity().digest` (T196a B2 step 4):
  equal -> attaches; different -> `DigestMismatch`, host unchanged, nothing
  written; `None` -> attaches and marks `stamped_legacy` (reported once). A
  locale-only edit changes no digest (`in_content_digest` excludes Locale,
  AssetsLock, Ui, CampaignLock, `digest.rs:17–43`), so it attaches.
- **B7. Pins that move.** `MAX_HOST_SAVE_HEADER_BYTES` stays 150 and
  `HOST_SAVE_VERSION` stays 1; new pins are `HOST_SAVE_VERSION_DIGEST == 2`,
  `HOST_SAVE_DIGEST_FIXED_BYTES == 54`, `HOST_SAVE_DIGEST_BYTES == 32`,
  `MAX_HOST_SAVE_DIGEST_HEADER_BYTES == 182`. Existing test changes in
  `tests/host_save.rs` are listed in T196e's "Tests that must change" below
  (they are not weakened).

### Tests (`crates/crpg-server/tests/host_save.rs`, new cases)
- `digest_header_layout_matches_hand_built_bytes` (B2): `encode_host_save_
  digest(&id, &Digest::from_bytes([0xAB; 32]), b"{}") == hex("02000000" ++
  16-byte id ++ "0d" ++ cv ++ "06" ++ ENGINE ++ 64 x "ab" ++ "7b7d")`;
  `MAX_HOST_SAVE_DIGEST_HEADER_BYTES == 182`.
- `v1_layout_still_matches_hand_built_bytes` (B1): existing test unchanged
  (`host_save.rs:758–779`).
- `digest_header_round_trips_and_records_engine` (B3, B4): encode v2,
  decode -> `host.saved_digest() == Some(d)`, `awaiting_attach() == true`,
  `engine_version` returned, authority hash equal; a second payload with
  `ENGINE_VERSION` replaced by a 64-byte valid text decodes with that text.
- `digest_header_refuses_versions_and_truncations` (B3): version 0, 3,
  `u32::MAX` -> `UnsupportedVersion`; v2 payloads truncated at every byte of
  the header and at digest byte 31 -> `Malformed`; v2 complete header with
  empty remainder -> `Checkpoint(Malformed)`; v2 bad digest presence not a
  digest-validity check (any 32 bytes accepted).
- `digest_payload_cap_boundaries` (B2): v2 checkpoint at
  `MAX_PAYLOAD_BYTES - (54+5+ev_len)` encodes; +1 -> `TooLarge { len }`;
  decode of an over-cap payload -> `TooLarge` before version parsing.
- `digest_attach_accepts_matching_and_refuses_edited_authoritative` (B6,
  AT15): started fixture saved (v2) -> load -> `attach(same definition)` ok;
  recompile after one byte in an authoritative document -> `attach` ->
  `DigestMismatch`, host unchanged, save file bytes unchanged; edited
  `locale/en.json` recompile -> `attach` ok.
- `save_without_digest_attaches_and_is_stamped` (B4, B5, B6, AT15): v1 save
  written by `encode_host_save` (or an unattached host) -> `load_host_file`
  gives `awaiting_attach() == false`, `saved_digest() == None`; `attach(def)`
  -> `Ok(report)` with `stamped_legacy == true`, `saved_digest == None`;
  `save_host_file` -> file payload version 2 with `def`'s digest, checkpoint
  tail equal to `host.save_checkpoint()` bytes; reload gives
  `saved_digest == Some(def digest)`.
- `v2_restore_without_attach_refuses_its_first_operation` (B4, AT15):
  load v2 save -> `host_action(&EndTurn { actor }) ==
  Err(HostError::NotAttached)`, authority hash equal to saved hash, capture
  count unchanged; after `attach` the same call succeeds (or refuses for
  combat reasons, not `NotAttached`).
- `save_restore_attach_continue_equals_uninterrupted` (B5, AT15): two
  identical started hosts and scripted host actions/pages; one runs every
  step; the other is saved after k steps, dropped, loaded, `attach`ed and
  runs the same remaining steps -> equal `authority_hash`, equal `quest_state`,
  equal `take_page_runs`.
- `unattached_host_still_writes_v1` (B1, B5): `save_host_file` of a
  `from_history`/`restore` host never attached -> version 1 bytes exactly as
  before.

### Owns
`src/save.rs`, `src/host.rs` (digest fields and accessors),
`tests/host_save.rs` (named edits + new cases), `docs/architecture/
crpg-server.md` (save section), `crates/crpg-server/AGENTS.md` (save traps).

## T196e — dedicated binary on a campaign directory, `serve` lifted, F0x removed (`crpg-server`)

### Interface
`Config`, `RunMode`, `Log`, `Failure`, `Reason`, `Running`, `Shared`,
`serve::serve`, `serve::finish` (`src/serve.rs`); `InvitationEntry` schema
changes to `{ credential, slot, rights? }` and is validated into
`quic::{Invitation, V4Invitation}` using `host.seat_grants()`; `main.rs`
keeps `--help`, `--version`, `--config <path>`, console `quit`, the `ctrlc`
handler, `die`, `STOP`, and `SystemClock::starting_at(START_MS)`. USAGE
becomes `Usage: crpg-server --config <path>\n       crpg-server --help |
--version\n`. Removed: `--unbound-pages`, the `pages` stage, the
`pages=unbound` token, `Config.{campaign_id, campaign_version, area, ai as
path}`, invitation `control`/`grants`/`facts`, the AI file and its `sides`/
`controlled`. Added: `campaign` (path, relative to the config file's parent
like other paths), optional `mode` (`load` default, or `start`), optional
`seed` (default 0, `start` only), `ai: bool` (default false).

### Behaviour
- **B1. Config keys.** `Config` keeps `#[serde(deny_unknown_fields)]`;
  required: `listen`, `certificate`, `private_key`, `invitations`, `save`,
  `campaign`; optional: `mode` (`"load"` | `"start"`), `seed` (u64),
  `ai` (bool), `log_file`, `movement` (bool). `movement` no longer requires
  `area` (bounds come from the definition). Keys `campaign_id`,
  `campaign_version`, `area` and a string `ai` are unknown -> stage
  `config` failure.
- **B2. Stage order.** 1 `config` (read/parse; resolve relative paths), 2
  `log`, 3 `certificate`, 4 `campaign` (`serve::load_definition`; any
  `Walk`/`Compile` error -> `Failure { stage: "campaign", detail }`), 5
  `invitations` (parse entries; 1..=MAX_INVITATIONS; credential 64 lowercase
  hex; movement entries need `rights` and forbid `facts`; non-movement
  entries forbid `rights`), 6 `incarnation` (`spend_incarnation(&save)` as
  today, before load/start), 7 host (`load` mode: `load_host_file(&save,
  &SaveIdentity { campaign_id: identity.campaign, campaign_version:
  identity.version }, incarnation, START_MS)` -> stage `load`, then
  `host.attach(&definition, HostKind::Dedicated, START_MS, default)` ->
  stage `attach`; `start` mode: `Host::start(&definition, StartOptions {
  config: HostConfig { protocol: ProtocolSelection::V2, incarnation }, kind:
  Dedicated, seed, now_ms: START_MS }, default)` -> stage `start`), 8
  `seats` (map each invitation's `slot` to a `SeatGrant`; unknown slot or a
  slot named twice -> stage `seats` failure `entry i: unknown slot <slot>` /
  `entry i: slot <slot> already has an invitation`), 9 `unpause`
  (`host.unpause(START_MS)`), 10 `bind` (same two routes as today by
  `movement`), 11 `start` (`QuicHost::start_resumable`), 12 `register` (one
  invitation per entry built from the seat's `control`, `disclosure`,
  `facts`; `rights` for movement), 13 `hosting`, AI and observer (`ai ==
  true` installs `ServerAi::new().into_quic_hook()` via
  `hosting.set_ai`; no file, no sides), 14 `spawn`, 15 `signals`, 16 start
  line.
- **B3. Start line.** `crpg-server: start listen={addr} incarnation={n}
  pin={hex} nav={bound|none} ai={on|off} invitations={count}` plus
  ` movement=on` when movement. The `pages=unbound` token is gone;
  `nav=bound` for a definition with entry-area bounds. All other lines
  (`reject`, `stop`, `error {stage}: {detail}`, console unknown) keep their
  text.
- **B4. F0x removed.** There is no `pages` stage; quest progress in a save
  never refuses startup. `Host::quest_count` stays (public, tested, no
  production caller); `--unbound-pages` is an unknown argument (usage exit
  2). A v2 save with quest progress loads, attaches, and the attached host
  runs its pages.
- **B5. Invitations from seats.** Every invitation names exactly one slot
  of the attached definition's seat plan (`"player"` for the implicit plan).
  Its `control` is the seat's `control`, its `grants` the seat's
  `disclosure`, its `facts` the seat's `facts` (movement invitations use
  them; combat invitations use control+grants). A slot with no invitation is
  simply never bound by a client (idle; never AI). A second connection for
  an already-bound slot is refused when the adapter binds a peer
  (`HostError` -> adapter refusal, unchanged adapter path); reconnect via
  the existing resume ticket keeps the same peer/seat binding, and a fresh
  bind is allowed once the previous binding is unbound. No hand-typed
  `EntityId` or `u32` side appears in config, invitations or any operator
  file.
- **B6. `serve` lifted.** `serve::serve(config_path, log)` performs stages
  1–16 and returns `Shared`; failures are `Failure { stage, detail }`; the
  binary prints `crpg-server: error {stage}: {detail}` to stderr (and log) and
  exits 1; usage errors stay exit 2; clean stop stays exit 0. `finish`,
  `die`, `console`, parsing of args and the `ctrlc` handler stay in
  `main.rs` using the public `serve` items. `serve.rs` is a library module
  and the only new filesystem-I/O site (invariant 7 amended to "save.rs and
  serve.rs"; both use `crpg_persist` for campaign/save files as before;
  config/certificate/invitations/log/sidecar reads stay as today's binary
  code moved verbatim).
- **B7. `mode`.** `load` requires the save to exist and be valid (a missing
  file is the existing `Persist` error at stage `load`). `start` starts fresh
  at the definition's entry and does not read an existing save; the next
  save writes it. No silent fallback from a failed load to `start`.
- **B8. `ai`.** `ai: true` installs the T196c driver on `QuicHosting`; the
  start line's `ai=on`. `ai: false` (default) installs none. The old AI file
  and `main.rs:338–356` go; `crpg_ai` is still a crate edge for
  `Sides::of_encounter` through `crpg-server`'s driver, and `main.rs` no
  longer names `crpg_ai`.
- **B9. `load` path with digest.** A dedicated `load` of a v2 save whose
  campaign digest differs from the compiled campaign refuses at stage
  `attach` with `crpg-server: error attach: DigestMismatch...` and exit 1,
  after spending the incarnation (sidecar order unchanged); a v1 save
  attaches and logs once: `crpg-server: save has no digest; stamping on next
  save` (the report's `stamped_legacy`). The next save writes v2.
- **B10. Stage `seats` before `unpause`.** Invitations are checked against
  the attached definition's seats before any server bind or unpause; a bad
  slot fails with the sidecar already spent and the save untouched.

### Existing tests that must change (and why not weakened)
- `crates/crpg-server/tests/server_binary.rs`: `USAGE` (`:33–34`) and
  `help_and_version` (`:395`) — new usage text without `--unbound-pages`;
  `usage_errors` (`:427–467`) — remove `--unbound-pages` success cases, add
  `--unbound-pages` as unknown argument (exit 2); `Setup::{new, skeleton,
  config, invitation_entry, with_quests}` (`:60–210`) — campaign directory,
  seat-slot invitations, no `campaign_id`/`campaign_version`/`area`/AI path;
  `start_line` (`:365–370`) — drop `pages=unbound`;
  `quest_progress_refuses_the_start` (`:488`) — replaced by
  `quest_progress_loads_attaches_and_keeps_the_quest` (same save loads,
  attaches, serves, quit-save keeps `quest_count() == 2`; the old refusal
  guarded a stopgap removed by the ADR, and the quest is still not dropped);
  `no_quest_progress_starts_with_pages_unbound` (`:572`) — replaced by
  `default_start_line_has_no_pages_token` (whole line asserted);
  `unbound_pages_flag_starts_and_keeps_the_quests` (`:595`) — replaced by the
  usage-unknown case in `usage_errors`;
  `area_binds_before_serving` (`:959`) — renamed
  `definition_bounds_bind_before_serving`, no `area` config key;
  `serves_logs_and_saves_on_quit` (`:830`), `signals_stop_and_save`
  (`:1076`), `failed_save_exits_one` (`:1467`), `end_of_input_keeps_serving`
  (`:930`) — same assertions on the new rig/config. Every scenario keeps its
  assertions; only the setup and the removed surface change.
- `crates/crpg-server/tests/dedicated_smoke.rs`: `:185,765` start-line
  tokens (drop `pages=unbound`, expect `nav=bound`); `:383–434` embedded save
  runs dedicated (attach the definition; a v1 fixture save attaches and is
  stamped); `:626,1115` save/load helpers (same semantics).
- `crates/crpg-server/tests/server_binary_movement.rs:323` start-line token;
  config drops `area`, keeps `movement`, bounds from definition.
- `crates/crpg-server/tests/host_save.rs`: `header_refusals`
  (`:950–1048`): move version 2 from the `UnsupportedVersion` loop to
  `Malformed`/valid cases; version loop becomes `[0, 3, u32::MAX]`;
  `version_2_cv_len_0` becomes `Malformed` (v2 is now parsed as v2, so its
  `cv_len == 0` is a v2 structural refusal); add v2 truncation and layout
  cases (T196d tests). `payload_cap_boundaries` (`:917–946`) gains the v2
  header length. `payload_layout_matches_hand_built_bytes`, `:1289–1312`,
  `:1347` stay; new constants pinned. `engine_version_is_valid_and_recorded`
  gains the v2 case. Not weakened: every refusal still has its exact typed
  error; version 2 moved from "unsupported" to "supported with its own
  tests".
- `crates/crpg-server/tests/host_script_state.rs:281`
  `quest_count_counts_quest_entries` — unchanged (`quest_count` kept).
- `crates/crpg-server/tests/support/quic_host_rig.rs:535` — unchanged
  (`from_history`).
- New `server_binary.rs` cases: `campaign_directory_refuses_at12a_and_at12b_campaigns`
  (AT12c; stderr `crpg-server: error campaign: ... error[<code>]` for each
  defect), `start_mode_starts_fresh_at_entry_and_saves_v2`,
  `load_mode_refuses_edited_authoritative_campaign` (DigestMismatch, exit 1),
  `invitation_names_unknown_or_duplicate_slot` (stage `seats`, exit 1),
  `ai_true_installs_the_driver_and_ai_false_does_not` (start line),
  `removed_config_keys_are_refused` (`campaign_id`, `area`, string `ai`).

### Owns
`src/serve.rs` (full), `src/main.rs`, `src/lib.rs`, `src/quic.rs` (only if
`Invitation` constructors need a seat helper; prefer no change),
`tests/server_binary.rs`, `tests/dedicated_smoke.rs`,
`tests/server_binary_movement.rs`, `tests/support/quic_host_rig.rs` (only
fixtures), `docs/architecture/crpg-server.md`, `crates/crpg-server/AGENTS.md`
(binary surface section and F0x removal).

## T196f — `game_parity` server half (`crpg-server` tests)

### Interface
No new public item. The fixture `crates/crpg-server/tests/fixtures/
game_parity/` is a campaign directory: two factions with a relation, one
quest, one death page (`Death` trigger setting quest state), one encounter
with two sides, minimally one no-`engage` entry encounter (turn-based) and a
movement ruleset for the real-time control. `crates/crpg-server/tests/
game_parity.rs` holds the scenario. The `crpg-godot` half is F0m-1: it opens
`BridgeCore::open_v4_*_with(manual clock)` on the same fixture and seed,
reads `Host::authority_hash` through `runner.call`, and compares it with a
stored per-target golden (generated on that target, H-golden, never compared
across targets; ADR-0012, `docs/adr/0039-crpg-range-and-scope.md:1297–1301`).

### Behaviour
- **B1. One definition, two hostings.** The fixture is compiled once with
  `serve::load_definition`. Host E wraps `Host::start` output in
  `LocalHost::new(host)` with `LocalClient`/`LocalLink`; host D starts
  `QuicServer` over loopback, constructs host with `Host::start` and
  `QuicHost::start_resumable`, `QuicHosting::new`, and a `QuicClient`. Both
  use the same `HostConfig { protocol: V2, incarnation: 1 }`, seed, seat
  plan, and one manual `Clock` implementation advancing by the same script.
- **B2. Scripted sequence.** The same sequence of relative commands is
  submitted to E (local link) and D (loopback client): the fixture's page
  triggers on a combatant death (enemy) and sets a quest; a menu of
  `UseAbility`/`EndTurn` commands plus page ticks, with no party-member death
  (so the single-player preset's auto-pause does not diverge E from D).
- **B3. Compared outcome.** After the script both report equal:
  `Host::authority_hash` (read through `RunnerHandle::call`), `quest_state
  (quest)`, and `take_page_runs()` (same length, tick, trigger, report
  fields). The test prints the target-local hash for the F0m-1 golden
  review, but stores no cross-target value.
- **B4. Control (a): restored D without `attach`.** D is saved, restored
  with `load_host_file`, and its first operation is refused
  (`HostError::NotAttached`); its `authority_hash` differs from the
  continued D/ E and its operation count is unchanged.
- **B5. Control (b): different AI pacer in real time.** D runs the fixture's
  real-time encounter with `ServerAi::new()` (600 ms) and again with
  `ServerAi::with_pacer(AiPacer::new(0))` under the same manual clock; the
  two `authority_hash` values differ (same fixture/seed/commands).
- **B6. Control (c): changed faction relation.** A second definition
  compiled from the fixture with one faction relation changed produces a
  different AI side/hostility and a different end `authority_hash` under the
  same script.
- **B7. No godot edit here.** T196f writes no `crates/crpg-godot` file; the
  per-target golden and the embedding comparison land in F0m-1.

### Tests (`crates/crpg-server/tests/game_parity.rs`)
- `game_parity_local_and_quic_hosts_end_equal` (B1–B3, AT16 server half):
  asserts equal hash, quest state and page runs; controls listed below.
- `game_parity_restored_without_attach_differs` (B4): control (a).
- `game_parity_different_ai_pacer_differs` (B5): control (b).
- `game_parity_changed_faction_relation_differs` (B6): control (c).
- `game_parity_fixture_compiles_and_starts_on_both` (B1): compile ok,
  `start` on each hosting has the same initial `authority_hash` before the
  script.

### Owns
`tests/game_parity.rs`, `tests/fixtures/game_parity/**`,
`docs/architecture/crpg-server.md` (one paragraph pointing F0m-1 at the
fixture).

## Errors

| Where | Error | When |
|---|---|---|
| `Host::attach` / `start` | `BootstrapError::Host(HostError)` | Closed, TimeRegression (attach), NavBake, unexpected `from_history`/bind invariant |
| both | `BootstrapError::AlreadyAttached` | `attach` on an attached host |
| both | `BootstrapError::DigestMismatch { saved, definition }` | saved digest differs |
| both | `BootstrapError::Registry(RegistryError)` | duplicate id, handler without signature, signature without handler, engine namespace, too many, bad id, signature store refusal |
| both | `BootstrapError::Pages(Vec<PageProblem>)` | `build_interpreter` refused (unreachable until a vocabulary drops a compiled action; F13) |
| both | `BootstrapError::MissingBounds { area }` | area not in `area_bounds` |
| both | `BootstrapError::MissingStartEncounterSpec { encounter }` | `spec_tables().encounter(e)` is `None` for the chosen start encounter |
| `start` | `BootstrapError::MissingRuleset { placement }` | a seat member placement has no resolved ruleset |
| `start` | `BootstrapError::Sim(HistoryError)` | `register_creature` / `start_encounter_in_mode` refused |
| host ops | `HostError::NotAttached` | operation/tick/advance/drive_ai on a v2-loaded host before attach |
| `serve` | `Failure { stage: "config" \| "log" \| "certificate" \| "campaign" \| "invitations" \| "incarnation" \| "load" \| "attach" \| "start" \| "seats" \| "unpause" \| "bind" \| "register" \| "spawn" \| "signals" }` | the named stage; exit 1 with `crpg-server: error {stage}: {detail}` |
| save | `SaveError` unchanged variants | `UnsupportedVersion` now only for versions other than 1 and 2; `TooLarge` uses the v2 header length; `Malformed` for truncated v2 headers/digest |

`Display` additions: `BootstrapError` has a hand-written `Display` (no prior
text to keep); `HostError::NotAttached` follows `HostError`'s `<Variant> at
host/admission` (`host.rs:659–690`); `LoadDefinitionError` delegates. No
existing `Display` text changes.

## What must not change
- Every file under `crates/crpg-godot`, `crates/crpg-game`, `crates/crpg-data`,
  `crates/crpg-sim`, `crates/crpg-net`, `crates/crpg-cli`, `crates/crpg-persist`,
  `crates/crpg-testkit`, `campaigns/` and `tools/lint/` in T196a–T196f
  (except `tools/lint` nowhere). The `crpg-game` accessors of Q1 are a
  separate companion task.
- Every `Host` constructor/load signature and `LoadedSave`'s fields (Reading
  3), and every existing `Host::drive_ai` test (`host_ai.rs`,
  `host_ai_contract.rs`).
- Checkpoint bytes (`CHECKPOINT_VERSION` 1/2, `HISTORY_VERSION` 4), the v1
  save bytes, `CONTENT_DIGEST_TAG`/framing (`digest.rs:7–11`), `World`, tick
  order, replay/hash goldens (`crates/crpg-sim/tests/goldens`,
  `crates/crpg-testkit/goldens`), `authority_hash` of every existing test
  (all use `new`/`from_history`/`restore`, never `start`/`attach` unless
  they opt in).
- `crates/crpg-server` invariants: serial host, no `HashMap`/`HashSet`,
  no `unsafe`, `#![forbid(unsafe_code)]`, `#[cfg(test)] mod tests;` last in
  `host.rs`, explicit imports in production `host/` children, `pub(super)`
  widening in host children (public items only in `host.rs` re-exports and
  `serve.rs`). No `f32`/`f64` in new code.
- `serve.rs` is added to invariant 7 as the only other filesystem-I/O site;
  `host`, `capture`, `checkpoint` stay I/O-free; `run.rs` still never
  blocks, `runner.rs` alone starts the thread.
- No external dependency; no `deny.toml` change.

## Dependency edges
- `crates/crpg-server/Cargo.toml` gains the path edge
  `crpg-game = { path = "../crpg-game" }` (already allowed by
  `tools/lint/deps.py:72`; crpg-game says F0l adds it,
  `crates/crpg-game/AGENTS.md`). `crpg-persist` is already present
  (`Cargo.toml:34`); `crpg-script`, `crpg-sim`, `crpg-ai` already present.
- No `crpg-data` edge: `crpg-server` names only `crpg_game` re-exports
  (`Digest`, `DataError`, `SourcePath`, `CompileError`, `Diagnostic`,
  `DiagnosticCode`, `CAMPAIGN_LIMITS`, `campaign_document_path`,
  `ENGINE_VERSION`, `GameDefinition`, `GameIdentity`, `Seat`, etc.).
- **`Cargo.lock` changes**: yes, because `Cargo.lock`'s `[[package]]` entry
  for `crpg-server` lists its dependencies and gains `"crpg-game"`. No new
  external crate, no version change, no new `[[package]]` entry; commit the
  lock edit with T196a. `--locked` gates pass after it.

## Definition of done
After every part:
```
cargo fmt --all
cargo clippy -p crpg-server --all-targets --locked -- -D warnings
cargo test -p crpg-server --test host_bootstrap --locked
cargo test -p crpg-server --test host_save --locked
cargo test -p crpg-server --test server_binary --locked
cargo test -p crpg-server --locked
cargo build --release --locked -p crpg-server --bin crpg-server
cargo test -p crpg-testkit --locked
cargo check --workspace --all-targets --locked
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```
After T196a–d also `git diff --exit-code <base> -- crates/crpg-game
crates/crpg-godot crates/crpg-data crates/crpg-sim crates/crpg-net
crates/crpg-testkit crates/crpg-server/tests/server_binary.rs
crates/crpg-server/tests/dedicated_smoke.rs
crates/crpg-server/tests/server_binary_movement.rs` (no binary/schema edit
until T196e). After T196e also `cargo test -p crpg-server --test
dedicated_smoke --locked`, `--test server_binary_movement`, and
`cargo test -p crpg-server --test game_parity --locked` after T196f.
Docs (signed, in the named part): `docs/architecture/crpg-server.md` and
`crates/crpg-server/AGENTS.md` as listed in each Owns; these are part of
this crate and are edited, not manager edits.

## Out of scope
- `crpg-game` changes: the Q1 accessors, a compile-time `TooManyOperations`
  check, any change to `compile`, `build_interpreter`, digest or seats.
- `crpg-godot`: `open_prefix`/`SpecParts`/`NpcHook`/`first_encounter`/
  `ServerAiHook` removal, the single-player preset wiring, save/load through
  `attach` and the per-target `game_parity` golden (F0m-1, F0m-2).
- `crpg-data`: the `/relations` row deletion and its test pins; any
  `not_executed` row edit.
- `crpg-sim`/`crpg-net`/`crpg-ai`: v5 operations, declared facts, offered
  operations, `Sides` internals, `drive_ai` signature.
- `crpg-cli` (`crpgc play` stays a sim demo) and `crpg-persist` walker
  changes.
- ADR-0039, `tasks/` and `campaigns/` edits; `docs/PROJECT_STATE.md`.

## Manager edits this contract implies (not made here)
- **A `crpg-game` companion task before T196b (Q1):** add
  `GameDefinition::start_encounter() -> Option<Ulid>`,
  `seat_encounter() -> Option<Ulid>` (or use `Seats::implicit_encounter`),
  and `ruleset_for_placement(placement: Ulid) -> Option<Ulid>`; decide
  whether `compile` also refuses more operations than the registry allows
  (`TooManyOperations`, `registry.rs:100–105`, T194.md:910–916). One crate,
  one task, own contract.
- **A small `crpg-data` task after T196 lands:** delete the `/relations`
  `NotExecutedRow` (`crates/crpg-data/src/runnable.rs:301–304`) and update
  its pins (`crates/crpg-data/tests/runnable.rs:948–970,1314`;
  `runnable_contract.rs:1039`), because the host now reads relations via
  `SpecTables`/`Sides::of_encounter`. F0l does not edit `crpg-data`.
- **`tasks/BACKLOG.md`:** replace row `T196` (`:525`) with the parts
  T196a–T196f above (marking T196d S-set), e.g. `| T196a | next | — |
  ADR-0039 F0l part a: bootstrap core, attach, registry (`crpg-server`;
  kind C) |`.
- **T195.md trap wording:** update the "registry is built in `assemble` and
  never replaced" sentence to name the one-time bootstrap install (Reading
  4; this is the doc edit T195 expects from F0l).
- **F0m-1 / F0m-2 contracts:** consume `Host::start`, `Host::attach`,
  `Host::seat_grants`, `ServerAi::{new, into_hook}` and `serve::
  load_definition`; delete `crpg-godot`'s private walker/`SpecParts`/
  `NpcHook`/`ServerAiHook`/`AiPacer`/`ai_sides`; install the single-player
  preset via `HostKind::SinglePlayer` on `attach`; add the per-target
  `game_parity` golden and `BridgeCore` save/load through `attach`.
- **F13's contract:** `HostExtensions` gains checks/hooks; the registry
  bundle id becomes the `crpg.actions/1` package id; `OperationEntry::
  source().target` compared with the handler's `TargetRule` (T194 manager
  edit).
- **F0f's contract:** `Host` holding `Campaign` must keep `attach`'s
  definition state out of the save section and route page passes through
  the one entry; `attach` stays required after every restore.

## Decisions for the user
1. **May the save file format gain a new header version (version 2) that
   stores the campaign's content fingerprint (a 32-byte digest)?**
   In plain words: today a save file starts with a small fixed header naming
   the campaign and versions, then the game state. We want to add the
   content fingerprint right after the version texts in a new version-2
   header, so the server can refuse to load a save made for a different
   edited version of the campaign. Old saves (version 1) still load exactly
   as today; when one is loaded and attached, the next save is written in
   version 2 with the fingerprint. Nothing else in the save changes, and no
   existing save file is rewritten until it is saved again.
   **Recommendation: yes** (required by ADR-0039 A3.4 F-14).
2. **May the dedicated binary's configuration and command line change as
   described?** It takes a campaign directory now (plus an optional
   `mode: "load"|"start"`, optional `seed`, and `ai: true|false`); the
   invitations file names a seat slot instead of hand-typed entity ids and
   grants; `area`, `campaign_id`, `campaign_version`, the AI side file and
   `--unbound-pages` are removed; the start line loses `pages=unbound`. Old
   config files will be refused with the existing `config` error and exit 1;
   operators must edit them once.
   **Recommendation: yes** (required by ADR-0039 row F0l and A3.5; it is the
   point of removing hand-typed runtime ids).

## Open questions for the architect
1. **The `crpg-game` accessor gap.** `GameDefinition` cannot name the entry
   area's start encounter or a placement's ruleset today (Task, Prerequisite
   gap). Options: (a) a small `crpg-game` companion task adds
   `start_encounter`/`ruleset_for_placement` (and optionally
   `seat_encounter`) before T196b; (b) let T196 include those edits to
   `crpg-game` in the same contract (breaks one-task-one-crate). **Pick: (a)**
   and the three names above.
2. **"Preset follows the host kind and the definition".** The campaign
   document has no preset/host-kind field at this base. Options: (a) host
   kind alone (`SinglePlayer` -> `single_player()`, `Dedicated` ->
   `multiplayer()`), definition used only for pages/fight mode; (b) derive
   single-player from a one-slot seat plan even on the dedicated kind; (c)
   add a campaign field (out of scope, F0p/F10). **Pick: (a)**.
3. **Where the seed for `start` comes from in the dedicated binary.** I put
   optional `seed: u64` (default 0) in the config; options: (a) config key;
   (b) derive from campaign id/version; (c) always 0 for the dedicated,
   embeddings pass their seed. **Pick: (a)** (deterministic and observable;
   tests set it).
4. **`start` placement meaning and the "spawn point".** I register a record
   for each seat-plan placement not spawned by the started encounter at its
   authored transform and treat `entry.spawn`'s placement transform
   (`entry.transform`) as the spawn point; no entity is moved afterwards.
   Options: (a) this; (b) place every seat member at `entry.transform`
   (party all at the spawn marker); (c) place only `entry.spawn`'s member
   at `entry.transform` and others at their own transforms (a subset of
   (a)). **Pick: (a)**; confirm whether "places the seat plan's members" is
   records for non-encounter members only or also non-seat participants.
5. **Seat disclosure and facts scope.** I gave every seat the same
   disclosure (all live creature entities of the loaded area, ten flags
   true, seat encounter abilities/encounter) and facts = pools-only on the
   seat's controlled entities (today's `own_pools` grant). Alternatives:
   (a) this; (b) disclosure limited to the seat's own entities (changes
   AT23 "today's grants" for the implicit single seat only if the campaign
   has NPCs; today's embedded grants cover all `bound` entities, so (a) is
   literally today's shape); (c) facts default (empty). **Pick: (a)**;
   F0m-1's `own_pools` option becomes a caller choice on top.
6. **V2 header digest placement.** I put the 32 raw digest bytes after the
   engine version text and before the checkpoint, keeping `campaign_id` at
   4..20 and all v1 offsets identical; constants `HOST_SAVE_VERSION_DIGEST =
   2`, `HOST_SAVE_DIGEST_FIXED_BYTES = 54`,
   `MAX_HOST_SAVE_DIGEST_HEADER_BYTES = 182` while v1's 22/150 stay.
   Options: (a) this; (b) put the digest after the campaign version (moves
   the engine text); (c) encode the digest as 64-byte text (max header
   214). **Pick: (a)**.
7. **Refusal surface for an unattached v2 host.** I add
   `HostError::NotAttached` and make operations/host actions/tick/advance/
   drive_ai return it until `attach`; legacy v1-loaded and fresh hosts are
   never awaiting. Options: (a) this; (b) refuse only `enter_operation`
   (tick still runs, pages unbound); (c) refuse at `bind_*_peer` instead.
   **Pick: (a)**.
8. **One driver gate without peer NPC.** I drop `NpcHook`'s and
   `ServerAiHook`'s `PeerHandle`/delivery-drain and gate by
   `Host::ai_due(actors)` in both modes, actors = combatants not in any
   seat. Options: (a) this; (b) keep a peer handle for the old TurnOnly
   gate until F0m-1/F0m-2. **Pick: (a)**; F0m-1 removes the peer NPC rule.
9. **Registry bundle id.** I use `Ulid::NIL` for `OperationRegistry::new`
   until F13 supplies `crpg.actions/1`'s package id. Options: (a) this;
   (b) the campaign's `GameIdentity.campaign` id (makes the journal's
   canonical call text depend on the campaign id; still deterministic).
   **Pick: (a)** (matches `builtins()`'s identity prefix).
10. **`quest_count`.** I keep `Host::quest_count` (and its test) and only
    remove the guard that called it; removing the method would be one more
    public-surface change and test deletion. **Pick: keep.**
11. **Dedicated `mode` semantics.** I add an explicit optional
    `mode: "load"|"start"` (default `"load"`) instead of "start fresh if the
    save file is missing"; a failed load never falls back. **Pick: explicit
    mode.**
12. **Snapshot v2 host waiting attach versus existing load tests.** A v2
    save sets `awaiting_attach = true` so AT15's "same restore without
    attach refuses its first operation" is observable; v1 saves and all
    existing `load_host_file` tests stay operable without attach. **Pick:
    this**, because otherwise every existing save test would need `attach`
    and the 349-call-site promise would break.
13. **`ServerAi` API shape.** I expose `ServerAi`/`AiPacer`/
    `AI_STEP_DELAY_MS` from `host` (no new public module besides `serve`)
    with `with_pacer` for control (b). Alternatives: a public `ai` module,
    or a `Hosting`-generic driver. **Pick: `host` re-export.**
14. **Where T196f's fixture and `game_parity` server half live.** I put the
    fixture under `crates/crpg-server/tests/fixtures/game_parity/` and the
    server half in `crates/crpg-server/tests/game_parity.rs` (R1's
    suggestion). The `crpg-godot` half must include the same fixture files
    by path or byte-identical copies; F0m-1 decides which (I'd use a
    relative include and a digest pin). **Pick: server tests, shared
    fixture files under crpg-server tests.**
15. **`start_encounter` naming and the warning.** `crpg_data::runnable::
    start_encounter` already means "first entry-area encounter with no
    `engage`" (`runnable.rs:371`); the `GameDefinition` accessor should
    mirror it (same name, same order) and `compile` already emits
    `several_start_encounters`? (F0q's warning is data-side; if absent at
    base, note it). **Pick: `GameDefinition::start_encounter()` mirrors
    `crpg_data::start_encounter`.**
16. **`serve` public surface size.** Lifting `serve` exposes `Config`,
    `RunMode`, `Log`, `Failure`, `Reason`, `Running`, `Shared`, `serve`,
    `finish` (and `load_definition`, `LoadDefinitionError`) as public items
    of an eighth module. A thinner API would keep more in `main.rs`, but the
    row says `serve` is lifted into the library. **Pick: as listed**;
    confirm the public ADR item.

## Agent log
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T196-draft-a · Drafted a blind F0l host-bootstrap contract: split the row into parts, fixed `start`/`attach`, grants, the AI driver, the save-header digest, the dedicated binary, and `game_parity`, naming every choice and uncertainty for the architect.
