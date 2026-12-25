# F0d-2 host split fact pack

Doc-only facts for ADR-0039 row F0d-2 (`docs/adr/0039-crpg-range-and-scope.md:1789`), checked against the working tree at the base commit below. Facts only; recommendations appear only in §9 and the `undecided` line of §3.

## 1. Header

- Base commit: `92812f1c11c0b407c09f7da0e4c2e9d5cc63c02c` (`git rev-parse HEAD`).
- Date: 2026-12-22 (UTC).
- `wc -l`:
  - `crates/crpg-server/src/host.rs`: 6415 lines (line 6412 is the closing `}` of `impl Host`; 6413 blank; 6414 `#[cfg(test)]`; 6415 `mod tests;`).
  - `crates/crpg-server/src/host/ai.rs`: 495 lines.
  - `crates/crpg-server/src/host/frames.rs`: 260 lines.
  - `crates/crpg-server/src/host/grants.rs`: 150 lines.
  - `crates/crpg-server/src/host/pages.rs`: 118 lines.
  - `crates/crpg-server/src/host/peer_view.rs`: 256 lines.
  - `crates/crpg-server/src/host/receipts.rs`: 147 lines.
  - `crates/crpg-server/src/host/records.rs`: 92 lines.
  - `crates/crpg-server/src/host/resolve.rs`: 193 lines.
  - `crates/crpg-server/src/host/tests/`: 21 files (`mod.rs` plus 20 group files `g00_basics.rs` to `g19_lane1_reset.rs`); not counted individually here.

## 2. `host.rs` top-level map

Items are in file order. Ranges include the item's contiguous doc comments and attributes where present; comment-only section headers (`host.rs:133-135`, `:167-169`, `:745-747`, `:1013-1015`) are not items. `use` statements are listed individually; section 7 quotes the whole block.

| Lines | Visibility | Kind / item |
|---|---|---|
| 28-28 | private | `use std::collections::{BTreeMap, BTreeSet, VecDeque};` |
| 29-29 | private | `use std::fmt;` |
| 31-31 | private | `use crpg_core::{EntityId, Fx16_16, Ulid};` |
| 32-32 | private | `use crpg_net::codec::{self, CodecError};` |
| 33-33 | private | `use crpg_net::codec_resume;` |
| 34-34 | private | `use crpg_net::codec_transfer;` |
| 35-35 | private | `use crpg_net::codec_v2;` |
| 36-36 | private | `use crpg_net::codec_v3;` |
| 37-37 | private | `use crpg_net::codec_v4;` |
| 38-41 | private | `use crpg_net::facts_v3::{` |
| 42-42 | private | `use crpg_net::interest::{EntityKey, InterestView};` |
| 43-43 | private | `use crpg_net::movement_v4;` |
| 44-44 | private | `use crpg_net::movement_v4::{MoveBody, MoveDown, MoveOutcome as MoveVerdict, MoveReceipt};` |
| 45-45 | private | `use crpg_net::positions_v4::{project_page_v4, project_samples, project_snapshot_v4, PositionView};` |
| 46-46 | private | `use crpg_net::projection_v2::{project_events, EventCandidate};` |
| 47-49 | private | `use crpg_net::projection_v3::{` |
| 50-52 | private | `use crpg_net::projection_v4::{` |
| 53-57 | private | `use crpg_net::protocol::{` |
| 58-61 | private | `use crpg_net::protocol_resume::{` |
| 62-65 | private | `use crpg_net::protocol_transfer::{` |
| 66-66 | private | `use crpg_net::protocol_v2;` |
| 67-71 | private | `use crpg_net::protocol_v3::{` |
| 72-75 | private | `use crpg_net::protocol_v4::{` |
| 76-76 | private | `use crpg_net::resume::{ResumeDecision, SessionFence};` |
| 77-77 | private | `use crpg_net::sim::{QueueCaps, RateCaps, TokenBucket};` |
| 78-78 | private | `use crpg_net::transfer_v3;` |
| 79-84 | private | `use crpg_sim::{` |
| 86-92 | private | `use crate::capture::{` |
| 93-93 | private | `use crate::checkpoint::{check_host_record, CheckpointError};` |
| 94-97 | private | `use crate::host_v3::{` |
| 98-101 | private | `use crate::host_v4::{` |
| 102-102 | private | `use crate::nav::{area_mesh, plan_route, HostNav, RouteRefusal};` |
| 104-104 | private | `mod ai;` |
| 105-105 | pub | `pub use ai::{AiBudget, AiReport, AiStep, MVP_AI_BUDGET};` |
| 106-106 | private | `mod frames;` |
| 107-107 | private | `mod grants;` |
| 108-108 | private | `mod pages;` |
| 109-109 | private | `mod peer_view;` |
| 110-110 | private | `mod receipts;` |
| 111-111 | private | `mod records;` |
| 112-112 | private | `mod resolve;` |
| 114-117 | private | `use self::frames::{` |
| 118-118 | private | `use self::grants::{id_map, lookup, plan_map};` |
| 119-121 | pub(crate) | `pub(crate) use self::grants::{` |
| 122-122 | private | `use self::peer_view::{widening_ops, PeerView};` |
| 123-126 | private | `use self::receipts::{` |
| 127-127 | private | `use self::records::{build_host_record, capture_outcome, involved_entities};` |
| 128-131 | private | `use self::resolve::{` |
| 137-139 | pub | `pub const MAX_MAPPED_PER_PEER: usize = MAX_VISIBLE_ENTITIES;` |
| 140-141 | pub | `pub const MAX_CONTROLLED_PER_PEER: usize = MAX_VISIBLE_ENTITIES;` |
| 142-143 | pub | `pub const MAX_GRANT_IDENTITIES: usize = MAX_VISIBLE_ENTITIES;` |
| 144-146 | pub | `pub const MAX_PEERS: usize = POLICY_PROOF_PEERS;` |
| 148-153 | pub | `pub const HOST_ROUTE_TAG: RouteTag = RouteTag(0);` |
| 155-157 | pub | `pub const POLICY_SAMPLE_REFRESH_TICKS: u64 = 20;` |
| 159-161 | pub | `pub const POLICY_RECONNECT_GRACE_MS: u64 = 30_000;` |
| 163-165 | private | `const SNAPSHOT_SEGMENTS_PER_CHUNK: u8 = 8;` |
| 171-178 | pub | `pub enum ProtocolSelection {` |
| 180-197 | private | `impl ProtocolSelection {` |
| 199-207 | pub | `pub struct HostConfig {` |
| 209-211 | pub | `pub struct PeerHandle(u64);` |
| 213-218 | private | `impl PeerHandle {` |
| 220-225 | pub | `pub struct ControlGrant {` |
| 227-252 | pub | `pub struct EntityDisclosure {` |
| 254-269 | pub | `pub struct DisclosureGrants {` |
| 271-273 | pub | `pub const HOST_UNBOUND_AREA: Ulid = Ulid::from_u128(0);` |
| 275-281 | pub | `pub const DEFAULT_HOST_GRANTS: HostGrants = HostGrants {` |
| 283-285 | pub | `pub const POLICY_V3_THROTTLE_TICKS: u64 = 10;` |
| 286-288 | pub | `pub const POLICY_V3_IN_FLIGHT_FRAMES: usize = protocol::POLICY_EGRESS_FRAMES_PER_PEER;` |
| 289-291 | pub | `pub const POLICY_V3_IN_FLIGHT_BYTES: usize = protocol::POLICY_EGRESS_BYTES_PER_PEER;` |
| 293-307 | pub | `pub struct EntityFactGrant {` |
| 309-318 | pub | `pub struct FactGrants {` |
| 320-330 | pub | `pub enum DeliveryKind {` |
| 332-342 | pub | `pub struct DeliveryEntry {` |
| 344-351 | pub | `pub struct LegalIntent {` |
| 353-360 | pub | `pub struct ApproachIntent {` |
| 362-374 | pub | `pub enum GrantUpdate {` |
| 376-387 | pub | `pub enum TransferDisposition {` |
| 389-404 | pub | `pub enum TransferRefusal {` |
| 406-416 | pub | `pub struct NavBinding {` |
| 418-425 | pub | `pub struct TransferState {` |
| 427-439 | pub | `pub enum ResumeAnswer {` |
| 441-449 | private | `impl ResumeAnswer {` |
| 451-462 | pub | `pub enum IngestDisposition {` |
| 464-477 | pub | `pub struct AdmissionResult {` |
| 479-499 | pub | `pub struct PumpSummary {` |
| 501-512 | private | `impl PumpSummary {` |
| 514-516 | pub | `pub const SINGLE_PLAYER_AUTO_PAUSE_BITS: u8 = 0x19;` |
| 518-534 | pub | `pub struct HostSettings {` |
| 536-557 | private | `impl HostSettings {` |
| 559-563 | private | `impl Default for HostSettings {` |
| 565-574 | pub | `pub struct AdvanceReport {` |
| 576-577 | pub | `pub const MAX_PAGE_RUNS: usize = 64;` |
| 579-588 | pub | `pub enum PageTrigger {` |
| 590-599 | pub | `pub struct PageRun {` |
| 601-633 | pub | `pub enum MoveAdmission {` |
| 635-708 | pub | `pub enum HostError {` |
| 710-741 | private | `impl fmt::Display for HostError {` |
| 743-743 | private | `impl std::error::Error for HostError {}` |
| 749-754 | private | `struct StagedCommand {` |
| 756-770 | private | `struct CacheEntry {` |
| 772-780 | private | `struct LoggedFrame {` |
| 782-792 | private | `enum SnapshotCause {` |
| 794-801 | private | `impl SnapshotCause {` |
| 803-843 | private | `struct Session {` |
| 845-872 | private | `impl Session {` |
| 874-881 | private | `enum TimerClock {` |
| 883-889 | private | `struct TurnTimer {` |
| 891-900 | private | `struct Frame {` |
| 902-907 | private | `trait IntentHeader {` |
| 909-916 | private | `impl IntentHeader for Frame {` |
| 918-925 | private | `impl IntentHeader for IntentFrame {` |
| 927-940 | private | `enum Intent {` |
| 942-947 | private | `struct Resolved {` |
| 949-962 | private | `enum V3Decision {` |
| 964-974 | private | `enum V3Outcome {` |
| 976-985 | private | `enum Step {` |
| 987-992 | private | `struct Grace {` |
| 994-1011 | private | `struct Approach {` |
| 1017-1071 | pub | `pub struct Host {` |
| 6414-6415 | private | `mod tests;` |
| 1073-6412 | private | `impl Host {` (the single `impl Host` block in `host.rs`; mapped in §3) |
| 6414-6415 | private | `#[cfg(test)] mod tests;` (last item; must remain last per `run_source_rules.rs:209-245`) |

## 3. `impl Host` method map

`host.rs` has one `impl Host {` block at `host.rs:1073-6412`: 156 methods — 77 `pub`, 7 `pub(crate)`, 72 private. The existing child files also hold `impl Host` blocks: `host/ai.rs:83-289` (`pub fn drive_ai` 85-177; private `drive_turn_based` 180-228, `drive_real_time` 232-263, `apply` 266-288) and `host/pages.rs:41-118` (`pub(super) fn page_events` 47-63, `run_page_pass_range` 67-78, `run_page_pass` 85-117).

Section comments are the indented `// -- ... --` headers inside the block: `host.rs:1604` bindings; `:2091` ingress and admission; `:3624` v3 publication (T141d); `:4124` delivery; `:4217` samples (T037c); `:4242` lane 1 (T037d); `:4925` captures; `:5016` trusted ops and lifecycle; `:5186` navigation and trusted movement (T037a); `:5510` pause, settings and the turn timer (T141b); `:5918` reconnect grace (T025b). Methods before `:1604` have no section comment.

R5 note: ADR row F0d-2 (`docs/adr/0039-crpg-range-and-scope.md:1789`) parenthetically names areas `(admission, command handling, replication, capture, runner; R5 table 1.2)`. Those five words are from `docs/reviews/architecture-2026-12/00-external-review-evaluation.md:52`; R5 table 1.2 itself (`docs/reviews/architecture-2026-12/R5-code-structure.md:130-146`) proposes 14 child modules (`read`, `approach`, `bindings`, `admission`, `accept`, `replication`, `delivery`, `lane1`, `transfer`, `ops`, `movement`, `pacing`, `reconnect`, `peer_view`) plus `tests`, and a keep-in-`host.rs` remainder (`R5:125`). The area column below uses R5's proposed module names. R5 ranges were measured at an older commit (R5 line 80 says 13,256 lines; R5 was checked at `d19d1a0`); the mapping was made by method name against R5's ranges and its anchor names (`R5:82-104`, `R5:130-146`).

| Lines | Method | Visibility | Section comment | R5 area |
|---|---|---|---|---|
| 1076-1078 | `new` | pub | (none) | stays in host.rs |
| 1083-1092 | `from_history` | pub | (none) | stays in host.rs |
| 1094-1128 | `assemble` | private | (none) | stays in host.rs |
| 1131-1150 | `restore` | pub(crate) | (none) | stays in host.rs |
| 1153-1155 | `protocol` | pub | (none) | stays in host.rs |
| 1158-1160 | `incarnation` | pub | (none) | stays in host.rs |
| 1164-1169 | `epoch` | pub | (none) | stays in host.rs |
| 1172-1174 | `server_tick` | pub | (none) | stays in host.rs |
| 1178-1180 | `executions` | pub | (none) | stays in host.rs |
| 1183-1185 | `authority_hash` | pub | (none) | stays in host.rs |
| 1190-1203 | `bind_event_pages` | pub | (none) | stays in host.rs |
| 1206-1208 | `event_pages_bound` | pub | (none) | stays in host.rs |
| 1211-1213 | `take_page_runs` | pub | (none) | stays in host.rs |
| 1217-1219 | `quest_state` | pub | (none) | stays in host.rs |
| 1223-1225 | `quest_count` | pub | (none) | undecided: stays in host.rs (accessor beside `quest_state` at host.rs:1217; caller `crates/crpg-server/src/main.rs:768`) or read.rs (read API, R5:132; same caller) |
| 1228-1230 | `last_combat_error` | pub | (none) | stays in host.rs |
| 1233-1235 | `is_closed` | pub | (none) | stays in host.rs |
| 1243-1287 | `legal_intents` | pub | (none) | read.rs |
| 1291-1344 | `legal_orders` | pub | (none) | read.rs |
| 1353-1433 | `approach_orders` | pub | (none) | approach.rs |
| 1444-1515 | `approach_intents` | pub | (none) | approach.rs |
| 1520-1539 | `turn_approach` | private | (none) | approach.rs |
| 1543-1551 | `approach` | pub | (none) | approach.rs |
| 1556-1569 | `replica_id` | pub | (none) | read.rs |
| 1573-1575 | `history` | pub(crate) | (none) | stays in host.rs |
| 1577-1579 | `has_staged_ingress` | pub(crate) | (none) | stays in host.rs |
| 1583-1585 | `session_count` | pub(crate) | (none) | stays in host.rs |
| 1588-1590 | `last_now_ms` | pub(crate) | (none) | stays in host.rs |
| 1592-1594 | `retained_captures` | pub(crate) | (none) | stays in host.rs |
| 1596-1602 | `check_time` | private | (none) | bindings.rs |
| 1608-1615 | `bind_peer` | pub | bindings | bindings.rs |
| 1621-1628 | `bind_snapshot_peer` | pub | bindings | bindings.rs |
| 1630-1664 | `bind` | private | bindings | bindings.rs |
| 1667-1672 | `session_epoch` | private | bindings | bindings.rs |
| 1675-1724 | `blank_session` | private | bindings | bindings.rs |
| 1738-1776 | `bind_v3_peer` | pub | bindings | bindings.rs |
| 1782-1827 | `bind_v4_peer` | pub | bindings | bindings.rs |
| 1838-1873 | `set_position_withheld` | pub | bindings | bindings.rs |
| 1878-1887 | `session_wire` | pub | bindings | bindings.rs |
| 1894-1907 | `set_fact_grants` | pub | bindings | bindings.rs |
| 1912-1924 | `set_pause_rights` | pub | bindings | bindings.rs |
| 1929-1932 | `pause_rights` | pub | bindings | bindings.rs |
| 1938-1943 | `unbind_peer` | pub | bindings | bindings.rs |
| 1945-1951 | `fence` | private | bindings | bindings.rs |
| 1970-2039 | `set_grants` | pub | bindings | bindings.rs |
| 2047-2069 | `set_v3_grants` | private | bindings | bindings.rs |
| 2073-2089 | `set_control` | pub | bindings | bindings.rs |
| 2096-2141 | `ingest` | pub | ingress and admission | admission.rs |
| 2146-2187 | `pump` | pub | ingress and admission | admission.rs |
| 2189-2195 | `release_ingress` | private | ingress and admission | admission.rs |
| 2197-2204 | `restage_front` | private | ingress and admission | admission.rs |
| 2210-2249 | `decode` | private | ingress and admission | admission.rs |
| 2253-2297 | `canonical` | private | ingress and admission | admission.rs |
| 2300-2661 | `admit` | private | ingress and admission | admission.rs |
| 2668-2711 | `reject` | private | ingress and admission | admission.rs |
| 2715-2773 | `cache_hit` | private | ingress and admission | admission.rs |
| 2777-2822 | `receipt_frame` | private | ingress and admission | admission.rs |
| 2828-2878 | `commit_rejection` | private | ingress and admission | admission.rs |
| 2887-2929 | `commit_accepted` | private | ingress and admission | accept.rs |
| 2937-3116 | `capture_accepted` | private | ingress and admission | accept.rs |
| 3121-3156 | `receipt_template_len` | private | ingress and admission | accept.rs |
| 3158-3191 | `accepted_room` | private | ingress and admission | accept.rs |
| 3194-3197 | `room` | private | ingress and admission | accept.rs |
| 3202-3208 | `room_for` | private | ingress and admission | accept.rs |
| 3211-3230 | `chunk_frames` | private | ingress and admission | accept.rs |
| 3233-3236 | `state_frames` | private | ingress and admission | accept.rs |
| 3241-3338 | `stage_snapshot` | private | ingress and admission | replication.rs |
| 3342-3351 | `host_input` | private | ingress and admission | replication.rs |
| 3357-3368 | `plan_stage` | private | ingress and admission | replication.rs |
| 3371-3462 | `plan_v3_stage` | private | ingress and admission | replication.rs |
| 3469-3585 | `plan_v4_stage` | private | ingress and admission | replication.rs |
| 3589-3598 | `close_throttle` | private | ingress and admission | replication.rs |
| 3602-3606 | `pace` | private | ingress and admission | replication.rs |
| 3609-3622 | `try_resync` | private | ingress and admission | replication.rs |
| 3629-3642 | `plan_page` | private | v3 publication (T141d) | replication.rs |
| 3650-3783 | `plan_v3_page` | private | v3 publication (T141d) | replication.rs |
| 3789-3935 | `plan_v4_page` | private | v3 publication (T141d) | replication.rs |
| 3944-3984 | `decide_v3` | private | v3 publication (T141d) | replication.rs |
| 3989-4013 | `decide_v3_pages` | private | v3 publication (T141d) | replication.rs |
| 4017-4095 | `commit_v3` | private | v3 publication (T141d) | replication.rs |
| 4100-4102 | `publish_v3` | private | v3 publication (T141d) | replication.rs |
| 4106-4116 | `publish_v3_with` | private | v3 publication (T141d) | replication.rs |
| 4120-4122 | `heartbeat_for` | private | v3 publication (T141d) | replication.rs |
| 4132-4141 | `take_delivery` | pub | delivery | delivery.rs |
| 4146-4166 | `take_delivery_entries` | pub | delivery | delivery.rs |
| 4173-4202 | `acknowledge_delivery` | pub | delivery | delivery.rs |
| 4206-4215 | `transfer_state` | pub | delivery | delivery.rs |
| 4225-4240 | `take_samples` | pub | samples (T037c) | delivery.rs |
| 4264-4434 | `ingest_move` | pub | lane 1 (T037d) | lane1.rs |
| 4442-4457 | `take_move_receipts` | pub | lane 1 (T037d) | lane1.rs |
| 4461-4471 | `move_duplicate_kind` | private | lane 1 (T037d) | lane1.rs |
| 4477-4518 | `move_duplicate` | private | lane 1 (T037d) | lane1.rs |
| 4524-4560 | `decide_move_window` | private | lane 1 (T037d) | lane1.rs |
| 4563-4570 | `move_slot_actor` | private | lane 1 (T037d) | lane1.rs |
| 4573-4601 | `decide_move_slot` | private | lane 1 (T037d) | lane1.rs |
| 4609-4680 | `decide_move_outcome` | private | lane 1 (T037d) | lane1.rs |
| 4686-4737 | `release_move_receipts` | private | lane 1 (T037d) | lane1.rs |
| 4743-4763 | `project_tick_samples` | private | lane 1 (T037d) | lane1.rs |
| 4768-4887 | `ingest_transfer` | pub | lane 1 (T037d) | transfer.rs |
| 4893-4904 | `cached_status` | pub | lane 1 (T037d) | transfer.rs |
| 4909-4923 | `cached_status_v3` | pub | lane 1 (T037d) | transfer.rs |
| 4931-4944 | `read_captures` | pub | captures | accept.rs |
| 4949-4977 | `read_capture_entries` | pub | captures | accept.rs |
| 4983-5004 | `acknowledge_captures` | pub | captures | accept.rs |
| 5007-5009 | `capture_acknowledged` | pub | captures | accept.rs |
| 5012-5014 | `last_capture` | pub | captures | accept.rs |
| 5026-5044 | `tick` | pub | trusted ops and lifecycle | ops.rs |
| 5057-5062 | `host_action` | pub | trusted ops and lifecycle | ops.rs |
| 5065-5083 | `run_host_action` | private | trusted ops and lifecycle | ops.rs |
| 5091-5096 | `request_mode` | pub | trusted ops and lifecycle | ops.rs |
| 5100-5108 | `request_mode_op` | private | trusted ops and lifecycle | ops.rs |
| 5119-5150 | `awaiting_orders` | pub | trusted ops and lifecycle | ops.rs |
| 5154-5184 | `ai_due` | pub | trusted ops and lifecycle | ops.rs |
| 5199-5230 | `bind_nav_mesh` | pub | navigation and trusted movement (T037a) | movement.rs |
| 5237-5247 | `bind_area_bounds` | pub | navigation and trusted movement (T037a) | movement.rs |
| 5251-5253 | `nav_revision` | pub | navigation and trusted movement (T037a) | movement.rs |
| 5262-5271 | `place` | pub | navigation and trusted movement (T037a) | movement.rs |
| 5282-5296 | `move_to` | pub | navigation and trusted movement (T037a) | movement.rs |
| 5303-5312 | `halt` | pub | navigation and trusted movement (T037a) | movement.rs |
| 5327-5352 | `host_move` | pub | navigation and trusted movement (T037a) | movement.rs |
| 5355-5372 | `host_route` | private | navigation and trusted movement (T037a) | movement.rs |
| 5376-5381 | `is_real_time` | private | navigation and trusted movement (T037a) | ops.rs |
| 5383-5393 | `reserve_host_record` | private | navigation and trusted movement (T037a) | ops.rs |
| 5403-5414 | `complete_host_op` | private | navigation and trusted movement (T037a) | ops.rs |
| 5419-5432 | `finish_host_operation` | private | navigation and trusted movement (T037a) | ops.rs |
| 5435-5454 | `read_events` | private | navigation and trusted movement (T037a) | ops.rs |
| 5458-5476 | `read_host_record` | private | navigation and trusted movement (T037a) | ops.rs |
| 5484-5508 | `finish_host_op` | private | navigation and trusted movement (T037a) | ops.rs |
| 5514-5516 | `engaged` | pub | pause, settings and the turn timer (T141b) | pacing.rs |
| 5519-5521 | `settings` | pub | pause, settings and the turn timer (T141b) | pacing.rs |
| 5530-5547 | `set_settings` | pub | pause, settings and the turn timer (T141b) | pacing.rs |
| 5550-5552 | `paused` | pub | pause, settings and the turn timer (T141b) | pacing.rs |
| 5556-5567 | `pause` | pub | pause, settings and the turn timer (T141b) | pacing.rs |
| 5571-5582 | `unpause` | pub | pause, settings and the turn timer (T141b) | pacing.rs |
| 5594-5633 | `advance` | pub | pause, settings and the turn timer (T141b) | pacing.rs |
| 5643-5729 | `approach_step` | private | pause, settings and the turn timer (T141b) | approach.rs |
| 5733-5738 | `turn_timer_remaining_ms` | pub | pause, settings and the turn timer (T141b) | pacing.rs |
| 5743-5745 | `timer_epoch` | pub(crate) | pause, settings and the turn timer (T141b) | pacing.rs |
| 5749-5760 | `set_paused` | private | pause, settings and the turn timer (T141b) | pacing.rs |
| 5763-5773 | `resume_timer` | private | pause, settings and the turn timer (T141b) | pacing.rs |
| 5775-5779 | `disarm_timer` | private | pause, settings and the turn timer (T141b) | pacing.rs |
| 5784-5787 | `after_commit` | private | pause, settings and the turn timer (T141b) | pacing.rs |
| 5792-5828 | `auto_pause` | private | pause, settings and the turn timer (T141b) | pacing.rs |
| 5833-5861 | `observe_timer` | private | pause, settings and the turn timer (T141b) | pacing.rs |
| 5865-5883 | `expire_timer` | private | pause, settings and the turn timer (T141b) | pacing.rs |
| 5887-5889 | `save_checkpoint` | pub | pause, settings and the turn timer (T141b) | pacing.rs |
| 5895-5916 | `shutdown` | pub | pause, settings and the turn timer (T141b) | pacing.rs |
| 5926-5949 | `issue_resume_ticket` | pub | reconnect grace (T025b) | reconnect.rs |
| 5964-6015 | `begin_grace` | pub | reconnect grace (T025b) | reconnect.rs |
| 6019-6024 | `grace_deadline` | pub | reconnect grace (T025b) | reconnect.rs |
| 6041-6242 | `resume_peer` | pub | reconnect grace (T025b) | reconnect.rs |
| 6251-6260 | `check_frame` | pub | reconnect grace (T025b) | reconnect.rs |
| 6264-6274 | `sweep_graces` | private | reconnect grace (T025b) | reconnect.rs |
| 6279-6281 | `resumable_kind` | private | reconnect grace (T025b) | reconnect.rs |
| 6285-6344 | `plan_resume_snapshot` | private | reconnect grace (T025b) | reconnect.rs |
| 6348-6411 | `commit_resume_snapshot` | private | reconnect grace (T025b) | reconnect.rs |

Boundary notes: `check_time` (1596-1602) is under no section comment but falls in R5 bindings range `R5:133` (`1565-2060`). `commit_accepted` (2887-2929) is in both R5 admission `2060-2905` and accept `2856-3210`; assigned `accept.rs` from `R5:136` (`commit, capture, room, host records`). `chunk_frames` and `state_frames` (3211-3236) are assigned `accept.rs` by the `2856-3210` range (`R5:136`). `save_checkpoint` (5887-5889) and `shutdown` (5895-5916) are inside R5 pacing range `5702-5887` (`R5:142`) though R5's prose map (`R5:100`) lists `5856-5895 save_checkpoint, shutdown` separately. No method other than `quest_count` lacks an R5 range/name; no row is marked `undecided` except `quest_count`.

## 4. Cross-area calls

All paths in this section are relative to `crates/crpg-server/src/` (`host.rs`, `host/ai.rs`, `host/pages.rs`, `host/tests/*.rs`). Method calls were found by matching `self.<name>(`, `Self::<name>(`, `Host::<name>(` and `host.<name>(` in `host.rs` and the child/test files, ignoring comment lines. Private methods with no caller outside their own R5 area and no test/child caller stay private to their new module. Private methods marked here become `pub(super)` when moved (except `assemble`, which stays in `host.rs`).

### 4a. Private methods needing `pub(super)` (external callers exist)

| Private method | R5 area | Callers in other areas (`host.rs:line`, method) | Calls from other files |
|---|---|---|---|
| `turn_approach` | approach.rs | `host.rs:2424` (`admit`) | — |
| `check_time` | bindings.rs | `host.rs:2105` (`ingest`); `host.rs:2151` (`pump`); `host.rs:4273` (`ingest_move`); `host.rs:4777` (`ingest_transfer`); `host.rs:5534` (`set_settings`); `host.rs:5560` (`pause`); `host.rs:5575` (`unpause`); `host.rs:5598` (`advance`); `host.rs:5968` (`begin_grace`); `host.rs:6049` (`resume_peer`) | — |
| `fence` | bindings.rs | `host.rs:2350` (`admit`); `host.rs:4020` (`commit_v3`); `host.rs:4068` (`commit_v3`); `host.rs:4340` (`ingest_move`) | — |
| `commit_accepted` | accept.rs | `host.rs:2533` (`admit`); `host.rs:2630` (`admit`) | `host/tests/g03_host_records.rs:207` |
| `receipt_template_len` | accept.rs | `host.rs:2848` (`commit_rejection`) | — |
| `accepted_room` | accept.rs | `host.rs:2484` (`admit`) | `host/tests/g03_host_records.rs:392`; `host/tests/g03_host_records.rs:397`; `host/tests/g04_event_pages.rs:98`; `host/tests/g04_event_pages.rs:104`; `host/tests/g04_event_pages.rs:106`; `host/tests/g04_event_pages.rs:121`; `host/tests/g04_event_pages.rs:129`; `host/tests/g04_event_pages.rs:131`; `host/tests/g05_v3_outbox.rs:569`; `host/tests/g05_v3_outbox.rs:574`; `host/tests/g05_v3_outbox.rs:576` |
| `room` | accept.rs | `host.rs:1656` (`bind`); `host.rs:2031` (`set_grants`); `host.rs:2682` (`reject`); `host.rs:2737` (`cache_hit`); `host.rs:3615` (`try_resync`) | — |
| `room_for` | accept.rs | `host.rs:3977` (`decide_v3`); `host.rs:4382` (`ingest_move`); `host.rs:4499` (`move_duplicate`) | `host/tests/g14_samples_egress.rs:83`; `host/tests/g14_samples_egress.rs:90`; `host/tests/g14_samples_egress.rs:107`; `host/tests/g18_move_round_survivors.rs:323`; `host/tests/g18_move_round_survivors.rs:330`; `host/tests/g18_move_round_survivors.rs:338` |
| `chunk_frames` | accept.rs | `host.rs:2030` (`set_grants`) | — |
| `state_frames` | accept.rs | `host.rs:1655` (`bind`); `host.rs:3614` (`try_resync`) | — |
| `stage_snapshot` | replication.rs | `host.rs:2002` (`set_grants`); `host.rs:4870` (`ingest_transfer`) | `host/tests/g18_move_round_survivors.rs:401` |
| `host_input` | replication.rs | — | `host/tests/g05_v3_outbox.rs:387`; `host/tests/g06_v3_survivors.rs:144`; `host/tests/g06_v3_survivors.rs:149`; `host/tests/g06_v3_survivors.rs:154` |
| `plan_stage` | replication.rs | `host.rs:1764` (`bind_v3_peer`); `host.rs:1815` (`bind_v4_peer`); `host.rs:2059` (`set_v3_grants`); `host.rs:4875` (`ingest_transfer`); `host.rs:6130` (`resume_peer`); `host.rs:6220` (`resume_peer`) | — |
| `plan_v4_stage` | replication.rs | — | `host/tests/g12_plan_v4_stage.rs:10` |
| `close_throttle` | replication.rs | `host.rs:2688` (`reject`); `host.rs:2734` (`cache_hit`) | — |
| `pace` | replication.rs | `host.rs:4134` (`take_delivery`); `host.rs:4151` (`take_delivery_entries`) | `host/tests/g05_v3_outbox.rs:88`; `host/tests/g05_v3_outbox.rs:109`; `host/tests/g05_v3_outbox.rs:122`; `host/tests/g05_v3_outbox.rs:234`; `host/tests/g06_v3_survivors.rs:31`; `host/tests/g06_v3_survivors.rs:39`; `host/tests/g06_v3_survivors.rs:46`; `host/tests/g06_v3_survivors.rs:52`; `host/tests/g14_samples_egress.rs:300`; `host/tests/g14_samples_egress.rs:306`; `host/tests/g18_move_round_survivors.rs:360`; `host/tests/g18_move_round_survivors.rs:384` |
| `try_resync` | replication.rs | `host.rs:2016` (`set_grants`); `host.rs:4133` (`take_delivery`); `host.rs:4150` (`take_delivery_entries`) | — |
| `plan_v4_page` | replication.rs | — | `host/tests/g11_move_gaps.rs:99`; `host/tests/g13_plan_v4_survivors.rs:248`; `host/tests/g13_plan_v4_survivors.rs:262`; `host/tests/g13_plan_v4_survivors.rs:279`; `host/tests/g13_plan_v4_survivors.rs:295`; `host/tests/g13_plan_v4_survivors.rs:316`; `host/tests/g13_plan_v4_survivors.rs:324` |
| `decide_v3_pages` | replication.rs | `host.rs:3037` (`capture_accepted`) | — |
| `commit_v3` | replication.rs | `host.rs:3091` (`capture_accepted`) | — |
| `publish_v3` | replication.rs | `host.rs:1871` (`set_position_withheld`); `host.rs:1905` (`set_fact_grants`); `host.rs:1922` (`set_pause_rights`); `host.rs:2056` (`set_v3_grants`); `host.rs:2087` (`set_control`); `host.rs:5545` (`set_settings`); `host.rs:5565` (`pause`); `host.rs:5580` (`unpause`) | `host/tests/g07_v3_codes_fencing.rs:456`; `host/tests/g07_v3_codes_fencing.rs:479`; `host/tests/g08_v3_review_survivors.rs:49`; `host/tests/g08_v3_review_survivors.rs:53`; `host/tests/g08_v3_review_survivors.rs:67`; `host/tests/g08_v3_review_survivors.rs:87`; `host/tests/g08_v3_review_survivors.rs:102`; `host/tests/g08_v3_review_survivors.rs:107`; `host/tests/g08_v3_review_survivors.rs:134`; `host/tests/g11_move_gaps.rs:134`; `host/tests/g13_plan_v4_survivors.rs:211` |
| `publish_v3_with` | replication.rs | `host.rs:5427` (`finish_host_operation`); `host.rs:5492` (`finish_host_op`) | — |
| `heartbeat_for` | replication.rs | `host.rs:5427` (`finish_host_operation`); `host.rs:5492` (`finish_host_op`) | — |
| `decide_move_window` | lane1.rs | `host.rs:5602` (`advance`) | — |
| `release_move_receipts` | lane1.rs | — | `host/tests/g15_move_survivors.rs:159`; `host/tests/g15_move_survivors.rs:191` |
| `project_tick_samples` | lane1.rs | `host.rs:5042` (`tick`) | — |
| `run_host_action` | ops.rs | `host.rs:5874` (`expire_timer`) | — |
| `request_mode_op` | ops.rs | `host.rs:5624` (`advance`) | — |
| `host_route` | movement.rs | — | `host/ai.rs:424`; `host/ai.rs:462`; `host/ai.rs:474` |
| `reserve_host_record` | ops.rs | `host.rs:5335` (`host_move`) | `host/tests/g03_host_records.rs:243`; `host/tests/g03_host_records.rs:245`; `host/tests/g03_host_records.rs:269`; `host/tests/g03_host_records.rs:271`; `host/tests/g03_host_records.rs:275`; `host/tests/g03_host_records.rs:277` |
| `complete_host_op` | ops.rs | `host.rs:5350` (`host_move`) | — |
| `finish_host_operation` | ops.rs | `host.rs:2922` (`commit_accepted`) | — |
| `read_events` | ops.rs | — | `host/pages.rs:52` |
| `read_host_record` | ops.rs | — | `host/tests/g03_host_records.rs:126` |
| `finish_host_op` | ops.rs | — | `host/tests/g03_host_records.rs:113`; `host/tests/g03_host_records.rs:128`; `host/tests/g08_v3_review_survivors.rs:185` |
| `approach_step` | approach.rs | `host.rs:5605` (`advance`) | — |
| `set_paused` | pacing.rs | `host.rs:2619` (`admit`) | — |
| `resume_timer` | pacing.rs | `host.rs:2625` (`admit`) | — |
| `after_commit` | pacing.rs | `host.rs:2898` (`commit_accepted`); `host.rs:5423` (`finish_host_operation`) | — |
| `expire_timer` | pacing.rs | — | `host/tests/g10_throttle_survivors.rs:106` |
| `sweep_graces` | reconnect.rs | `host.rs:1643` (`bind`); `host.rs:1753` (`bind_v3_peer`); `host.rs:1797` (`bind_v4_peer`); `host.rs:2153` (`pump`) | — |

Count: 41 private methods. `assemble` (host.rs:1094-1128) is private and stays in `host.rs`.

### 4b. Private methods with no external caller (stay private to their R5 module)

- bindings.rs: `bind`, `session_epoch`, `blank_session`, `set_v3_grants`
- admission.rs: `release_ingress`, `restage_front`, `decode`, `canonical`, `admit`, `reject`, `cache_hit`, `receipt_frame`, `commit_rejection`
- accept.rs: `capture_accepted`
- replication.rs: `plan_v3_stage`, `plan_page`, `plan_v3_page`, `decide_v3`
- lane1.rs: `move_duplicate_kind`, `move_duplicate`, `move_slot_actor`, `decide_move_slot`, `decide_move_outcome`
- ops.rs: `is_real_time`
- pacing.rs: `disarm_timer`, `auto_pause`, `observe_timer`
- reconnect.rs: `resumable_kind`, `plan_resume_snapshot`, `commit_resume_snapshot`

## 5. Private fields

`Host` (`host.rs:1023-1071`) has 31 fields, all private (no field has `pub`):

| Field | Line | Field | Line | Field | Line |
|---|---|---|---|---|---|
| `config` | 1024 | `history` | 1025 | `closed` | 1026 |
| `last_now_ms` | 1027 | `next_handle` | 1028 | `sessions` | 1029 |
| `graces` | 1032 | `ingress` | 1033 | `ingress_bytes` | 1034 |
| `egress_bytes` | 1035 | `executions` | 1036 | `last_combat_error` | 1037 |
| `captures` | 1038 | `capture_lens` | 1039 | `capture_bytes` | 1040 |
| `capture_acknowledged` | 1041 | `last_capture` | 1042 | `ingress_caps` | 1043 |
| `egress_caps` | 1044 | `rates` | 1045 | `settings` | 1046 |
| `paused` | 1047 | `timer` | 1048 | `timer_epoch` | 1049 |
| `nav` | 1052 | `ai_turn` | 1055 | `engaged` | 1058 |
| `approaches` | 1061 | `next_move_order` | 1064 | `pages` | 1067 |
| `page_runs` | 1070 |  |  |  |  |

Fields touched by `impl Host` methods in `host.rs`, grouped by the R5 area of section 3 (union of `self.<field>` accesses in each method):

| R5 area / existing child | Fields touched |
|---|---|
| stays in host.rs | `config`, `history`, `closed`, `last_now_ms`, `sessions`, `graces`, `ingress`, `executions`, `last_combat_error`, `captures`, `pages`, `page_runs` |
| read.rs | `history`, `closed`, `sessions` |
| approach.rs | `history`, `closed`, `sessions`, `nav`, `approaches` |
| bindings.rs | `config`, `history`, `closed`, `last_now_ms`, `next_handle`, `sessions`, `graces`, `egress_bytes`, `egress_caps`, `rates` |
| admission.rs | `config`, `history`, `closed`, `last_now_ms`, `sessions`, `ingress`, `ingress_bytes`, `egress_bytes`, `last_combat_error`, `ingress_caps`, `paused`, `nav`, `approaches`, `next_move_order` |
| accept.rs | `config`, `history`, `sessions`, `egress_bytes`, `executions`, `captures`, `capture_lens`, `capture_bytes`, `capture_acknowledged`, `last_capture`, `egress_caps`, `pages` |
| replication.rs | `history`, `sessions`, `egress_bytes`, `egress_caps`, `settings`, `paused`, `timer_epoch` |
| delivery.rs | `sessions`, `egress_bytes`, `egress_caps` |
| lane1.rs | `history`, `closed`, `last_now_ms`, `sessions`, `ingress`, `ingress_bytes`, `egress_bytes`, `ingress_caps`, `egress_caps`, `nav`, `approaches`, `next_move_order` |
| transfer.rs | `closed`, `last_now_ms`, `sessions`, `egress_bytes`, `egress_caps` |
| ops.rs | `history`, `closed`, `captures`, `capture_lens`, `capture_bytes`, `last_capture`, `engaged`, `pages` |
| movement.rs | `history`, `closed`, `nav` |
| pacing.rs | `history`, `closed`, `last_now_ms`, `sessions`, `graces`, `ingress_bytes`, `egress_bytes`, `settings`, `paused`, `timer`, `timer_epoch`, `engaged` |
| reconnect.rs | `history`, `closed`, `last_now_ms`, `sessions`, `graces`, `ingress`, `ingress_bytes`, `egress_bytes`, `egress_caps` |
| `host/ai.rs` (existing child) | `closed` (92), `history` (108, 216, 252), `engaged` (153), `ai_turn` (188, 200, 210), `nav` (217, 253) |
| `host/pages.rs` (existing child) | `history` (53, 75, 93, 97, 103), `pages` (72, 90), `page_runs` (109, 110, 112) |

`ai_turn` is the only field not touched by any `impl Host` method in `host.rs`: it is initialized at `host.rs:1121`, and read/written only by `host/ai.rs:188,200,210`.

Private fields read by `host/*.rs` today (facts, no widening needed: child modules can read the parent's private fields): `host/ai.rs` reads `closed` (:92), `history` (:108, :216, :252), `engaged` (:153), `ai_turn` (:188, :200, :210), `nav` (:217, :253); `host/pages.rs` reads `history` (:53, :75, :93, :97, :103), `pages` (:72, :90), `page_runs` (:109, :110, :112). No other `host/*.rs` file reads a `Host` field.

## 6. Stale doc comments and every `host.rs` mention

Grep command: `grep -rn "host\.rs" crates/ docs/ tools/` (before this file existed) returned 241 matching lines in 44 files. Statuses: `STALE` = the claim/line number/location is wrong now (T177 moved tests and free functions, shrinking `host.rs` to 6,415 lines); `CURRENT` = still true at this base commit; `HISTORICAL` = past-tense log/snapshot/design note not claiming a current location. All lines are quoted verbatim (leading/trailing whitespace stripped).

### 6a. The nine stale "unit test in `src/host.rs`" test files

ADR row F0d-2 says "the nine stale 'unit test in `src/host.rs`' doc comments"; at this base commit there are 9 test files with that claim, across 10 lines (two in `host_ops.rs`):

- `crates/crpg-server/tests/host_ops.rs:5` — STALE (T177 moved the tests to `src/host/tests/`): //! `src/host.rs`; later parts add the pause, v3 and timer cases.)
- `crates/crpg-server/tests/host_ops.rs:612` — STALE (T177 moved the tests to `src/host/tests/`): /// `validate_action` runs the same checks; `src/host.rs` has a unit test.)
- `crates/crpg-server/tests/host_pause.rs:5` — STALE (T177 moved the tests to `src/host/tests/`): //! B-8 are unit tests in `src/host.rs`: neither is reachable through the
- `crates/crpg-server/tests/host_reconnect_v4.rs:3` — STALE (T177 moved the tests to `src/host/tests/`): //! H-1 to H-6, tests V1 to V6; U1 is a unit test in `src/host.rs`).
- `crates/crpg-server/tests/host_records.rs:3` — STALE (T177 moved the tests to `src/host/tests/`): //! in `src/host.rs` and `src/checkpoint.rs`.)
- `crates/crpg-server/tests/host_v3_publish.rs:2` — STALE (T177 moved the tests to `src/host/tests/`): //! D5, D13 and D14 are the unit tests in `src/host.rs`): v3 publication, public
- `crates/crpg-server/tests/host_v3_session.rs:2` — STALE (T177 moved the tests to `src/host/tests/`): //! pacing unit test in `src/host.rs`, with the staging-bound cases beside it):
- `crates/crpg-server/tests/host_v3_timing.rs:2` — STALE (T177 moved the tests to `src/host/tests/`): //! in `src/host.rs`): v3 timing, public API only.
- `crates/crpg-server/tests/host_v4_move.rs:2` — STALE (T177 moved the tests to `src/host/tests/`): //! test in `src/host.rs`): the turn-based `DeclareMove`, its retry, and the
- `crates/crpg-server/tests/host_v4_session.rs:2` — STALE (T177 moved the tests to `src/host/tests/`): //! are the unit tests in `src/host_v4.rs` and `src/host.rs`): protocol v4

`crates/crpg-server/tests/host_reconnect.rs:1` also mentions `host.rs`, but not as a unit-test location; it is listed in §6b.

### 6b. Every `host.rs` mention in `crates/`, `docs/`, `tools/`

- `crates/crpg-server/AGENTS.md:87` — STALE (T177 moved the two projection helpers to `src/host/frames.rs`) — and the two projection helpers are private in `src/host.rs` and `src/host_v4.rs`.
- `crates/crpg-server/AGENTS.md:93` — CURRENT at base; F0d-2 moves the named code — `src/host.rs`.
- `crates/crpg-server/AGENTS.md:132` — CURRENT at base; F0d-2 moves the named code — private in `src/host.rs`.
- `crates/crpg-server/AGENTS.md:159` — CURRENT at base; F0d-2 moves the named code — The `engaged` latch is private in `src/host.rs`; `legal_orders` is a second
- `crates/crpg-server/AGENTS.md:166` — CURRENT at base; F0d-2 moves the named code — are private in `src/host.rs`. `approach_orders` is a third read beside
- `crates/crpg-server/AGENTS.md:171` — CURRENT at base; F0d-2 moves the named code — are private in `src/host.rs`. `approach_intents` is a fourth read beside
- `crates/crpg-server/AGENTS.md:178` — CURRENT at base; F0d-2 moves the named code — private in `src/host.rs` and `src/host/pages.rs`; `crpg_script` types are named
- `crates/crpg-server/AGENTS.md:728` — CURRENT — helpers that `quic.rs` imports through `host.rs`'s `pub(crate) use`).
- `crates/crpg-server/AGENTS.md:729` — CURRENT — - `#[cfg(test)] mod tests;` must stay the last item of `host.rs`: the source
- `crates/crpg-server/AGENTS.md:731` — CURRENT — the rest of `host.rs` from the scan.
- `crates/crpg-server/AGENTS.md:751` — STALE (historical log; tests now in `src/host/tests/`) — - 2026-11-17 (UTC) · opencode-go/muse-spark-1.3-contributor + T037b · Recorded fix round 3b's six `host.rs` unit tests for the surviving mutants (s11, b07, w09, p12, p22, p24) and the b03/p06 equivalence reports, so the contract knows the suite pins the multi-frame staging count, the handle sentinel, per-session withheld publication, 256-op chunking, empty-page capture and the page `event_seq` sentinel.
- `crates/crpg-server/src/host/frames.rs:1` — CURRENT (origin/module note) — //! Frame encoding, staging commits and egress pacing helpers (F0d-1: moved out of `host.rs`, text unchanged).
- `crates/crpg-server/src/host/grants.rs:1` — CURRENT (origin/module note) — //! Grant normalization, narrowing tests, lookup and entity mapping (F0d-1: moved out of `host.rs`, text unchanged).
- `crates/crpg-server/src/host/peer_view.rs:1` — CURRENT (origin/module note) — //! `PeerView` projection and widening ops over one peer's grants (F0d-1: moved out of `host.rs`, text unchanged).
- `crates/crpg-server/src/host/receipts.rs:1` — CURRENT (origin/module note) — //! Receipt codes, throttle accounting and retry-cache helpers (F0d-1: moved out of `host.rs`, text unchanged).
- `crates/crpg-server/src/host/records.rs:1` — CURRENT (origin/module note) — //! Host record and captured outcome builders (F0d-1: moved out of `host.rs`, text unchanged).
- `crates/crpg-server/src/host/resolve.rs:1` — CURRENT (origin/module note) — //! Intent resolution, authority checks and lane-1 reset helpers (F0d-1: moved out of `host.rs`, text unchanged).
- `crates/crpg-server/src/host/tests/mod.rs:1` — CURRENT (origin/module note) — //! Unit tests of `host.rs`, one child file per group (F0d-1).
- `crates/crpg-server/src/host_v3.rs:9` — CURRENT now; goes stale after F0d-2 (ledgers move with impl areas) — //! `host.rs`.
- `crates/crpg-server/tests/host_ops.rs:5` — STALE (test claim) — //! `src/host.rs`; later parts add the pause, v3 and timer cases.)
- `crates/crpg-server/tests/host_ops.rs:612` — STALE (T177 moved tests to `src/host/tests/`) — /// `validate_action` runs the same checks; `src/host.rs` has a unit test.)
- `crates/crpg-server/tests/host_pause.rs:5` — STALE (T177 moved tests to `src/host/tests/`) — //! B-8 are unit tests in `src/host.rs`: neither is reachable through the
- `crates/crpg-server/tests/host_reconnect.rs:1` — CURRENT (module title, no test-location claim) — //! T025b-i acceptance suite: authenticated reconnect grace (`host.rs`).
- `crates/crpg-server/tests/host_reconnect_v4.rs:3` — STALE (T177 moved tests to `src/host/tests/`) — //! H-1 to H-6, tests V1 to V6; U1 is a unit test in `src/host.rs`).
- `crates/crpg-server/tests/host_records.rs:3` — STALE (test claim) — //! in `src/host.rs` and `src/checkpoint.rs`.)
- `crates/crpg-server/tests/host_v3_publish.rs:2` — STALE (T177 moved tests to `src/host/tests/`) — //! D5, D13 and D14 are the unit tests in `src/host.rs`): v3 publication, public
- `crates/crpg-server/tests/host_v3_session.rs:2` — STALE (T177 moved tests to `src/host/tests/`) — //! pacing unit test in `src/host.rs`, with the staging-bound cases beside it):
- `crates/crpg-server/tests/host_v3_timing.rs:2` — STALE (test claim) — //! in `src/host.rs`): v3 timing, public API only.
- `crates/crpg-server/tests/host_v4_move.rs:2` — STALE (test claim) — //! test in `src/host.rs`): the turn-based `DeclareMove`, its retry, and the
- `crates/crpg-server/tests/host_v4_session.rs:2` — STALE (T177 moved tests to `src/host/tests/`) — //! are the unit tests in `src/host_v4.rs` and `src/host.rs`): protocol v4
- `crates/crpg-server/tests/run_source_rules.rs:29` — CURRENT (fence/current file) — "host.rs",
- `crates/crpg-server/tests/run_source_rules.rs:209` — CURRENT (fence/current file) — /// T177 B-1, B-6: `host.rs` ends with its test-module declaration, so the
- `crates/crpg-server/tests/run_source_rules.rs:213` — CURRENT (fence/current file) — let text = fs::read_to_string(src_root().join("host.rs")).expect("reads host.rs");
- `crates/crpg-server/tests/run_source_rules.rs:222` — CURRENT (fence/current file) — assert!(count >= 2, "host.rs has its test declarations");
- `docs/adr/0021-authoritative-host-capture.md:122` — STALE (old line refs) — (`crates/crpg-server/src/host.rs:1141–1202`). There is still no negotiation
- `docs/adr/0026-quic-host-adapter.md:97` — HISTORICAL (path mention) — `crates/crpg-server/src/host.rs`.
- `docs/adr/0029-kernel-range-and-time-model.md:58` — STALE (old line refs) — `Host::tick` (`crpg-server/src/host.rs:1553`); there is no RT policy, no
- `docs/adr/0029-kernel-range-and-time-model.md:556` — STALE (old line refs) — `crates/crpg-server/src/host.rs:4543–4549`, `host/ai.rs:144–154`), so a party
- `docs/adr/0033-godot-bridge.md:20` — STALE (old line refs) — (`crates/crpg-server/src/host.rs:524`, `crates/crpg-server/AGENTS.md:69`).
- `docs/adr/0033-godot-bridge.md:83` — STALE (old line refs) — refuses a non-empty journal (`crates/crpg-server/src/host.rs:561`).
- `docs/adr/0033-godot-bridge.md:126` — STALE (old line refs) — (`crates/crpg-server/src/host.rs:1950`). `_physics_process` is not used.
- `docs/adr/0033-godot-bridge.md:199` — STALE (old line refs) — disclosure rules accept it (`crates/crpg-server/src/host.rs:2230`), so a kept
- `docs/adr/0036-movement-and-navigation.md:628` — STALE (old line refs) — (`crates/crpg-server/src/host.rs:4061–4068`). No host operation closes a
- `docs/adr/0039-crpg-range-and-scope.md:587` — STALE (old line refs) — (`crpg-server/src/host.rs:904`) as the extension point. Test (AT18): an id
- `docs/adr/0039-crpg-range-and-scope.md:670` — STALE (old line refs) — (`host.rs:2507–2512`; R2 F7).
- `docs/adr/0039-crpg-range-and-scope.md:791` — STALE (old line refs) — | Session | page binding, kept page runs, approaches, turn timer, grants and seats, AI pacing (`host.rs:1021–1045`) | no | no | one host lifetime |
- `docs/adr/0039-crpg-range-and-scope.md:829` — STALE (old line refs) — holds one `HistoryWorld` (`host.rs:1000`).
- `docs/adr/0039-crpg-range-and-scope.md:874` — STALE (old line refs) — today's `history_hash` of that area (`host.rs:1158`).
- `docs/adr/0039-crpg-range-and-scope.md:881` — STALE (old line refs) — (`Host::quest_state`, `host.rs:1192–1193`; `host/pages.rs`;
- `docs/adr/0039-crpg-range-and-scope.md:1117` — STALE (old line refs) — unbound (`host.rs:1100–1125`), and T168 assigned the rebind to the embedding
- `docs/adr/0039-crpg-range-and-scope.md:1123` — STALE (old line refs) — (`host.rs:1165–1169`). So the definition does not lend one interpreter:
- `docs/adr/0039-crpg-range-and-scope.md:1218` — STALE (old line refs) — - The settings preset (`single_player` or `multiplayer`, `host.rs:513`,
- `docs/adr/0039-crpg-range-and-scope.md:1788` — HISTORICAL (T177 row; move completed) — | F0d-1 | **Host split, part 1** (R5 §1.2): move `host.rs`'s inline tests to `host/tests/` and move the free functions and `PeerView` out (about 6,900 lines moved) | C | `crpg-server` | — (eases every server row) | S0a |
- `docs/adr/0039-crpg-range-and-scope.md:1789` — CURRENT (F0d-2 row; this task) — | F0d-2 | **Host split, part 2**: the `impl Host` sections into child files by area (admission, command handling, replication, capture, runner; R5 table 1.2), `pub(super)` never `pub(crate)`; a file map in `docs/architecture/crpg-server.md`; the nine stale "unit test in `src/host.rs`" doc comments listed and fixed | C | `crpg-server` | — | F0d-1 |
- `docs/architecture/crpg-server.md:1677` — STALE (historical log; tests now in `src/host/tests/`) — - 2026-11-17 (UTC) · opencode-go/muse-spark-1.3-contributor + T037b · Noted fix round 3b's six `host.rs` unit tests for the surviving mutants (s11, b07, w09, p12, p22, p24) and the b03/p06 equivalence reports, so the doc records how the suite pins the multi-frame staging count, the handle sentinel, per-session withheld publication, 256-op chunking, empty-page capture and the page `event_seq` sentinel.
- `docs/design/T024h/draft-beam.md:24` — HISTORICAL (design draft path mention) — - `crates/crpg-server/src/host.rs`, `crates/crpg-server/src/quic.rs`,
- `docs/design/T024h/draft-beam.md:40` — STALE (old draft line refs) — starts at 1 in `Host::bind_peer` (`host.rs:641` neighbourhood) and is
- `docs/design/T024h/draft-beam.md:43` — STALE (old draft line refs) — (`host.rs:707`) stops resetting `next_event_seq = 1`; it keeps the
- `docs/design/T024h/draft-beam.md:44` — STALE (old draft line refs) — current counter and uses `Session::last_event_seq()` (`host.rs:395-397`)
- `docs/design/T024h/draft-beam.md:60` — STALE (old draft line refs) — (`host.rs:1423-1431`) returns them in capture order.
- `docs/design/T024h/draft-beam.md:67` — HISTORICAL (design draft path mention) — - `crates/crpg-server/src/host.rs` — session fields, `bind_peer`, `set_grants`,
- `docs/design/T024h/draft-beam.md:126` — STALE (old draft line refs) — // ... existing fields (host.rs:355-379) ...
- `docs/design/T024h/draft-beam.md:138` — STALE (old draft line refs) — Lane0(LoggedFrame),          // existing LoggedFrame (host.rs:348-353)
- `docs/design/T024h/draft-beam.md:144` — STALE (old draft line refs) — (`host.rs:1676`) is split into `push_lane0` (keeps the `event_seq` assert
- `docs/design/T024h/draft-beam.md:145` — STALE (old draft line refs) — and `next_event_seq` increment at `host.rs:1682-1686`) and `push_transfer`
- `docs/design/T024h/draft-beam.md:146` — STALE (old draft line refs) — (no seq). `take_delivery` (`host.rs:1423`) flattens `DeliveryItem` to bytes.
- `docs/design/T024h/draft-beam.md:147` — STALE (old draft line refs) — `acknowledge_delivery` (`host.rs:1436`) pops `Lane0` items with
- `docs/design/T024h/draft-beam.md:156` — STALE (old draft line refs) — `Host::bind_peer` (alongside `next_event_seq = 1`, `host.rs:641`) and
- `docs/design/T024h/draft-beam.md:177` — STALE (old draft line refs) — by `unbind_peer`/`fence` (`host.rs:662-670`); a new binding mints a fresh
- `docs/design/T024h/draft-beam.md:187` — STALE (old draft line refs) — // never-reused NetId set from plan_map, host.rs:1796-1822)
- `docs/design/T024h/draft-beam.md:221` — STALE (old draft line refs) — `plan_map`, `host.rs:1796-1822`) appear.
- `docs/design/T024h/draft-beam.md:227` — STALE (old draft line refs) — `session.map` (`host.rs:2024-2026` pattern) drops undisclosed actives.
- `docs/design/T024h/draft-beam.md:229` — STALE (old draft line refs) — entity's health; `PeerView::health` (`host.rs:1994-2003`) already gates on
- `docs/design/T024h/draft-beam.md:232` — STALE (old draft line refs) — `base_tick` is `self.server_tick()` (`host.rs:527`); `cursor` is
- `docs/design/T024h/draft-beam.md:233` — STALE (old draft line refs) — `session.last_event_seq()` (`host.rs:395-397`).
- `docs/design/T024h/draft-beam.md:250` — STALE (old draft line refs) — (`room`, `host.rs:1370`). If no room, return `Err(HostError::QueueFull)`
- `docs/design/T024h/draft-beam.md:292` — STALE (old draft line refs) — pending and `try_resync` stages it later, matching `host.rs:709-710`).
- `docs/design/T024h/draft-beam.md:300` — STALE (old draft line refs) — Today (`host.rs:699-712`): narrowing sets grants/map, subtracts `log_bytes`,
- `docs/design/T024h/draft-beam.md:353` — STALE (old draft line refs) — - `Host::pump` (`host.rs:807`) is unchanged in structure: it still drains
- `docs/design/T024h/draft-beam.md:361` — STALE (old draft line refs) — - `commit_accepted` (`host.rs:1181`) and `commit_rejection` (`host.rs:1143`)
- `docs/design/T024h/draft-beam.md:364` — STALE (old draft line refs) — `accepted_room` (`host.rs:1341`) and `room` (`host.rs:1370`) must include
- `docs/design/T024h/draft-beam.md:373` — STALE (old draft line refs) — and `read_captures`/`acknowledge_captures` (`host.rs:1483`, `:1517`) are
- `docs/design/T024h/draft-beam.md:379` — STALE (old draft line refs) — - `save_checkpoint` (`host.rs:1564`) and `load_checkpoint` are unchanged;
- `docs/design/T024h/draft-beam.md:387` — HISTORICAL (design draft path mention) — - `pump` phase 5 (`host.rs`-adjacent, `quic.rs` phase 5) already calls
- `docs/design/T024h/draft-beam.md:399` — STALE (old draft line refs) — `Host::bind_peer` (`host.rs:641`). Proven by:
- `docs/design/T024h/draft-beam.md:405` — STALE (old draft line refs) — (`host.rs:707`); cursor = `Session::last_event_seq()` (`host.rs:395-397`).
- `docs/design/T024h/draft-beam.md:439` — STALE (old draft line refs) — (`host.rs:1341`, `:1370`) and the cancel-and-resnapshot path in
- `docs/design/T024h/draft-beam.md:555` — STALE (old draft line refs) — (`host.rs:1423`, `:1436`) stay consistent; leaving it stale would re-send
- `docs/design/T024h/draft-beam.md:580` — STALE (old draft line refs) — capture records keyed by `(generation, event_seq)` (`host.rs:1260`)
- `docs/design/T024h/draft-beam.md:586` — HISTORICAL (design draft path mention) — - 2026-10-25 (UTC) · opencode-go/beam-free + T024h draft · Drafted the server sender/host and seamless-narrowing contract (TransferId allocation, filtered body builder, cutover order, cancel-before-supersede, narrowed snapshot replacing the event_seq reset, pump/capture hooks, eight numbered requirements, test list with independent oracle, and boundary list), citing host.rs/quic.rs/net signatures.
- `docs/design/T024h/draft-deepseek.md:22` — STALE (old draft line refs) — (`crates/crpg-server/src/host.rs:373-378`); `LoggedFrame` is
- `docs/design/T024h/draft-deepseek.md:23` — STALE (old draft line refs) — `{ event_seq, bytes }` (`host.rs:348-353`).
- `docs/design/T024h/draft-deepseek.md:24` — STALE (old draft line refs) — 2. Narrowing in `Host::set_grants` (`host.rs:699-712`) clears the log, bumps
- `docs/design/T024h/draft-deepseek.md:33` — STALE (old draft line refs) — (`host.rs:1215`, `:1075`, `:1356`), so the fresh state repairs the gap.
- `docs/design/T024h/draft-deepseek.md:35` — STALE (old draft line refs) — `event_seq <= through` (`host.rs:1449-1461`); the adapter acks
- `docs/design/T024h/draft-deepseek.md:38` — STALE (old draft line refs) — (`host.rs:2032-2054`), `health` (`:1994-2003`), `turn` (`:2017-2028`), map
- `docs/design/T024h/draft-deepseek.md:118` — STALE (old draft line refs) — (`host.rs:1341-1367`) and a pending snapshot that cannot be staged stops the
- `docs/design/T024h/draft-deepseek.md:134` — STALE (old draft line refs) — private `generation` (`host.rs:377`, `:706`, `:1071`, `:1260`) — recommended
- `docs/design/T024h/draft-deepseek.md:141` — HISTORICAL (design draft path mention) — decodes `TransferUp` in `host.rs` — recommended. (b) Decode in `quic.rs` and
- `docs/design/T024h/draft-deepseek.md:225` — STALE (old draft line refs) — Met by deleting every `resync_pending` skip (`host.rs:1075`, `:1215`, `:1356`),
- `docs/design/T024h/draft-deepseek.md:330` — STALE (old draft line refs) — `cache_hit` re-stages only while `ordinal > delivered` (`host.rs:1071-1073`).
- `docs/design/T024h/draft-deepseek.md:337` — STALE (old draft line refs) — precedence and `plan_map` (`host.rs:688-698`, `:693-698`); install grants and
- `docs/design/T024h/draft-deepseek.md:371` — STALE (old draft line refs) — removes the session and its `log_bytes` (`host.rs:662-670`), dropping the
- `docs/design/T024h/draft-deepseek.md:385` — HISTORICAL (design draft path mention) — filtering stay in `host.rs`. Tests use `ReassemblyPool` only as a test-local
- `docs/design/T024h/draft-deepseek.md:404` — HISTORICAL (design draft path mention) — `host.rs`, and two edits. Commands in H§12.
- `docs/design/T024h/draft-deepseek.md:466` — HISTORICAL (design draft path mention) — T11 `pending_snapshot_blocks_admission_instead_of_skipping` (unit, `host.rs`).
- `docs/design/T024q/draft-beam.md:62` — STALE (old draft line refs) — `Host::take_delivery`/`acknowledge_delivery` (`host.rs:1423,1436`). Delivery
- `docs/design/T024q/draft-beam.md:113` — HISTORICAL (design draft path mention) — - Host adapter `crates/crpg-server/src/quic.rs` and `host.rs`: call-site
- `docs/design/T025a/draft-deepseek.md:756` — STALE (old draft line refs) — `host.rs:699-712`, `quic.rs:1110-1132`); there is no sender today, so T025b's
- `docs/IMPLEMENTATION_PLAN.md:192` — HISTORICAL (plan row; tests now moved) — | T025b-i | C → I | crpg-server | T022, T023b, T025a | `host.rs`: fence, grace, resume, expiry (contract approved D68, user, 2026-11-17); about 280 code + 750 test lines, with a two-keys writer from another lab on cases G3, G4, G6, G7 |
- `docs/PROJECT_STATE.md:10` — HISTORICAL (session log; location no longer current) — - Session 131 facts (2026-12-22): handover was behind the branch (S130 had merged T192/T174 and committed the T177/T180 review fixes after writing it). User answered D88: both contracts approved; Q2 asked "best long term" → explicit imports in production child files, globs in tests; globs kept for the move, narrowed in T207/T208 (user accepted). User approved T186's five-schema diff; merged. Runs: T176 free DeepSeek attempt 2 PASS 15m (attempt 1 on 2026-12-18 interrupted; partial patch discarded); T176 review Go DeepSeek V4 Pro ready-for-pr (8 min, traced every item: deep reviews on V4 Pro are real evidence, unlike Flash's 4-6-step empties); T180 Go DeepSeek Flash attempt 1 PASS 17m (verify `weakening` false positive from deleting `combat.rs`: manager checked same test names, +1); T180 review V4 Pro ready-for-pr; T187a free DeepSeek and T177 Go Flash were both reaped by Claude Code for low memory at 17:23 (L14); T187a had both commits in, verify PASS (14 min); T177 resumed as attempt 2 from step 1, PASS except false positives (`weakening` host.rs 102→0 tests moved, `asserts` on the moved compile-time `a_bound_host_is_send`). Verify scope on a two-keys tests branch: use `--base <impl head>` (T186-keys passed scope only with the T186 fix's two extra files, accepted). Handover at ~160k manager context.
- `docs/PROJECT_STATE.md:80` — HISTORICAL (session log; location no longer current) — - Session 57 facts: the T141c first run (session 56) stopped with all work uncommitted; briefs now say commit the source once it gates green, then the suite as it grows. A part cut from an unreviewed predecessor can be stacked: T141d was cut from T141c before T141c's fix round; cherry-picking it onto the fix conflicted only where both appended to the end of `host.rs` `mod tests` (keep both). A later part's behaviour can break an earlier part's unit tests that the contract's test rules did not cover (T141e's throttle vs two T141d unit tests); the implementer stopped and the manager authorised a setup-only edit. Contract erratum: T141 D14(b)'s fixture (Q controlling only B) cannot yield Q's capture view (D4 step 1, H-3, D-10); tested with Q controlling A and B.
- `docs/reviews/architecture-2026-12/00-external-review-evaluation.md:27` — CURRENT (general architecture statement) — variants, more protocol tags, more `host.rs` branches and more fields on the
- `docs/reviews/architecture-2026-12/00-external-review-evaluation.md:52` — STALE (13,256-line size pre-T177) — | 3.7 | `host.rs` and `combat.rs` too large | **Confirmed** | `crpg-server/src/host.rs` 13,256 lines; `crpg-cli/src/main.rs` 6,288; `crpg-sim/src/combat.rs` 5,612; `crpg-server/src/quic.rs` 4,105. | Also a token cost: every worker that touches the host reads a 13k-line file. Split by responsibility (admission, command handling, replication, capture, runner) as a behaviour-preserving task per crate, done before 2.2's host work. |
- `docs/reviews/architecture-2026-12/00-external-review-evaluation.md:68` — CURRENT (general architecture statement) — test that fails today (3.6); `host.rs` split (3.7).
- `docs/reviews/architecture-2026-12/ADR-0039-A-review.md:59` — STALE (old line refs/snapshot) — - `crpg-server/src/host.rs:1192-1193` (`Host::quest_state`) and the page pass
- `docs/reviews/architecture-2026-12/ADR-0039-A-review.md:292` — STALE (old line refs/snapshot) — (`host.rs:1169-1176`). `PageVocabulary` extras are trusted handlers and may
- `docs/reviews/architecture-2026-12/R1-host-parity.md:22` — STALE (old line refs/snapshot) — (`crates/crpg-server/src/host.rs:1048`), driven by `HostLoop` and the runner
- `docs/reviews/architecture-2026-12/R1-host-parity.md:46` — STALE (old line refs/snapshot) — | 6 | Wrap in `Host` | `Host::from_history`, config `V2`, incarnation 1 (`mod.rs:740-747`) | `load_host_file` and `Host::restore`, paused with reason `Restore` (`host.rs:1106-1125`), unpaused at `main.rs:743` | none |
- `docs/reviews/architecture-2026-12/R1-host-parity.md:47` — STALE (old line refs/snapshot) — | 7 | Bind event pages | `host.bind_event_pages` first thing (`mod.rs:640`, `:752`) | **never**; `Host::restore` leaves `pages: None` (`host.rs:1100`, `:1106-1125`) | none |
- `docs/reviews/architecture-2026-12/R1-host-parity.md:49` — STALE (old line refs/snapshot) — | 9 | Host settings | defaults (`HostSettings::multiplayer`, `host.rs:1091`); only `fight_mode` set, in one mode (`mod.rs:758-766`) | defaults; no config key, and settings are not in the checkpoint (no match in `checkpoint.rs`) | n/a |
- `docs/reviews/architecture-2026-12/R1-host-parity.md:87` — STALE (old line refs/snapshot) — `Host::restore` always leaves the pages unbound (`host.rs:1100`, `:1106-1125`),
- `docs/reviews/architecture-2026-12/R1-host-parity.md:88` — STALE (old line refs/snapshot) — and the page binding is "never saved" (`host.rs:1040-1042`,
- `docs/reviews/architecture-2026-12/R1-host-parity.md:155` — STALE (old line refs/snapshot) — `HostSettings`. The presets exist (`host.rs:513`, `:524`), but
- `docs/reviews/architecture-2026-12/R1-host-parity.md:158` — STALE (old line refs/snapshot) — embedded host runs the `multiplayer()` default (`host.rs:1091`), and the
- `docs/reviews/architecture-2026-12/R1-host-parity.md:204` — STALE (old line refs/snapshot) — `host.rs:1158`) and its goldens look like "the game" and are not. State this
- `docs/reviews/architecture-2026-12/R1-host-parity.md:319` — STALE (old line refs/snapshot) — hosting end with the same `Host::authority_hash()` (`host.rs:1158`), the same
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:82` — STALE (old line refs/snapshot) — | Host intent | closed `Intent` (5), resolved per intent in `resolve_v3`; executed in one `admit` match | `crpg-server/src/host.rs:904-915`, `:6864-6911`, `:2513-2598` |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:83` — STALE (old line refs/snapshot) — | Host evidence | `commit_accepted`, `capture_accepted`, `involved_entities` take `&CombatAction`; non-combat intents invent `CombatAction::Stop` as evidence | `host.rs:2856-2862`, `:2906-2912`, `:2507-2512`, `:7118-7133` |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:84` — STALE (old line refs/snapshot) — | Host refusal | `HostError::Combat(CombatError)`; v3 code table maps nine `CombatError` variants, the rest become `IllegalAction` | `host.rs:664`, `:6981-6994`, `:6998-7004`, `:7008-7040` |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:85` — STALE (old line refs/snapshot) — | Host options | `legal_intents` is "active combat head only"; `legal_body` maps 3 `CombatAction` variants | `host.rs:1212-1256`, `:7092-7114` |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:86` — STALE (old line refs/snapshot) — | Host publication | exhaustive matches over `HistoryEvent` for v2 and v3 candidates; facts re-read from `World` per page by `read_world` | `host.rs:7228-7285`, `:7293-7321`; `crpg-server/src/host_v3.rs:383-496` |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:87` — STALE (old line refs/snapshot) — | Host script pass | pages bound as host state; the pass hands the interpreter `Died` events only | `host.rs:1040-1045`, `:1165-1178`; `crpg-server/src/host/pages.rs:48-65`, `:87-118` |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:120` — STALE (old line refs/snapshot) — | Host | `Intent::Rest`; arm in `resolve_v3`; arm in the `admit` execution match; evidence type for `commit_accepted`; a `HostError` and code-table row for the refusal; a trusted `host_rest` like `host_action` | `host.rs:904-915`, `:6883-6909`, `:2513-2598`, `:2856-2862`, `:6981-6994`, `:5026-5052` | P |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:121` — STALE (old line refs/snapshot) — | Host | the rest must journal at least one event: a mode request journals nothing "so it makes no record" (`host.rs:5057-5059`) and capture and v3 pages are built from the journaled range (`host.rs:2921-2931`); I did not trace whether a zero-event v3 page is still published | `host.rs:5054-5077` | V |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:126` — STALE (old line refs/snapshot) — | Host publication | one arm each for the new `HistoryEvent` in the v2 and v3 candidate matches; v5 candidate and `DeltaOp` if the client should hear "rested" | `host.rs:7228-7285`, `:7293-7321` | P |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:159` — STALE (old line refs/snapshot) — | Host | the same host additions as M1, plus an `EntityFactGrant` flag for equipment and the grant builders that construct that struct (`crpg-godot` and the dedicated binary both build it) | `host.rs:271-280`; `crpg-godot/src/core/mod.rs:772-783` | P |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:194` — STALE (old line refs/snapshot) — | Host | open and close dialogue are history methods with no non-test caller anywhere in the workspace (grep over `crates/` outside tests finds none); the host needs a dialogue operation, a choice resolver and legal choices | `history.rs:684-720`; `host.rs:1212-1256` | P V |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:226` — STALE (old line refs/snapshot) — | Protocol | v5 campaign-scope facts (variables, quests, clock) behind a grant; the existing grants are per-entity booleans plus encounter and host flags | `host.rs:271-296`, `facts_v3.rs:86-99` | P |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:227` — STALE (old line refs/snapshot) — | Host | one `HistoryWorld` per host: `Host.history` is used 75 times in `host.rs`; there is no area-change operation; a travel needs a host operation, a page action and a client area change (ADR-0039 F11) | `host.rs:1000`, `:1058`; `docs/reviews/architecture-2026-12/00-external-review-evaluation.md` finding 3.1 | V |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:228` — STALE (old line refs/snapshot) — | Host | pages are host state, never saved, `None` after a restore; a loaded save must be rebound by the caller or quest and variable pages stop running | `host.rs:1040-1042`, `:1165-1178` | none |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:247` — STALE (old line refs/snapshot) — are unbound (`host.rs:1040-1042`), and the dedicated server never binds them
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:260` — STALE (old line refs/snapshot) — | F2 | critical | **No campaign scope.** M4 is unbuildable; M3's result store depends on it | §5; `world.rs:64-68`; `area.rs:176-215`; `host.rs:1000`; `save.rs:50` | S2 |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:265` — STALE (old line refs/snapshot) — | F7 | medium | **Host evidence is `&CombatAction`.** Pause, mode and move invent `Stop` as evidence; an operation has no honest value to pass | `host.rs:2507-2512`, `:2856-2862`, `:7118-7133` | S1: an `Accepted` evidence enum |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:269` — STALE (old line refs/snapshot) — | F11 | medium | **Pages are not saved or rebound.** After a restore, a bound host is `None` | `host.rs:1040-1042` | S5: the bootstrap rebinds (R1/A3) |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:311` — STALE (old line refs/snapshot) — open, is `rest.take`. `host.rs:2856-2862` and `:7118-7133` change from
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:356` — STALE (old line refs/snapshot) — | Session | `Host` fields: `pages`, `page_runs`, `approaches`, `timer`, grants (`host.rs:1021-1045`) | never saved, never hashed |
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:387` — STALE (old line refs/snapshot) — in the host (75 `self.history` sites, `host.rs`). Recommended as a second
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:476` — STALE (old line refs/snapshot) — `crpg-godot`. Grant builders (`host.rs:271-296`) gain the two flags.
- `docs/reviews/architecture-2026-12/R2-extension-trace.md:512` — STALE (old line refs/snapshot) — page is still published (`host.rs:2921-2931`, `:5057-5059` read, not traced).
- `docs/reviews/architecture-2026-12/R3-data-family-coverage.md:75` — STALE (old line refs/snapshot) — | 8 | Quest `crpg.quest/2` | `:294-343` | `transitions` and `allows_move`: script `check_call` (`interpreter.rs:615-650`); state kept in the sim World (`continuation.rs` `QuestProgress`). `QuestState.on_enter` and `terminal`: nobody | **no**: no quest fact in `FactSet` (`crpg-net/src/protocol_v3.rs:387-393`); `host.quest_state` is a test and host read (`host.rs:1190`) | `create quest`, `quest-state`, `connect` | moves, completion path (`validation.rs:2392`, `:2574`) | **Supported (emb)**; **Gap (Client)**; `on_enter` **Dead** |
- `docs/reviews/architecture-2026-12/R3-data-family-coverage.md:81` — STALE (old line refs/snapshot) — | 14 | Encounter `crpg.encounter/1` | `:774-799` | participants, `respawns`, `engage` (`combat.rs:2248-2281`; host `engaged` `host.rs:1031-1033`) | views | `create encounter` | stats, creatures (`validation.rs:927-1000`); **not** "all participants in one area" (the sim refuses `MixedArea`, `combat.rs:1179`) | **Supported (emb)** |
- `docs/reviews/architecture-2026-12/R4-trust-boundaries.md:44` — STALE (old line refs/snapshot) — | F5 | medium | The dedicated server's only save is at quit; any panic or kill loses the session, and `host.rs` has 76 asserting sites in production code |
- `docs/reviews/architecture-2026-12/R4-trust-boundaries.md:67` — STALE (old line refs/snapshot) — | Network frames (lane 0, 1, transfer, resume) | length-prefixed frames | any peer that completes TLS | length checked against a direction cap before allocation (`crpg-net-quic/src/handshake.rs:66-90`, `:158-194`); intent frame 4096, delta frame 65,536, collections 256, strings 256, bytes fields 4096, snapshot 1 MiB / 32 chunks (`crpg-net/src/protocol.rs:58-95`); moved points 64 (`protocol_v4.rs:41`, `codec_v4.rs:312`); intake 128 frames per connection per drain, 8 peers, 64 invitations (`crpg-server/src/quic.rs:62-65`, `host.rs:121`); per-peer token buckets (`protocol.rs:108-127`) | `crpg-net/tests/hostile_delta.rs`, `hostile_delta_ops.rs`, `hostile_session.rs`, `hostile_transfer.rs`, `malicious_client.rs`; `crpg-net-quic/tests/hostile_welcome.rs` |
- `docs/reviews/architecture-2026-12/R4-trust-boundaries.md:75` — STALE (old line refs/snapshot) — The production code of `host.rs` holds 76 `expect`, `unwrap`, `unreachable!`
- `docs/reviews/architecture-2026-12/R4-trust-boundaries.md:224` — STALE (old line refs/snapshot) — - The production half of `host.rs` has 76 asserting sites (lines 1 to 7453,
- `docs/reviews/architecture-2026-12/R5-code-structure.md:18` — STALE (snapshot at d19d1a0: old lines/sizes) — remaining F0 row in `crpg-server` must edit (`host.rs`) is one `impl` block of
- `docs/reviews/architecture-2026-12/R5-code-structure.md:36` — STALE (snapshot at d19d1a0: old lines/sizes) — | F1 | high | `host.rs` is 13,256 lines; one `impl Host` is 5,340; F0d is the right fix and needs a better recipe |
- `docs/reviews/architecture-2026-12/R5-code-structure.md:59` — STALE (snapshot at d19d1a0: old lines/sizes) — | `crpg-server/src/host.rs` | 13,256 | 5,802 (`:7454`) | F1 |
- `docs/reviews/architecture-2026-12/R5-code-structure.md:80` — STALE (snapshot at d19d1a0: old lines/sizes) — ### 1.2 `crates/crpg-server/src/host.rs` (13,256 lines, about 535 KB)
- `docs/reviews/architecture-2026-12/R5-code-structure.md:125` — STALE (snapshot at d19d1a0: old lines/sizes) — Keep in `host.rs`: header, constants, public types, private session types, the
- `docs/reviews/architecture-2026-12/R5-code-structure.md:165` — STALE (snapshot at d19d1a0: old lines/sizes) — - **`include_str!` paths.** `host.rs:7550` and `:7795` read
- `docs/reviews/architecture-2026-12/R5-code-structure.md:166` — STALE (snapshot at d19d1a0: old lines/sizes) — `../tests/fixtures/three_combatants.json` relative to `src/host.rs`; a test
- `docs/reviews/architecture-2026-12/R5-code-structure.md:172` — STALE (snapshot at d19d1a0: old lines/sizes) — `host.rs` is allowed only with `pub use` in `host.rs`; the plan above moves
- `docs/reviews/architecture-2026-12/R5-code-structure.md:319` — STALE (snapshot at d19d1a0: old lines/sizes) — (or its negation) appears at `host.rs:1273`, `:1342`, `:2385`, `:5102`, `:5137`,
- `docs/reviews/architecture-2026-12/R5-code-structure.md:324` — STALE (snapshot at d19d1a0: old lines/sizes) — host uses `i64::from(key.0) <= clock.elapsed as i64` (`host.rs:5108`, `:5144`).
- `docs/reviews/architecture-2026-12/R5-code-structure.md:331` — STALE (snapshot at d19d1a0: old lines/sizes) — becomes a walk, then the strike" is decided by `approachable` (`host.rs:7080`),
- `docs/reviews/architecture-2026-12/R5-code-structure.md:388` — STALE (snapshot at d19d1a0: old lines/sizes) — - **`crpg-server` does three jobs.** (1) The host: `host.rs`, `host_v3`,
- `docs/reviews/architecture-2026-12/R5-code-structure.md:436` — STALE (snapshot at d19d1a0: old lines/sizes) — `host.rs`), 167 in `crpg-godot`, 142 in `crpg-cli`, 48 in `crpg-sim`. The rest
- `docs/reviews/architecture-2026-12/R5-code-structure.md:483` — STALE (snapshot at d19d1a0: old lines/sizes) — `host.rs` without editing the test removes the fence from most of the host
- `docs/reviews/architecture-2026-12/R5-code-structure.md:501` — STALE (snapshot at d19d1a0: old lines/sizes) — - Doc comments in nine test files say "unit test in `src/host.rs`"
- `docs/reviews/architecture-2026-12/R5-code-structure.md:524` — STALE (snapshot at d19d1a0: old lines/sizes) — reading before it opens `host.rs` is roughly 43k tokens.
- `docs/reviews/architecture-2026-12/R5-code-structure.md:526` — STALE (snapshot at d19d1a0: old lines/sizes) — in `src/host.rs`" seven times and gives no line ranges or section list; the
- `docs/reviews/architecture-2026-12/R5-code-structure.md:536` — STALE (snapshot at d19d1a0: old lines/sizes) — - **Will go stale at the split.** Every "private in `src/host.rs`" sentence
- `docs/reviews/audit-2026-10-16/findings.md:71` — STALE (old line refs/snapshot) — | 65 | medium | crpg-server · tests | untested | `crates/crpg-server/src/host.rs:699` | `tasks/T022.md:550` | No test narrows grants under full egress, so the QueueFull-with-reset-pending resync path is unverified. — set_grants narrowing calls try_resync(peer)? but tests never fill the peer log before narrowing. |
- `docs/reviews/audit-2026-10-16/findings.md:72` — STALE (old line refs/snapshot) — | 66 | medium | crpg-server · tests | untested | `crates/crpg-server/src/host.rs:446` | `tasks/T022.md:436` | No test sends gameplay through a Host::new empty authority, so its IllegalAction rejection is unverified. — construction_and_binding_validation binds and inspects empty state but never ingests or pumps a command. |
- `docs/reviews/audit-2026-10-16/findings.md:73` — STALE (old line refs/snapshot) — | 67 | medium | crpg-server · tests | untested | `crates/crpg-server/src/host.rs:757` | `tasks/T022.md:301` | No host-level test fills per-peer or host ingress caps, so ingress QueueFull admission is unverified. — capacity_boundary covers capture, egress and delivery caps but not the 128-frame or 256 KiB ingress ledgers. |
- `docs/reviews/audit-2026-10-16/README.md:32` — STALE (old line refs/snapshot) — | D4 | crpg-server | `src/checkpoint.rs:205-265`, `src/host.rs:489-504` | `load_checkpoint` never bounds `capture_acknowledged`; with `captured: []` and `u64::MAX`, `restore` sets `last_capture = u64::MAX`, the value the accept path reserves (`host.rs:1342`). Breaks "loading validates everything", `docs/architecture/crpg-server.md:85-86` | high | Beam ×2 |
- `docs/reviews/F0d-1-host-facts.md:10` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/src/host.rs`: 13256 lines (line 13256 is the closing `}` of `mod tests`).
- `docs/reviews/F0d-1-host-facts.md:17` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `mod tests` range: `crates/crpg-server/src/host.rs:7454` (`#[cfg(test)]`), `:7455` (`mod tests {`), closing `}` at `:13256`; range 7454–13256.
- `docs/reviews/F0d-1-host-facts.md:18` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `use` block (one line): `crates/crpg-server/src/host.rs:7456:     use super::*;`.
- `docs/reviews/F0d-1-host-facts.md:19` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - Attributes: `#[cfg(test)]` at host.rs:7454 is the only `#[cfg(...)]` in the file; no `#[ignore]`, `#[should_panic]` or `#[allow]` occurs inside `mod tests`. Derives inside `mod tests`: `#[derive(Debug, PartialEq, Eq)]` 7575 on `struct SessionEvidence` 7576; `#[derive(Debug, PartialEq)]` 8795 on `struct StagingEvidence` 8796; `#[derive(Debug, Clone, Copy)]` 10289 on `enum Gated` 10290; `#[derive(Debug, PartialEq)]` 13162 on `struct Lane1Image` 13163. Constants `RECORD_BOUND` 7880 and `GATED` 10391 also sit at test-module level.
- `docs/reviews/F0d-1-host-facts.md:20` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - Total `#[test]` count: 102 (all inside `mod tests`; no other `#[test]` in host.rs).
- `docs/reviews/F0d-1-host-facts.md:26` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | G0 | 7455-7507 | 4 | (no section comment: host.rs unit tests) | — |
- `docs/reviews/F0d-1-host-facts.md:129` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — `Host` fields have no `pub` (`crates/crpg-server/src/host.rs:998-1046`). Fields used directly in `mod tests`:
- `docs/reviews/F0d-1-host-facts.md:133` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | `history` | host.rs:1000 | host.rs:7885 |
- `docs/reviews/F0d-1-host-facts.md:134` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | `last_now_ms` | host.rs:1002 | host.rs:11945 |
- `docs/reviews/F0d-1-host-facts.md:135` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | `next_handle` | host.rs:1003 | host.rs:11265 |
- `docs/reviews/F0d-1-host-facts.md:136` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | `sessions` | host.rs:1004 | host.rs:7589 |
- `docs/reviews/F0d-1-host-facts.md:137` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | `graces` | host.rs:1007 | host.rs:12228 |
- `docs/reviews/F0d-1-host-facts.md:138` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | `egress_bytes` | host.rs:1010 | host.rs:7603 |
- `docs/reviews/F0d-1-host-facts.md:139` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | `captures` | host.rs:1013 | host.rs:7896 |
- `docs/reviews/F0d-1-host-facts.md:140` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | `capture_lens` | host.rs:1014 | host.rs:7898 |
- `docs/reviews/F0d-1-host-facts.md:141` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | `capture_bytes` | host.rs:1015 | host.rs:7888 |
- `docs/reviews/F0d-1-host-facts.md:142` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | `last_capture` | host.rs:1017 | host.rs:8052 |
- `docs/reviews/F0d-1-host-facts.md:143` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | `ingress_caps` | host.rs:1018 | host.rs:11864 |
- `docs/reviews/F0d-1-host-facts.md:144` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | `egress_caps` | host.rs:1019 | host.rs:7613 |
- `docs/reviews/F0d-1-host-facts.md:145` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | `settings` | host.rs:1021 | host.rs:8856 |
- `docs/reviews/F0d-1-host-facts.md:146` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | `timer` | host.rs:1023 | host.rs:8418 |
- `docs/reviews/F0d-1-host-facts.md:152` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — All free functions are declared outside `mod tests` (§3); these private ones are called or named from `mod tests` (visible via `use super::*;` at host.rs:7456):
- `docs/reviews/F0d-1-host-facts.md:173` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — All are at column 0 in `crates/crpg-server/src/host.rs` between line 6388 and line 7452. None is named in `host/ai.rs` or `host/pages.rs` (grep for all 41 names in both files returns 0 matches), so no row is marked as used by either child module. "Callers" gives `impl Host` method names with one line (and `(+N)` for additional call sites of the same method); rows with only non-method callers name the calling free function or `PeerView` method. External files are outside `host.rs`.
- `docs/reviews/F0d-1-host-facts.md:175` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — | Function | Lines | Visibility | `impl Host` / in-file callers (host.rs line) | Other files calling it |
- `docs/reviews/F0d-1-host-facts.md:219` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — Non-`fn` top-level item between the free functions: `const V3_ENCODE: &str` at host.rs:6516.
- `docs/reviews/F0d-1-host-facts.md:223` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `struct PeerView<'a>` at `crates/crpg-server/src/host.rs:7206-7209`, private (no `pub`), doc at 7205. Fields: `grants: &'a DisclosureGrants` at 7207 and `map: &'a BTreeMap<EntityId, NetId>` at 7208, both private.
- `docs/reviews/F0d-1-host-facts.md:228` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `fn widening_ops` at `crates/crpg-server/src/host.rs:7422-7452`, private (no `pub`), doc at 7419-7421; arguments `world`, `old: &PeerView`, `new: &PeerView` at 7423-7425. Called only at `crates/crpg-server/src/host.rs:1997` (`Host::set_grants`). It calls `health_op` at 7445 and `turn_op` at 7448.
- `docs/reviews/F0d-1-host-facts.md:232` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - Declarations in `crates/crpg-server/src/host.rs`: line 104 `mod ai;`, line 105 `pub use ai::{AiBudget, AiReport, AiStep, MVP_AI_BUDGET};`, line 106 `mod pages;`. No `#[path]` attribute occurs in `host.rs`, `host/ai.rs` or `host/pages.rs`; the files resolve as `crates/crpg-server/src/host/ai.rs` and `crates/crpg-server/src/host/pages.rs`.
- `docs/reviews/F0d-1-host-facts.md:233` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `host/ai.rs`: imports at 9 `use crpg_core::EntityId;`, 10 `use crpg_sim::{CombatAction, EncounterMode};`, 12 `use super::{Host, HostError, HOST_ROUTE_TAG};`. Public items re-exported by host.rs:105: `pub struct AiBudget` 19 (pub fields 22, 24), `pub const MVP_AI_BUDGET` 28, `pub enum AiStep` 35, `pub struct AiReport` 63 (pub fields 65, 69). Crate-private: `pub(crate) struct AiTurn` 74 with `pub(crate)` fields 76, 78, 80; used by `Host` at host.rs:1030. `impl Host` at 83: `pub fn drive_ai` 85, private methods `drive_turn_based` 180, `drive_real_time` 232, `apply` 266. Its own `#[cfg(test)] mod tests` is at 291-495 (`mod tests {` 292; `use` lines 293-301; two `#[test]` at 412 and 483).
- `docs/reviews/F0d-1-host-facts.md:235` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - Visibility conventions: `ai.rs` uses `pub` for the four items re-exported at host.rs:105 and `pub(crate)` for `AiTurn` (74); `pages.rs` uses `pub(super)` for every type, field and `impl Host` method the parent module consumes. `host.rs` names child items as `ai::AiTurn` (1030), `pages::BoundPages` (1042, 1173) and `pages::PassResult` (2885, 2890).
- `docs/reviews/F0d-1-host-facts.md:237` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — ## 6. References from outside `host.rs`
- `docs/reviews/F0d-1-host-facts.md:239` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — Literal `host.rs` / `src/host.rs` path or line-count references:
- `docs/reviews/F0d-1-host-facts.md:242` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/src/host_v3.rs:9: //! `host.rs`.` — the only literal `host.rs` occurrence in `crates/crpg-server/src/` outside host.rs itself.
- `docs/reviews/F0d-1-host-facts.md:243` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/tests/run_source_rules.rs:14:     ("host.rs", include_str!("../src/host.rs")),` — reads the whole file; `SOURCES` is at lines 13-25 and names the eleven top-level files only.
- `docs/reviews/F0d-1-host-facts.md:244` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/tests/run_source_rules.rs:44-49` (`shipped`): strips from a line equal to `#[cfg(test)]` when the next line `starts_with("mod tests")` (line 46), so the inline `mod tests` at host.rs:7454-13256 is currently cut before token scanning. `crates/crpg-server/tests/run_source_rules.rs:120-131` (`source_scan_covers_the_tree`) reads only direct entries of `src` and filters `name.ends_with(".rs")`, so it does not enumerate `src/host/`.
- `docs/reviews/F0d-1-host-facts.md:247` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - Doc comments in test files naming `src/host.rs` (line content):
- `docs/reviews/F0d-1-host-facts.md:248` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/tests/host_ops.rs:5: //! `src/host.rs`; later parts add the pause, v3 and timer cases.)`
- `docs/reviews/F0d-1-host-facts.md:249` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/tests/host_ops.rs:612: /// `validate_action` runs the same checks; `src/host.rs` has a unit test.)`
- `docs/reviews/F0d-1-host-facts.md:250` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/tests/host_pause.rs:5: //! B-8 are unit tests in `src/host.rs`: neither is reachable through the`
- `docs/reviews/F0d-1-host-facts.md:251` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/tests/host_reconnect.rs:1: //! T025b-i acceptance suite: authenticated reconnect grace (`host.rs`).`
- `docs/reviews/F0d-1-host-facts.md:252` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/tests/host_reconnect_v4.rs:3: //! H-1 to H-6, tests V1 to V6; U1 is a unit test in `src/host.rs`).`
- `docs/reviews/F0d-1-host-facts.md:253` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/tests/host_records.rs:3: //! in `src/host.rs` and `src/checkpoint.rs`.)`
- `docs/reviews/F0d-1-host-facts.md:254` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/tests/host_v3_publish.rs:2: //! D5, D13 and D14 are the unit tests in `src/host.rs`): v3 publication, public`
- `docs/reviews/F0d-1-host-facts.md:255` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/tests/host_v3_session.rs:2: //! pacing unit test in `src/host.rs`, with the staging-bound cases beside it):`
- `docs/reviews/F0d-1-host-facts.md:256` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/tests/host_v3_timing.rs:2: //! in `src/host.rs`): v3 timing, public API only.`
- `docs/reviews/F0d-1-host-facts.md:257` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/tests/host_v4_move.rs:2: //! test in `src/host.rs`): the turn-based `DeclareMove`, its retry, and the`
- `docs/reviews/F0d-1-host-facts.md:258` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `crates/crpg-server/tests/host_v4_session.rs:2: //! are the unit tests in `src/host_v4.rs` and `src/host.rs`): protocol v4`
- `docs/reviews/F0d-1-host-facts.md:259` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `tools/lint/*.py`: no `host.rs` or `src/host.rs` occurrence in `tools/lint/deps.py`, `tools/lint/determinism.py`, `tools/lint/test_deps.py` or `tools/lint/test_determinism.py`. `tools/lint/deps.py:69:     "crpg-server":    (None, {"crpg-godot", "crpg-edit"}),` names the crate; `tools/lint/determinism.py:67: CRATES = ["crpg-core", "crpg-rules", "crpg-sim", "crpg-nav", "crpg-ai"]` does not scan `crpg-server`.
- `docs/reviews/F0d-1-host-facts.md:260` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `tools/tests/fixtures/brief/T023b.md` (fixture brief, not a gate) mentions `host.rs` at lines 213, 530, 1359, 1427, 2176.
- `docs/reviews/F0d-1-host-facts.md:262` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - Crate doc outside the listed surfaces: `crates/crpg-server/AGENTS.md:76, 82, 121, 148, 155, 160, 167, 720` name `src/host.rs` (line 167 also names `src/host/pages.rs`).
- `docs/reviews/F0d-1-host-facts.md:266` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `PeerView` (host.rs:7206-7209), its fields `grants` 7207 / `map` 7208 and its nine methods 7213-7416 are private; `Host::set_grants` constructs it at host.rs:1993 and tests construct it at 9457 and 9549 and call `candidate_v3` at 9462/9554 — moving `PeerView` to a child/sibling file without visibility widening makes those uses unreachable (`host.rs:7206`, `host.rs:1993`, `host.rs:9457`).
- `docs/reviews/F0d-1-host-facts.md:267` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `widening_ops` (host.rs:7422-7452) is private and called from `Host::set_grants` at host.rs:1997; it also calls private `health_op` (7445) and `turn_op` (7448), so it needs at least `pub(super)` visibility or a sibling-visible path if moved out of host.rs (`host.rs:7422`, `host.rs:1997`).
- `docs/reviews/F0d-1-host-facts.md:268` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - Private free functions called from `impl Host` methods (e.g. `lookup` host.rs:6767 called at 1236, `lane_of` 6932 called at 4318, `build_host_record` 7142 called at 5437) become invisible across a child-module boundary unless raised to `pub(super)` or moved with the caller; `pub(crate)` functions `normalize_control` 6719, `normalize_grants` 6729, `normalize_fact_grants` 6681 and `is_narrowing` 6776 are already called from `quic.rs` (quic.rs:2498, 2499, 2545, 2616).
- `docs/reviews/F0d-1-host-facts.md:269` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `mod tests` uses `use super::*;` (host.rs:7456) and directly accesses private `Host` fields (14 names in §2, e.g. `host.sessions` 7589, `host.egress_bytes` 7603, `host.captures` 7896), private free functions (§2: e.g. `map_codec` 7504, `build_host_record` 7922, `commit_v3_stage` 8868), private `PeerView` fields (9457-9460, 9549-9552) and private `Session` fields (e.g. `session.grants` 7591, `session.log` 7594, `session.v3` 8511); moving `mod tests` to a sibling module of the moved items requires those items to be `pub(super)` (`host.rs:7456`, `host.rs:7589`, `host.rs:9457`).
- `docs/reviews/F0d-1-host-facts.md:270` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `#[path]` attributes: none occur in `host.rs`, `host/ai.rs` or `host/pages.rs`; child modules rely on default resolution from `mod ai;` (host.rs:104) and `mod pages;` (host.rs:106) to `src/host/ai.rs` and `src/host/pages.rs` (host.rs:104, host.rs:106).
- `docs/reviews/F0d-1-host-facts.md:271` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - `include_str!` paths: `crates/crpg-server/src/host.rs:7550` and `:7795` use the relative path `../tests/fixtures/three_combatants.json` from `src/host.rs`; a moved test file under `src/host/` changes the relative depth (`src/host/tests.rs` would need `../../tests/fixtures/...`). External `include_str!` of the file: `crates/crpg-server/tests/run_source_rules.rs:14` (`../src/host.rs`); external `include_str!` of the child file: `crates/crpg-server/tests/host_pages.rs:1371` and `host_pages_contract.rs:1969` (`../src/host/pages.rs`).
- `docs/reviews/F0d-1-host-facts.md:272` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - Macros defined in `host.rs`: none (`macro_rules!` has 0 occurrences in `host.rs`, `host/ai.rs` and `host/pages.rs`).
- `docs/reviews/F0d-1-host-facts.md:277` — STALE (snapshot at b8ec811: pre-T177 lines/sizes) — - 2026-12-18 (UTC) · opencode-go/deepseek-v4.1-flash + T177-facts · Wrote the doc-only F0d-1 host split fact pack from the current `host.rs`, `host/ai.rs`, `host/pages.rs`, callers, tests and fences.
- `tools/tests/fixtures/brief/T023b.md:213` — HISTORICAL (fixture brief, not a gate) — crates/crpg-server/src/host.rs         visibility only (B§3.6): no behaviour, no public change
- `tools/tests/fixtures/brief/T023b.md:530` — HISTORICAL (fixture brief, not a gate) — `host.rs` changes visibility only:
- `tools/tests/fixtures/brief/T023b.md:1359` — HISTORICAL (fixture brief, not a gate) — 13. **In-crate visibility changes in `host.rs`** (B§3.6, `pub(crate)` only).
- `tools/tests/fixtures/brief/T023b.md:1427` — HISTORICAL (fixture brief, not a gate) — 13. The `pub(crate)` visibility changes in `host.rs` are approved as
- `tools/tests/fixtures/brief/T023b.md:2176` — HISTORICAL (fixture brief, not a gate) — - `crates/crpg-server/src/host.rs`: visibility only (B§3.6).

## 7. Child-module imports today (for T207, the glob-narrowing task)

Use lines are verbatim. `use super::*;` files: frames, grants, peer_view, receipts, records, resolve. `ai.rs` and `pages.rs` already use explicit imports. Names are the identifiers in each child file that resolve to a name in `host.rs` module scope (imports plus items defined in `host.rs`), after stripping comments/strings and excluding names the child itself defines; best effort.

### `host/frames.rs`

Use lines:
```rust
use super::*;
```
- Names from `host.rs` scope it uses: CapturedHealth, CapturedTurn, CodeV3, CodecError, DisclosureGrants, HostError, LANE_COMBAT, LoggedFrame, OutboxEntry, ProtocolSelection, QueueCaps, RejectionCode, Session, Throttle, V3Stage, World, codec, codec_v2, movement_v4, position_rows, project_samples, protocol, protocol_v2.
  Uncertain: `protocol` is also the parameter name at `frames.rs:42`; the import is still needed for `protocol::DeltaOp` at `frames.rs:24,56,180`.

### `host/grants.rs`

Use lines:
```rust
use super::*;
```
- Names from `host.rs` scope it uses: BTreeMap, ControlGrant, DisclosureGrants, EntityDisclosure, EntityId, FactGrants, HostError, InterestView, MAX_CONTROLLED_PER_PEER, MAX_GRANT_IDENTITIES, MAX_MAPPED_PER_PEER, NetId, World, key_of.

### `host/peer_view.rs`

Use lines:
```rust
use super::*;
```
- Names from `host.rs` scope it uses: BTreeMap, BTreeSet, CapturedHealth, CapturedTurn, DisclosureGrants, EntityDisclosure, EntityId, EventCandidate, EventCandidateV3, HealthFact, HistoryEvent, NetId, SnapshotBody, SnapshotEntity, TurnFact, World, health_op, lookup, net_mode, protocol, protocol_v2, turn_op.

### `host/receipts.rs`

Use lines:
```rust
use super::*;
```
- Names from `host.rs` scope it uses: CacheEntry, CodeV3, CombatError, DeltaOpV3, Gate, LANE_COMBAT, POLICY_RETRY_CACHE_BYTES_PER_PEER_LANE, POLICY_RETRY_CACHE_PER_PEER_LANE, ReceiptStatus, ReceiptV3, RejectionCode, Session, protocol, protocol_v2.

### `host/records.rs`

Use lines:
```rust
use super::*;
```
- Names from `host.rs` scope it uses: BTreeSet, CapturedOutcome, CombatAction, EntityId, HistoryEnvelope, HistoryEvent, HostError, HostOp, HostRecord, MAX_HOST_RECORD_BYTES, MAX_HOST_RECORD_EVENTS, World, check_host_record.

### `host/resolve.rs`

Use lines:
```rust
use super::*;
```
- Names from `host.rs` scope it uses: CodeV3, CombatAction, CombatError, DisclosureGrants, EntityId, Frame, Fx16_16, HOST_UNBOUND_AREA, Intent, IntentBody, IntentBodyV3, IntentBodyV4, MoveLane, NetId, Resolved, Session, V3Session, World, lookup, sim_mode, validate_action.

### `host/ai.rs`

Use lines:
```rust
use crpg_core::EntityId;
use crpg_sim::{CombatAction, EncounterMode};
use super::{Host, HostError, HOST_ROUTE_TAG};
        use crpg_ai::Decision;
    use crpg_core::{EntityId, Fx16_16};
    use crpg_nav::{bake_box, NavRect};
    use crpg_sim::{HistoryWorld, MoveError, MoveRoute, NavRevision, RouteTag};
    use serde_json::{json, Value};
    use crate::host::HOST_ROUTE_TAG;
    use crate::nav::{plan_route, HostNav, RouteRefusal};
    use super::{AiBudget, MVP_AI_BUDGET};
```
- Names from `host.rs` scope it uses: explicit imports only (`crate::host::Host`, `HostError`, `HOST_ROUTE_TAG` at line 12: `use super::{Host, HostError, HOST_ROUTE_TAG};`); no `use super::*;`.

### `host/pages.rs`

Use lines:
```rust
use crpg_script::{Interpreter, Limits, ScriptEvent};
use crpg_sim::{HistoryEvent, SimEvent};
use super::{Host, HostError, PageRun, PageTrigger, MAX_PAGE_RUNS};
```
- Names from `host.rs` scope it uses: explicit imports only (`super::{Host, HostError, PageRun, PageTrigger, MAX_PAGE_RUNS}` at line 17: `use super::{Host, HostError, PageRun, PageTrigger, MAX_PAGE_RUNS};`); no `use super::*;`.

`host.rs` own `use` block (lines 28-131) verbatim:

```rust
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_net::codec::{self, CodecError};
use crpg_net::codec_resume;
use crpg_net::codec_transfer;
use crpg_net::codec_v2;
use crpg_net::codec_v3;
use crpg_net::codec_v4;
use crpg_net::facts_v3::{
    clock_op, host_facts_op, project_page, project_snapshot_v3, EncounterGrants, HostGrants,
    HostInput,
};
use crpg_net::interest::{EntityKey, InterestView};
use crpg_net::movement_v4;
use crpg_net::movement_v4::{MoveBody, MoveDown, MoveOutcome as MoveVerdict, MoveReceipt};
use crpg_net::positions_v4::{project_page_v4, project_samples, project_snapshot_v4, PositionView};
use crpg_net::projection_v2::{project_events, EventCandidate};
use crpg_net::projection_v3::{
    project_events as project_events_v3, EventCandidate as EventCandidateV3,
};
use crpg_net::projection_v4::{
    project_events as project_events_v4, EventCandidate as EventCandidateV4,
};
use crpg_net::protocol::{
    self, IntentBody, IntentFrame, NetId, ReceiptStatus, RejectionCode, LANE_COMBAT, MAX_DELTA_OPS,
    MAX_INTENT_FRAME_BYTES, MAX_VISIBLE_ENTITIES, POLICY_OBSERVED_TICK_WINDOW, POLICY_PROOF_PEERS,
    POLICY_RETRY_CACHE_BYTES_PER_PEER_LANE, POLICY_RETRY_CACHE_PER_PEER_LANE, SEQ_LAST,
};
use crpg_net::protocol_resume::{
    ConnectionFence, LaneProgress, ResumeAccepted, ResumeDown, ResumeProof, ResumeRejected,
    ResumeRejection, ResumeRequest, ResumeResult, ResumeTicket,
};
use crpg_net::protocol_transfer::{
    CancelReason, HealthFact, SnapshotBody, SnapshotEntity, TransferDown, TransferId, TransferUp,
    TurnFact,
};
use crpg_net::protocol_v2;
use crpg_net::protocol_v3::{
    AutoPauseToggles, AutoPauseTrigger, DeltaFrame as DeltaFrameV3, DeltaOp as DeltaOpV3,
    IntentBody as IntentBodyV3, IntentFrame as IntentFrameV3, PauseReason, PauseRights,
    ReceiptStatus as ReceiptV3, RejectionCode as CodeV3, POLICY_CLOCK_HEARTBEAT_TICKS,
};
use crpg_net::protocol_v4::{
    DeltaFrame as DeltaFrameV4, DeltaOp as DeltaOpV4, IntentBody as IntentBodyV4,
    IntentFrame as IntentFrameV4, Point, SessionEpoch,
};
use crpg_net::resume::{ResumeDecision, SessionFence};
use crpg_net::sim::{QueueCaps, RateCaps, TokenBucket};
use crpg_net::transfer_v3;
use crpg_sim::{
    history_hash, legal_actions, validate_action, validate_move, CombatAction, CombatError,
    EncounterMode, HistoryEnvelope, HistoryError, HistoryEvent, HistoryWorld, LegalActionsError,
    MoveError, MoveOutcome, MoveRoute, NavRevision, RouteTag, World, MAX_HISTORY_EVENTS,
    MAX_HISTORY_PAGE,
};

use crate::capture::{
    host_record_len, record_len, CaptureEntry, CapturedHealth, CapturedOutcome, CapturedRecord,
    CapturedTurn, CapturedView, HostOp, HostRecord, MAX_CAPTURE_BYTES, MAX_CAPTURE_PAGE,
    MAX_CAPTURE_RECORDS, MAX_CAPTURE_RECORD_BYTES, MAX_DELIVERY_BYTES_PER_COMMAND_PEER,
    MAX_DELIVERY_OPS_PER_COMMAND, MAX_HOST_RECORD_BYTES, MAX_HOST_RECORD_EVENTS,
    MAX_NEW_EVENTS_PER_COMMAND_RT,
};
use crate::checkpoint::{check_host_record, CheckpointError};
use crate::host_v3::{
    host_facts_image, key_of, net_mode, outbox_fits, read_world, sim_mode, Gate, OutboxEntry,
    PagePlan, Throttle, V3Session, V3Stage,
};
use crate::host_v4::{
    outbox_fits_v4, position_rows, MoveCacheEntry, MoveLane, MoveSlot, V4State,
    MAX_MOVE_RECEIPT_BYTES,
};
use crate::nav::{area_mesh, plan_route, HostNav, RouteRefusal};

mod ai;
pub use ai::{AiBudget, AiReport, AiStep, MVP_AI_BUDGET};
mod frames;
mod grants;
mod pages;
mod peer_view;
mod receipts;
mod records;
mod resolve;

use self::frames::{
    commit_v3_stage, encode_frame, health_op, map_codec, move_codec_code, pace_session,
    project_session_samples, push_frames, queue_samples, turn_op, V3_ENCODE,
};
use self::grants::{id_map, lookup, plan_map};
pub(crate) use self::grants::{
    is_narrowing, normalize_control, normalize_fact_grants, normalize_grants,
};
use self::peer_view::{widening_ops, PeerView};
use self::receipts::{
    cache_insert, code, receipt_gate, receipt_op, receipt_op_v3, record_throttle, refusal_code,
    trusted_status, try_consume_failure,
};
use self::records::{build_host_record, capture_outcome, involved_entities};
use self::resolve::{
    approachable, body_v3, lane_of, lane_of_mut, legal_body, reset_lane1, resolve_action,
    resolve_move_actor, resolve_v3,
};
```

Imports used in `host.rs` production code only because a glob child (`use super::*;`) pulls them through it (T207 trims these once the child imports them explicitly):

| Imported name | host.rs use line | Used by glob child(ren) |
|---|---|---|
| `InterestView` | 42 | grants.rs |
| `project_samples` | 45 | frames.rs |
| `POLICY_RETRY_CACHE_BYTES_PER_PEER_LANE` | 53 | receipts.rs |
| `POLICY_RETRY_CACHE_PER_PEER_LANE` | 53 | receipts.rs |
| `HealthFact` | 62 | peer_view.rs |
| `SnapshotBody` | 62 | peer_view.rs |
| `SnapshotEntity` | 62 | peer_view.rs |
| `TurnFact` | 62 | peer_view.rs |
| `IntentBodyV3` | 67 | resolve.rs |
| `World` | 79 | frames.rs, grants.rs, peer_view.rs, records.rs, resolve.rs |
| `CapturedOutcome` | 86 | records.rs |
| `CapturedTurn` | 86 | frames.rs, peer_view.rs |
| `check_host_record` | 93 | records.rs |
| `net_mode` | 94 | peer_view.rs |
| `sim_mode` | 94 | resolve.rs |
| `OutboxEntry` | 94 | frames.rs |
| `Throttle` | 94 | frames.rs |

Not trimmable re-exports: `host.rs:105` `pub use ai::{AiBudget, AiReport, AiStep, MVP_AI_BUDGET};` and `host.rs:119-121` `pub(crate) use self::grants::{is_narrowing, normalize_control, normalize_fact_grants, normalize_grants};` (the latter are imported by `crates/crpg-server/src/quic.rs:47-52` via `crate::host` and called at `quic.rs:2498,2499,2543,2544,2545,2607,2616,2682`). The `use self::...` lines 114-131 import child items into `host.rs` itself.

## 8. References and fences

### `crates/crpg-server/tests/run_source_rules.rs`

- `crates/crpg-server/tests/run_source_rules.rs:6`: `//! T174 (ADR-0039 row S0a): the scan walks every `.rs` file under `src/``
- `crates/crpg-server/tests/run_source_rules.rs:7`: `//! instead of the old eleven-file fixed list, so a file a later split adds`
- `crates/crpg-server/tests/run_source_rules.rs:8`: `//! is fenced without editing this test. The control proves the walk is a`
- `crates/crpg-server/tests/run_source_rules.rs:9`: `//! strict superset of the old list.`
- `crates/crpg-server/tests/run_source_rules.rs:29`: `"host.rs",`
- `crates/crpg-server/tests/run_source_rules.rs:190`: `for added in ["lib.rs", "host/ai.rs", "host/pages.rs"] {`
- `crates/crpg-server/tests/run_source_rules.rs:209`: `/// T177 B-1, B-6: `host.rs` ends with its test-module declaration, so the`
- `crates/crpg-server/tests/run_source_rules.rs:210`: `/// fence cuts only those two lines and never the rest of the file.`
- `crates/crpg-server/tests/run_source_rules.rs:211`: `#[test]`
- `crates/crpg-server/tests/run_source_rules.rs:212`: `fn host_rs_declares_its_tests_last() {`
- `crates/crpg-server/tests/run_source_rules.rs:213`: `let text = fs::read_to_string(src_root().join("host.rs")).expect("reads host.rs");`
- `crates/crpg-server/tests/run_source_rules.rs:222`: `assert!(count >= 2, "host.rs has its test declarations");`
- `crates/crpg-server/tests/run_source_rules.rs:247`: `/// T177 B-6: the recursive source walk reaches every file the host split`
- `crates/crpg-server/tests/run_source_rules.rs:248`: `/// added, including the test group files two levels below `src/`.`
- `crates/crpg-server/tests/run_source_rules.rs:249`: `#[test]`
- `crates/crpg-server/tests/run_source_rules.rs:250`: `fn host_split_files_are_in_the_fence() {`
- `crates/crpg-server/tests/run_source_rules.rs:251`: `let sources = walk_sources(&src_root());`
- `crates/crpg-server/tests/run_source_rules.rs:252`: `let paths: Vec<&str> = sources.iter().map(|source| source.path.as_str()).collect();`
- `crates/crpg-server/tests/run_source_rules.rs:253`: `for required in [`
- `crates/crpg-server/tests/run_source_rules.rs:254`: `"host/frames.rs",`
- `crates/crpg-server/tests/run_source_rules.rs:255`: `"host/grants.rs",`
- `crates/crpg-server/tests/run_source_rules.rs:256`: `"host/peer_view.rs",`
- `crates/crpg-server/tests/run_source_rules.rs:257`: `"host/receipts.rs",`
- `crates/crpg-server/tests/run_source_rules.rs:258`: `"host/records.rs",`
- `crates/crpg-server/tests/run_source_rules.rs:259`: `"host/resolve.rs",`
- `crates/crpg-server/tests/run_source_rules.rs:260`: `"host/tests/mod.rs",`
- `crates/crpg-server/tests/run_source_rules.rs:261`: `] {`
- `crates/crpg-server/tests/run_source_rules.rs:262`: `assert!(paths.contains(&required), "{required} is in the walk");`
- `crates/crpg-server/tests/run_source_rules.rs:263`: `}`
- `crates/crpg-server/tests/run_source_rules.rs:264`: `let groups = paths`
- `crates/crpg-server/tests/run_source_rules.rs:265`: `.iter()`
- `crates/crpg-server/tests/run_source_rules.rs:266`: `.filter(|path| path.starts_with("host/tests/g"))`
- `crates/crpg-server/tests/run_source_rules.rs:267`: `.count();`
- `crates/crpg-server/tests/run_source_rules.rs:268`: `assert!(`
- `crates/crpg-server/tests/run_source_rules.rs:269`: `groups >= 20,`
- `crates/crpg-server/tests/run_source_rules.rs:270`: `"the walk reaches the 20 host test group files, found {groups}"`
- `crates/crpg-server/tests/run_source_rules.rs:271`: `);`

### `tools/lint/*`

- No file under `tools/lint/` names `host.rs` or counts its lines (grep returns none). Relevant crate-list lines: `tools/lint/deps.py:69`: `"crpg-server":    (None, {"crpg-godot", "crpg-edit"}),`; `tools/lint/determinism.py:67`: `CRATES = ["crpg-core", "crpg-rules", "crpg-sim", "crpg-nav", "crpg-ai"]` (does not scan `crpg-server`).

### `docs/architecture/crpg-server.md`

- `docs/architecture/crpg-server.md:1677`: `- 2026-11-17 (UTC) · opencode-go/muse-spark-1.3-contributor + T037b · Noted fix round 3b's six `host.rs` unit tests for the surviving mutants (s11, b07, w09, p12, p22, p24) and the b03/p06 equivalence reports, so the doc records how the suite pins the multi-frame staging count, the handle sentinel, per-session withheld publication, 256-op chunking, empty-page capture and the page `event_seq` sentinel.`
- No line-count or `host.rs` line reference occurs in this file; its "Module flow" (`:66-150`) names the `host` module, not a file path, and has no F0d-2 file map yet.

### `crates/crpg-server/AGENTS.md`

- `crates/crpg-server/AGENTS.md:87`: `and the two projection helpers are private in `src/host.rs` and `src/host_v4.rs`.`
- `crates/crpg-server/AGENTS.md:91`: ``MoveSlot`, `MoveCacheEntry`, `MAX_MOVE_RECEIPT_BYTES`) is private in`
- `crates/crpg-server/AGENTS.md:92`: ``src/host_v4.rs`; the window, release and duplicate helpers are private in`
- `crates/crpg-server/AGENTS.md:93`: ``src/host.rs`.`
- `crates/crpg-server/AGENTS.md:131`: `check_frame}`. The per-session fence and proof and the `graces` map are`
- `crates/crpg-server/AGENTS.md:132`: `private in `src/host.rs`.`
- `crates/crpg-server/AGENTS.md:159`: `The `engaged` latch is private in `src/host.rs`; `legal_orders` is a second`
- `crates/crpg-server/AGENTS.md:165`: ``approachable` and `approach_step`, and the real-time admission in `admit``
- `crates/crpg-server/AGENTS.md:166`: `are private in `src/host.rs`. `approach_orders` is a third read beside`
- `crates/crpg-server/AGENTS.md:170`: ``turn_approach` and the turn-based admission with its follow-through strike`
- `crates/crpg-server/AGENTS.md:171`: `are private in `src/host.rs`. `approach_intents` is a fourth read beside`
- `crates/crpg-server/AGENTS.md:178`: `private in `src/host.rs` and `src/host/pages.rs`; `crpg_script` types are named`
- `crates/crpg-server/AGENTS.md:716`: `### Where the host's code lives (F0d-1)`
- `crates/crpg-server/AGENTS.md:718`: `- `src/host/frames.rs`: frame encoding, staging commits and egress pacing helpers.`
- `crates/crpg-server/AGENTS.md:719`: `- `src/host/grants.rs`: grant normalization, narrowing tests, lookup and entity mapping.`
- `crates/crpg-server/AGENTS.md:720`: `- `src/host/peer_view.rs`: `PeerView` projection and widening ops over one peer's grants.`
- `crates/crpg-server/AGENTS.md:721`: `- `src/host/receipts.rs`: receipt codes, throttle accounting and retry-cache helpers.`
- `crates/crpg-server/AGENTS.md:722`: `- `src/host/records.rs`: host record and captured outcome builders.`
- `crates/crpg-server/AGENTS.md:723`: `- `src/host/resolve.rs`: intent resolution, authority checks and lane-1 reset helpers.`
- `crates/crpg-server/AGENTS.md:724`: `- Unit tests live in `src/host/tests/` as one group file per test group; shared`
- `crates/crpg-server/AGENTS.md:725`: `helpers are `pub(super)` and imported in `tests/mod.rs`.`
- `crates/crpg-server/AGENTS.md:726`: `- Every new child file begins with `//! …` then `use super::*;`; moved items`
- `crates/crpg-server/AGENTS.md:727`: `widen only to `pub(super)`, never `pub(crate)` (except the four `grants``
- `crates/crpg-server/AGENTS.md:728`: `helpers that `quic.rs` imports through `host.rs`'s `pub(crate) use`).`
- `crates/crpg-server/AGENTS.md:729`: `- `#[cfg(test)] mod tests;` must stay the last item of `host.rs`: the source`
- `crates/crpg-server/AGENTS.md:730`: `fence cuts the file at that declaration, so declaring it earlier would drop`
- `crates/crpg-server/AGENTS.md:731`: `the rest of `host.rs` from the scan.`
- `crates/crpg-server/AGENTS.md:751`: `- 2026-11-17 (UTC) · opencode-go/muse-spark-1.3-contributor + T037b · Recorded fix round 3b's six `host.rs` unit tests for the surviving mutants (s11, b07, w09, p12, p22, p24) and the b03/p06 equivalence reports, so the contract knows the suite pins the multi-frame staging count, the handle sentinel, per-session withheld publication, 256-op chunking, empty-page capture and the page `event_seq` sentinel.`
- `crates/crpg-server/AGENTS.md:773`: `- 2026-12-22 (UTC) · opencode-go/deepseek-v4.1-flash + T177 · Documented the host split's six child files and `host/tests/` layout, the `use super::*;` convention, the `pub(super)`-only widening rule and the last-item fence trap, so later F0d splits and test moves follow the same structure.`

### Other path/`include_str!`/fence references

- `crates/crpg-server/src/host_v3.rs:8-9`: `//! world is ever stored, and the ledgers that pacing moves frames into stay in` / `//! `host.rs`.`
- `crates/crpg-server/tests/host_pages.rs:1371`: `let source = include_str!("../src/host/pages.rs");`
- `crates/crpg-server/tests/host_pages_contract.rs:1963`: `/// Reading 22(1): `src/host/pages.rs`, with `//` comments stripped, names none`
- `crates/crpg-server/tests/host_pages_contract.rs:1969`: `let source = include_str!("../src/host/pages.rs");`
- The only test that reads `host.rs` by path is `run_source_rules.rs:213` (`fs::read_to_string(src_root().join("host.rs"))`); no `include_str!` of `host.rs` remains in the repo. `include_str!` sites in `crates/crpg-server` are `src/host/ai.rs:303`, `src/host/tests/g01_session_defence.rs:46`, `src/host/tests/g03_host_records.rs:10`, `tests/host_pages.rs:1371`, `tests/host_pages_contract.rs:1969`.

## 9. Risks

- Visibility: 41 private methods in §4a need `pub(super)` when moved; existing child modules call private `host_route` (`host/ai.rs:424,462,474`) and `read_events` (`host/pages.rs:52`), and `host/tests/*.rs` calls other private methods listed in §4a; fields stay private because child modules may read parent private fields (`host/ai.rs:92`, `host/pages.rs:72`).
- `pub(crate)` moved method: `timer_epoch` (`host.rs:5743-5745`, `pub(crate)`), assigned `pacing.rs`; callers are `host.rs:3459,3582,3725,3877` (replication area) and `host/tests/g04_event_pages.rs:194,198,202,206,209,211,213,215,219,224,227,229,251,261` and `host/tests/g05_v3_outbox.rs:402`; no external crate caller found.
- Macros defined in `host.rs`: none (`macro_rules!` grep count 0 in `host.rs` and in `host/{frames,grants,pages,peer_view,receipts,records,resolve,ai}.rs`).
- `#[cfg]`-gated methods: none; the only `#[cfg(...)]` in `host.rs` is `#[cfg(test)]` at `:6414` on `mod tests;` (`:6415`), and `run_source_rules.rs:209-245` asserts those are the last two non-blank lines; `host/ai.rs:291` has its own `#[cfg(test)] mod tests`.
- Trait impls that must stay together and stay in `host.rs`: private `trait IntentHeader` with `impl IntentHeader for Frame` (`host.rs:909-916`) and `for IntentFrame` (`:918-925`); `impl fmt::Display for HostError` (`:710-741`, its literal `at host/admission` at `:739` must not change; `crpg-godot` asserts it per R5:171-174), `impl std::error::Error for HostError {}` (`:743`), `impl Default for HostSettings` (`:559-563`). No trait impl exists for `Host`; `Host` only inherent impl blocks in the crate are `host.rs:1073`, `host/ai.rs:83`, `host/pages.rs:41`.
- `include_str!`: no `include_str!` occurs in `host.rs`; `host/ai.rs:303` uses `include_str!("../../tests/fixtures/three_combatants.json")`, `host/tests/g01_session_defence.rs:46` and `g03_host_records.rs:10` use fixtures relative to `src/host/tests/`; moving more impl code does not change them.
- Fences/names: `run_source_rules.rs:250-271` requires `host/frames.rs`, `grants.rs`, `peer_view.rs`, `receipts.rs`, `records.rs`, `resolve.rs`, `tests/mod.rs` and at least 20 `host/tests/g*` files to exist; the walk (`run_source_rules.rs:58-91`) will automatically include new `host/*.rs` files, and `run_source_rules.rs:209-245` requires `mod tests;` last in `host.rs`.
- Existing child-module conventions T178 should account for: `host/ai.rs:12` uses explicit `use super::{Host, HostError, HOST_ROUTE_TAG};`, `host/pages.rs:17` uses explicit `use super::{Host, HostError, PageRun, PageTrigger, MAX_PAGE_RUNS};`, and the six F0d-1 child files use `use super::*;` (line 3 of each; `crates/crpg-server/AGENTS.md:726` says every new child begins with `//!` then `use super::*;`).

## Agent log

- 2026-12-22 (UTC) · opencode-go/deepseek-v4.1-flash + T178-facts · Wrote the doc-only F0d-2 host split fact pack from the current `host.rs`, `host/*.rs`, callers, tests and fences.
- 2026-12-24 (UTC) · claude-code/opus-5.5 (manager) + S142 final gate · Removed the blank line at the end of the file, because `git diff --check` on the batch failed on it.
