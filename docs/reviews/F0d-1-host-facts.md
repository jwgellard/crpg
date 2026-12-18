# F0d-1 host split fact pack

Doc-only facts for ADR-0039 row F0d-1 (`docs/adr/0039-crpg-range-and-scope.md:1788`), checked against the working tree at the base commit below. Facts only; recommendations appear only in §7.

## 1. Header

- Base commit: `b8ec8117baa37855b46bf6367625bb5336038c75` (`git rev-parse HEAD`).
- Date: 2026-12-18 (UTC).
- `wc -l`:
  - `crates/crpg-server/src/host.rs`: 13256 lines (line 13256 is the closing `}` of `mod tests`).
  - `crates/crpg-server/src/host/ai.rs`: 495 lines.
  - `crates/crpg-server/src/host/pages.rs`: 118 lines.
  - Other files under `crates/crpg-server/src/host/`: none (`ai.rs` and `pages.rs` are the only entries).

## 2. Test module map

- `mod tests` range: `crates/crpg-server/src/host.rs:7454` (`#[cfg(test)]`), `:7455` (`mod tests {`), closing `}` at `:13256`; range 7454–13256.
- `use` block (one line): `crates/crpg-server/src/host.rs:7456:     use super::*;`.
- Attributes: `#[cfg(test)]` at host.rs:7454 is the only `#[cfg(...)]` in the file; no `#[ignore]`, `#[should_panic]` or `#[allow]` occurs inside `mod tests`. Derives inside `mod tests`: `#[derive(Debug, PartialEq, Eq)]` 7575 on `struct SessionEvidence` 7576; `#[derive(Debug, PartialEq)]` 8795 on `struct StagingEvidence` 8796; `#[derive(Debug, Clone, Copy)]` 10289 on `enum Gated` 10290; `#[derive(Debug, PartialEq)]` 13162 on `struct Lane1Image` 13163. Constants `RECORD_BOUND` 7880 and `GATED` 10391 also sit at test-module level.
- Total `#[test]` count: 102 (all inside `mod tests`; no other `#[test]` in host.rs).

### Test groups

| Code | Lines | `#[test]` | Section comment / task | Helpers defined in range |
|---|---|---|---|---|
| G0 | 7455-7507 | 4 | (no section comment: host.rs unit tests) | — |
| G1 | 7508-7731 | 2 | snapshot-session defence-in-depth unit cases (S§11 cases 12–13) | `eid` 7510-7513, `full_grants` 7515-7541, `hide_b` 7543-7546, `fixture_host` 7548-7564, `ack_all` 7566-7571, `session_evidence` 7588-7605 |
| G2 | 7732-7788 | 1 | T047a read API smoke cases (the full suite is tests/host_legal.rs) | `net` 7734-7736 |
| G3 | 7789-8177 | 9 | T141s host records: the tail's private seams (S7) and bounds | `host_fixture_value` 7793-7807, `v2_host` 7809-7824, `all_actors` 7826-7830, `intent` 7832-7842, `rt3_with_order` 7846-7869, `round_started` 7871-7878 |
| G4 | 8178-8460 | 5 | T168b event pages: reservations, a refused pass, `Send` | `pages_quest` 8181-8205, `pages_g2` 8208-8229, `pages_interpreter` 8231-8246, `timer_settings` 8354-8359 |
| G5 | 8461-9087 | 9 | T141c: v3 outbox pacing and staging bounds (C9, C-5, C-11) | `v3_facts` 8463-8482, `drained_v3_host` 8486-8505, `load_outbox` 8509-8519, `logged` 8521-8528, `outbox_len` 8530-8533, `largest_body` 8586-8660, `staging_evidence` 8811-8833 |
| G6 | 9088-9299 | 6 | T141c fix round: review survivors (private-field cases) | `load_sizes` 9092-9102 |
| G7 | 9300-9777 | 5 | T141d: codes, candidates, fencing and page cutting (D5, D13, D14) | `candidate_table` 9399-9451, `fence_fixture` 9574-9619, `v3_intent` 9621-9637 |
| G8 | 9778-10077 | 6 | T141d review survivors (D-7, D-8, D-9, Reading 5) | `logged_ops` 9781-9790, `envelope` 9792-9802, `open_v3_host` 9805-9809, `rt3_v3_host` 9929-9947, `stuff_log` 9981-9992 |
| G9 | 10078-10164 | 4 | T141e: the in-flight throttle (E-2, E5) | — |
| G10 | 10165-10697 | 8 | T141e fix round: review survivors | `take_ops` 10168-10181, `clock_count` 10183-10187, `make_heartbeat_due` 10189-10198, `last_clock_tick` 10200-10208, `two_in_flight` 10301-10324, `throttle_of` 10326-10336, `set_throttle` 10338-10346, `rejected_bytes` 10348-10351, `gated` 10356-10384, `log_of` 10386-10389 |
| G11 | 10698-11011 | 3 | T037b fix round 2, part C: gaps 8-10 (unit) | `mv_value` 10700-10724, `mv_host` 10726-10741, `bind_v4` 10743-10745, `bind_v4_with` 10747-10767, `moved_envelope` 10769-10782, `plan_v4_ops` 10784-10800, `moved_entities` 10802-10809, `v3_ops_of` 10811-10818 |
| G12 | 11012-11103 | 4 | T037b fix round 3a, part A: unit tests for `plan_v4_stage` arms | `plan_v4_stage_of` 11014-11018 |
| G13 | 11104-11428 | 6 | T037b fix round 3b: the surviving mutants outside `plan_v4_stage` | `bind_v3` 11106-11126, `mv_many_value` 11130-11157, `many_grants` 11159-11185 |
| G14 | 11429-11791 | 5 | T037c: samples share the egress caps (C8) | `fill_log` 11433-11447, `v4_host_with_log` 11450-11470 |
| G15 | 11792-12066 | 4 | T037d fix round 3: mutant survivors | — |
| G16 | 12067-12196 | 3 | reconnect grace (T025b-i fix round 2a: mutants F2, F5, F7) | `empty_control` 12069-12071, `resume_proof` 12073-12075, `resume_request` 12077-12087 |
| G17 | 12197-12501 | 3 | reconnect grace (T025b-i fix round 2b: mutants F8, F11, F13) | `ticketed_snapshot` 12201-12209, `live_state` 12214-12224, `graced_state` 12227-12237, `resume_denied` 12239-12244, `resume_busy` 12246-12251 |
| G18 | 12502-13055 | 12 | T037c fix round: survivors F1-F11 (tests only) | `rt_mv_host` 12506-12529, `bind_m10` 12532-12539, `bind_drained_v4` 12542-12546, `metres` 12549-12551, `v4_declare_move` 12987-13005 |
| G19 | 13056-13255 | 3 | T155a: lane-1 reset at grace and resume (U1) | `lane1_loaded_host` 13060-13100, `lane1_image` 13174-13191, `assert_lane1_loaded` 13195-13206 |

### Helper functions in `mod tests` (73)

`G0`–`G19` are the group codes above. "Direct test groups" lists groups whose `#[test]` bodies name the helper; "Helpers using" lists other helpers that name it.

| Helper | Lines | Defined in | Direct test groups | Helpers using |
|---|---|---|---|---|
| `eid` | 7510-7513 | G1 | G2, G3, G4, G5, G6, G7, G8, G10, G11, G13, G18 | `full_grants`, `all_actors`, `v3_facts`, `drained_v3_host`, `candidate_table`, `fence_fixture`, `rt3_v3_host`, `two_in_flight`, `bind_v4_with`, `bind_v3`, `v4_host_with_log` |
| `full_grants` | 7515-7541 | G1 | G1, G2, G3, G5, G6, G10, G11, G12, G13, G16 | `rt3_with_order`, `drained_v3_host`, `fence_fixture`, `rt3_v3_host`, `two_in_flight`, `v4_host_with_log`, `ticketed_snapshot`, `bind_drained_v4` |
| `hide_b` | 7543-7546 | G1 | G1, G10 | — |
| `fixture_host` | 7548-7564 | G1 | G1, G2, G16, G17 | — |
| `ack_all` | 7566-7571 | G1 | G1, G5, G10, G16 | `drained_v3_host`, `fence_fixture`, `logged_ops`, `rt3_v3_host`, `two_in_flight`, `v4_host_with_log`, `bind_drained_v4` |
| `session_evidence` | 7588-7605 | G1 | G1 | — |
| `net` | 7734-7736 | G2 | G2, G3, G7, G8, G11, G13, G14, G15, G18 | `intent`, `rt3_with_order`, `largest_body`, `candidate_table`, `v3_intent`, `v4_declare_move`, `lane1_loaded_host` |
| `host_fixture_value` | 7793-7807 | G3 | — | `v2_host`, `fence_fixture`, `mv_value` |
| `v2_host` | 7809-7824 | G3 | G3, G4, G5, G6, G10, G11 | `rt3_with_order`, `drained_v3_host`, `fence_fixture`, `rt3_v3_host`, `two_in_flight`, `v4_host_with_log` |
| `all_actors` | 7826-7830 | G3 | G3, G5 | `rt3_with_order` |
| `intent` | 7832-7842 | G3 | G2, G5 | `rt3_with_order` |
| `rt3_with_order` | 7846-7869 | G3 | G3 | — |
| `round_started` | 7871-7878 | G3 | G3, G4, G7, G8, G11 | — |
| `pages_quest` | 8181-8205 | G4 | — | `pages_interpreter` |
| `pages_g2` | 8208-8229 | G4 | G4 | — |
| `pages_interpreter` | 8231-8246 | G4 | G4 | — |
| `timer_settings` | 8354-8359 | G4 | G4, G10 | — |
| `v3_facts` | 8463-8482 | G5 | G5, G6, G10, G13 | `drained_v3_host`, `fence_fixture`, `rt3_v3_host`, `two_in_flight`, `bind_v4`, `bind_v3`, `v4_host_with_log` |
| `drained_v3_host` | 8486-8505 | G5 | G5, G6, G7, G10, G14, G17 | `open_v3_host` |
| `load_outbox` | 8509-8519 | G5 | G5 | — |
| `logged` | 8521-8528 | G5 | G5, G6, G7, G14, G18 | — |
| `outbox_len` | 8530-8533 | G5 | G5, G6, G14, G18 | — |
| `largest_body` | 8586-8660 | G5 | G5 | — |
| `staging_evidence` | 8811-8833 | G5 | G5, G6 | — |
| `load_sizes` | 9092-9102 | G6 | G6, G14, G18 | — |
| `candidate_table` | 9399-9451 | G7 | G7 | — |
| `fence_fixture` | 9574-9619 | G7 | G7 | — |
| `v3_intent` | 9621-9637 | G7 | G7, G10 | `rejected_bytes` |
| `logged_ops` | 9781-9790 | G8 | G8 | — |
| `envelope` | 9792-9802 | G8 | G8, G11 | — |
| `open_v3_host` | 9805-9809 | G8 | G8 | — |
| `rt3_v3_host` | 9929-9947 | G8 | G8 | — |
| `stuff_log` | 9981-9992 | G8 | G8 | — |
| `take_ops` | 10168-10181 | G10 | G10 | — |
| `clock_count` | 10183-10187 | G10 | G10 | — |
| `make_heartbeat_due` | 10189-10198 | G10 | G10 | — |
| `last_clock_tick` | 10200-10208 | G10 | G10 | `make_heartbeat_due` |
| `two_in_flight` | 10301-10324 | G10 | — | `gated` |
| `throttle_of` | 10326-10336 | G10 | G10 | — |
| `set_throttle` | 10338-10346 | G10 | G10 | `gated` |
| `rejected_bytes` | 10348-10351 | G10 | — | `gated` |
| `gated` | 10356-10384 | G10 | G10 | — |
| `log_of` | 10386-10389 | G10 | G10 | — |
| `mv_value` | 10700-10724 | G11 | — | `mv_host`, `mv_many_value`, `rt_mv_host` |
| `mv_host` | 10726-10741 | G11 | G11, G12, G13, G18 | — |
| `bind_v4` | 10743-10745 | G11 | G11, G12, G13 | `bind_drained_v4` |
| `bind_v4_with` | 10747-10767 | G11 | G11 | `bind_v4` |
| `moved_envelope` | 10769-10782 | G11 | G11, G13 | — |
| `plan_v4_ops` | 10784-10800 | G11 | G11 | — |
| `moved_entities` | 10802-10809 | G11 | G11 | — |
| `v3_ops_of` | 10811-10818 | G11 | G11 | — |
| `plan_v4_stage_of` | 11014-11018 | G12 | G12, G13 | — |
| `bind_v3` | 11106-11126 | G13 | G13 | — |
| `mv_many_value` | 11130-11157 | G13 | G13 | — |
| `many_grants` | 11159-11185 | G13 | G13 | — |
| `fill_log` | 11433-11447 | G14 | G14 | `v4_host_with_log` |
| `v4_host_with_log` | 11450-11470 | G14 | G14, G15, G18 | `lane1_loaded_host` |
| `empty_control` | 12069-12071 | G16 | G16 | `ticketed_snapshot` |
| `resume_proof` | 12073-12075 | G16 | G16, G17, G19 | `ticketed_snapshot`, `lane1_loaded_host` |
| `resume_request` | 12077-12087 | G16 | G16, G17, G19 | — |
| `ticketed_snapshot` | 12201-12209 | G17 | G17 | — |
| `live_state` | 12214-12224 | G17 | G17 | — |
| `graced_state` | 12227-12237 | G17 | G17 | — |
| `resume_denied` | 12239-12244 | G17 | G17, G19 | — |
| `resume_busy` | 12246-12251 | G17 | G17 | — |
| `rt_mv_host` | 12506-12529 | G18 | G18 | — |
| `bind_m10` | 12532-12539 | G18 | G18 | — |
| `bind_drained_v4` | 12542-12546 | G18 | G18 | — |
| `metres` | 12549-12551 | G18 | G18 | — |
| `v4_declare_move` | 12987-13005 | G18 | G18 | — |
| `lane1_loaded_host` | 13060-13100 | G19 | G19 | — |
| `lane1_image` | 13174-13191 | G19 | G19 | `assert_lane1_loaded` |
| `assert_lane1_loaded` | 13195-13206 | G19 | G19 | — |

### Private `Host` fields used by `mod tests` (14)

`Host` fields have no `pub` (`crates/crpg-server/src/host.rs:998-1046`). Fields used directly in `mod tests`:

| Field | Declaration | First test use |
|---|---|---|
| `history` | host.rs:1000 | host.rs:7885 |
| `last_now_ms` | host.rs:1002 | host.rs:11945 |
| `next_handle` | host.rs:1003 | host.rs:11265 |
| `sessions` | host.rs:1004 | host.rs:7589 |
| `graces` | host.rs:1007 | host.rs:12228 |
| `egress_bytes` | host.rs:1010 | host.rs:7603 |
| `captures` | host.rs:1013 | host.rs:7896 |
| `capture_lens` | host.rs:1014 | host.rs:7898 |
| `capture_bytes` | host.rs:1015 | host.rs:7888 |
| `last_capture` | host.rs:1017 | host.rs:8052 |
| `ingress_caps` | host.rs:1018 | host.rs:11864 |
| `egress_caps` | host.rs:1019 | host.rs:7613 |
| `settings` | host.rs:1021 | host.rs:8856 |
| `timer` | host.rs:1023 | host.rs:8418 |

Unused directly in `mod tests` (method calls of the same name do not count as field use): `config` 999, `closed` 1001, `ingress` 1008, `ingress_bytes` 1009 (test lines 11872/11897 access `session.ingress_bytes`), `executions` 1011, `last_combat_error` 1012, `capture_acknowledged` 1016, `rates` 1020, `paused` 1022, `timer_epoch` 1024, `nav` 1027, `ai_turn` 1030, `engaged` 1033, `approaches` 1036, `next_move_order` 1039, `pages` 1042, `page_runs` 1045.

### Private free functions used by `mod tests` (10)

All free functions are declared outside `mod tests` (§3); these private ones are called or named from `mod tests` (visible via `use super::*;` at host.rs:7456):

| Function | Lines called from `mod tests` |
|---|---|
| `map_codec` | 7504 |
| `commit_v3_stage` | 8868 |
| `queue_samples` | 11483, 11498, 11519, 11770, 11783, 12025, 12058, 12563, 12573, 12587, 12612, 12624, 12635, 12651, 12814, 12847, 12872, 12920, 12978, 13087 |
| `lane_of` | 11650, 11908, 13090, 13114, 13127, 13140, 13253 |
| `code` | 9351, 9352, 9371, 9372 |
| `refusal_code` | 9353, 9355, 9373 |
| `trusted_code` | 9356, 9378, 9388, 9392 |
| `trusted_status` | 9382, 9385 |
| `receipt_op_v3` | 10971, 11004, 11391, 11411 |
| `build_host_record` | 7922, 7936, 7939, 7945, 7949, 7953 |

`lane_of` is called with the explicit `super::lane_of` path at 11650, 11908, 13090, 13114, 13127, 13140 and 13253.

Seven further local `fn` items are nested inside test bodies (not module-level helpers): `is_send` 8350 inside `a_bound_host_is_send` (G4); `stage_for` 8840 and `commit` 8862 inside `b8_staging_counts_every_frame` (G5); `bare_facts` 10944 inside `t037b_gap10_page_order_is_receipt_enters_events_rest` (G11); `expected` 11541 inside `host_egress_tracks_lane1_through_admit_release_take_resend_and_fence` (G14); `stage` 12893 and `with_sample` 12915 inside `stage_room_counts_lane1` (G18).

## 3. Free functions outside `mod tests` (41)

All are at column 0 in `crates/crpg-server/src/host.rs` between line 6388 and line 7452. None is named in `host/ai.rs` or `host/pages.rs` (grep for all 41 names in both files returns 0 matches), so no row is marked as used by either child module. "Callers" gives `impl Host` method names with one line (and `(+N)` for additional call sites of the same method); rows with only non-method callers name the calling free function or `PeerView` method. External files are outside `host.rs`.

| Function | Lines | Visibility | `impl Host` / in-file callers (host.rs line) | Other files calling it |
|---|---|---|---|---|
| `map_codec` | 6388-6397 | private | `Host::admit` 2287; also `fn move_codec_code` 6402 | — |
| `move_codec_code` | 6401-6403 | private | `Host::ingest_move` 4289 | — |
| `receipt_op` | 6405-6418 | private | `Host::receipt_frame` 2773; `Host::capture_accepted` 2948; `Host::receipt_template_len` 3118 | — |
| `health_op` | 6420-6427 | private | `Host::capture_accepted` 2967; `PeerView::full_state_ops` 7381; `fn widening_ops` 7445 | — |
| `turn_op` | 6429-6434 | private | `Host::capture_accepted` 2970; `PeerView::full_state_ops` 7385; `fn widening_ops` 7448 | — |
| `encode_frame` | 6438-6468 | private | `Host::receipt_frame` 2779; `Host::capture_accepted` 2980; `Host::receipt_template_len` 3124; `Host::chunk_frames` 3188 | — |
| `push_frames` | 6470-6493 | private | `Host::bind` 1628; `Host::set_grants` 2006; `Host::cache_hit` 2719; `Host::commit_rejection` 2837; `Host::capture_accepted` 3057; `Host::stage_snapshot` 3303; `Host::try_resync` 3588; `Host::commit_v3` 4036; `Host::commit_resume_snapshot` 6376 | — |
| `receipt_gate` | 6498-6505 | private | `Host::reject` 2655; `Host::cache_hit` 2701 | — |
| `record_throttle` | 6509-6513 | private | `Host::cache_hit` 2720; `Host::commit_rejection` 2838 | — |
| `commit_v3_stage` | 6524-6584 | private | `Host::bind_v3_peer` 1734; `Host::bind_v4_peer` 1785; `Host::set_v3_grants` 2030; `Host::commit_v3` 4009; `Host::ingest_transfer` 4846; `Host::resume_peer` 6193 | — |
| `pace_session` | 6590-6617 | private | `Host::pace` 3573; `Host::acknowledge_delivery` 4169; also `fn commit_v3_stage` 6583 | — |
| `project_session_samples` | 6622-6641 | private | `Host::project_tick_samples` 4721 | — |
| `queue_samples` | 6647-6677 | private | `Host::project_tick_samples` 4725 | — |
| `normalize_fact_grants` | 6681-6695 | `pub(crate)` | `Host::bind_v3_peer` 1721; `Host::bind_v4_peer` 1765; `Host::set_fact_grants` 1873 | `crates/crpg-server/src/quic.rs:2545` (import quic.rs:48) |
| `try_consume_failure` | 6698-6702 | private | `Host::cache_hit` 2712; `Host::commit_rejection` 2834; `Host::move_duplicate` 4481; `Host::release_move_receipts` 4703 | — |
| `cache_insert` | 6706-6717 | private | `Host::commit_rejection` 2845; `Host::capture_accepted` 3072 | — |
| `normalize_control` | 6719-6727 | `pub(crate)` | `Host::bind` 1610; `Host::bind_v3_peer` 1719; `Host::bind_v4_peer` 1763; `Host::set_control` 2053 | `crates/crpg-server/src/quic.rs:2498` (also 2543, 2682; import quic.rs:48) |
| `normalize_grants` | 6729-6750 | `pub(crate)` | `Host::bind` 1611; `Host::bind_v3_peer` 1720; `Host::bind_v4_peer` 1764; `Host::set_grants` 1958; `Host::set_v3_grants` 2021 | `crates/crpg-server/src/quic.rs:2499` (also 2544, 2607; import quic.rs:48) |
| `disclosure_flags` | 6752-6765 | private | only `fn is_narrowing` 6778; reached from `Host::set_grants` 1965 and `Host::set_v3_grants` 2023 | via `is_narrowing`: `crates/crpg-server/src/quic.rs:2616` |
| `lookup` | 6767-6773 | private | `Host::legal_intents` 1236; `Host::legal_orders` 1294; `Host::approach_orders` 1373; `Host::approach_intents` 1446; `Host::plan_v3_page` 3638; `Host::plan_v4_page` 3776; `PeerView::net_if` 7214; `PeerView::grant` 7222; also free fns `is_narrowing` 6779, `resolve_action` 6831/6841, `resolve_v3` 6879/6886, `resolve_move_actor` 6924, `legal_body` 7102 | — |
| `is_narrowing` | 6776-6794 | `pub(crate)` | `Host::set_grants` 1965; `Host::set_v3_grants` 2023 | `crates/crpg-server/src/quic.rs:2616` (import quic.rs:48) |
| `plan_map` | 6799-6825 | private | `Host::bind` 1621; `Host::set_grants` 1959 | — |
| `resolve_action` | 6829-6858 | private | `Host::admit` 2360 | — |
| `resolve_v3` | 6864-6911 | private | `Host::admit` 2359 | — |
| `resolve_move_actor` | 6916-6929 | private | `Host::ingest_move` 4362 | — |
| `lane_of` | 6932-6934 | private | `Host::ingest_move` 4318 (+1); `Host::move_duplicate_kind` 4432; `Host::move_duplicate` 4453; `Host::decide_move_window` 4496; `Host::move_slot_actor` 4534; `Host::decide_move_slot` 4546 | — |
| `lane_of_mut` | 6937-6939 | private | `Host::ingest_move` 4338 (+2); `Host::move_duplicate` 4483; `Host::decide_move_slot` 4566 | — |
| `reset_lane1` | 6944-6956 | private | `Host::begin_grace` 5972; `Host::resume_peer` 6180 | — |
| `id_map` | 6960-6977 | private | `Host::plan_v3_page` 3668 (+1); `Host::plan_v4_page` 3810 (+1) | — |
| `code` | 6981-6994 | private | `Host::admit` 2428 (+2); also `fn refusal_code` 7000 | — |
| `refusal_code` | 6998-7004 | private | `Host::admit` 2406 (+3) | — |
| `trusted_code` | 7008-7040 | private | only `fn trusted_status` 7046; reached from `Host::reject` 2674 and `Host::cache_hit` 2736 | — |
| `trusted_status` | 7043-7048 | private | `Host::reject` 2674; `Host::cache_hit` 2736; `Host::receipt_frame` 2777; `Host::receipt_template_len` 3122; `Host::cached_status` 4872 | — |
| `receipt_op_v3` | 7051-7059 | private | `Host::receipt_frame` 2754; `Host::receipt_template_len` 3100; `Host::decide_v3_pages` 3975 | — |
| `body_v3` | 7063-7075 | private | `Host::canonical` 2233 | — |
| `approachable` | 7080-7088 | private | `Host::approach_orders` 1385; `Host::turn_approach` 1490; `Host::admit` 2402 | — |
| `legal_body` | 7092-7114 | private | `Host::legal_intents` 1245; `Host::legal_orders` 1301; `Host::approach_orders` 1388; `Host::approach_intents` 1471 | — |
| `involved_entities` | 7118-7133 | private | `Host::capture_accepted` 2935 | — |
| `build_host_record` | 7142-7167 | private | `Host::read_host_record` 5437 | — |
| `capture_outcome` | 7169-7203 | private | `Host::capture_accepted` 2931 (the mention at 2553 is a doc comment) | — |
| `widening_ops` | 7422-7452 | private | `Host::set_grants` 1997 | — |

Non-`fn` top-level item between the free functions: `const V3_ENCODE: &str` at host.rs:6516.

## 4. `PeerView` and `widening_ops`

- `struct PeerView<'a>` at `crates/crpg-server/src/host.rs:7206-7209`, private (no `pub`), doc at 7205. Fields: `grants: &'a DisclosureGrants` at 7207 and `map: &'a BTreeMap<EntityId, NetId>` at 7208, both private.
- `impl PeerView<'_>` at 7211-7417; all nine methods are private: `net_if` 7213-7219, `grant` 7221-7223, `candidate` 7228-7287, `candidate_v3` 7293-7324, `health` 7328-7337, `health_entries` 7340-7347, `turn` 7351-7362, `full_state_ops` 7366-7388, `snapshot_body` 7393-7416.
- Constructors in production code: `Session::view` 827-831 (828), `Host::set_grants` 1993, `Host::stage_snapshot` 3244, `Host::plan_v3_page` 3669 and 3732, `Host::plan_v4_page` 3811 and 3884, `Host::plan_resume_snapshot` 6284, `Host::commit_resume_snapshot` 6340. Tests construct it at 9457 and 9549.
- Field readers: `self.grants` at 7214, 7222, 7267, 7277, 7301, 7305, 7352; `self.map` at 7218, 7359. `widening_ops` reads `new.map` at 7427-7428 and 7438-7439, `old.map` at 7430, `old.health` at 7441, `new.health` at 7442, `old.turn` at 7446 and `new.turn` at 7447.
- Method call sites (readers of projected facts): `view.candidate` 2958, `view.health_entries` 2964, `view.turn` 2965, `session.view().full_state_ops` 3203, `view.snapshot_body` 3248, 6288, 6344, `peer_view.candidate_v3` 3676, `after.health_entries`/`after.turn` 3738-3739 and 3890-3891, `after.candidate_v3` 3831; tests call `view.candidate_v3` at 9462 and `hidden.candidate_v3` at 9554.
- `fn widening_ops` at `crates/crpg-server/src/host.rs:7422-7452`, private (no `pub`), doc at 7419-7421; arguments `world`, `old: &PeerView`, `new: &PeerView` at 7423-7425. Called only at `crates/crpg-server/src/host.rs:1997` (`Host::set_grants`). It calls `health_op` at 7445 and `turn_op` at 7448.

## 5. Existing child-module pattern

- Declarations in `crates/crpg-server/src/host.rs`: line 104 `mod ai;`, line 105 `pub use ai::{AiBudget, AiReport, AiStep, MVP_AI_BUDGET};`, line 106 `mod pages;`. No `#[path]` attribute occurs in `host.rs`, `host/ai.rs` or `host/pages.rs`; the files resolve as `crates/crpg-server/src/host/ai.rs` and `crates/crpg-server/src/host/pages.rs`.
- `host/ai.rs`: imports at 9 `use crpg_core::EntityId;`, 10 `use crpg_sim::{CombatAction, EncounterMode};`, 12 `use super::{Host, HostError, HOST_ROUTE_TAG};`. Public items re-exported by host.rs:105: `pub struct AiBudget` 19 (pub fields 22, 24), `pub const MVP_AI_BUDGET` 28, `pub enum AiStep` 35, `pub struct AiReport` 63 (pub fields 65, 69). Crate-private: `pub(crate) struct AiTurn` 74 with `pub(crate)` fields 76, 78, 80; used by `Host` at host.rs:1030. `impl Host` at 83: `pub fn drive_ai` 85, private methods `drive_turn_based` 180, `drive_real_time` 232, `apply` 266. Its own `#[cfg(test)] mod tests` is at 291-495 (`mod tests {` 292; `use` lines 293-301; two `#[test]` at 412 and 483).
- `host/pages.rs`: imports at 14 `use crpg_script::{Interpreter, Limits, ScriptEvent};`, 15 `use crpg_sim::{HistoryEvent, SimEvent};`, 17 `use super::{Host, HostError, PageRun, PageTrigger, MAX_PAGE_RUNS};`. `pub(super) struct BoundPages` 21 with `pub(super)` fields `interpreter` 23 and `limits` 25; `pub(super) enum PassResult` 30; `impl Host` 41 with `pub(super) fn page_events` 47, `pub(super) fn run_page_pass_range` 67 and `pub(super) fn run_page_pass` 85. No `mod tests` and no `#[cfg(test)]` occurs in pages.rs.
- Visibility conventions: `ai.rs` uses `pub` for the four items re-exported at host.rs:105 and `pub(crate)` for `AiTurn` (74); `pages.rs` uses `pub(super)` for every type, field and `impl Host` method the parent module consumes. `host.rs` names child items as `ai::AiTurn` (1030), `pages::BoundPages` (1042, 1173) and `pages::PassResult` (2885, 2890).

## 6. References from outside `host.rs`

Literal `host.rs` / `src/host.rs` path or line-count references:

- `crates/crpg-server/src/lib.rs:44: pub mod host;` (adjacent `crates/crpg-server/src/lib.rs:45: mod host_v3;`, `:46: mod host_v4;`; doc links name `host::Host` at lib.rs:10, 24, 31, 37).
- `crates/crpg-server/src/host_v3.rs:9: //! `host.rs`.` — the only literal `host.rs` occurrence in `crates/crpg-server/src/` outside host.rs itself.
- `crates/crpg-server/tests/run_source_rules.rs:14:     ("host.rs", include_str!("../src/host.rs")),` — reads the whole file; `SOURCES` is at lines 13-25 and names the eleven top-level files only.
- `crates/crpg-server/tests/run_source_rules.rs:44-49` (`shipped`): strips from a line equal to `#[cfg(test)]` when the next line `starts_with("mod tests")` (line 46), so the inline `mod tests` at host.rs:7454-13256 is currently cut before token scanning. `crates/crpg-server/tests/run_source_rules.rs:120-131` (`source_scan_covers_the_tree`) reads only direct entries of `src` and filters `name.ends_with(".rs")`, so it does not enumerate `src/host/`.
- `crates/crpg-server/tests/host_pages.rs:1371:     let source = include_str!("../src/host/pages.rs");`
- `crates/crpg-server/tests/host_pages_contract.rs:1963: /// Reading 22(1): `src/host/pages.rs`, with `//` comments stripped, names none` and `:1969:     let source = include_str!("../src/host/pages.rs");`
- Doc comments in test files naming `src/host.rs` (line content):
  - `crates/crpg-server/tests/host_ops.rs:5: //! `src/host.rs`; later parts add the pause, v3 and timer cases.)`
  - `crates/crpg-server/tests/host_ops.rs:612: /// `validate_action` runs the same checks; `src/host.rs` has a unit test.)`
  - `crates/crpg-server/tests/host_pause.rs:5: //! B-8 are unit tests in `src/host.rs`: neither is reachable through the`
  - `crates/crpg-server/tests/host_reconnect.rs:1: //! T025b-i acceptance suite: authenticated reconnect grace (`host.rs`).`
  - `crates/crpg-server/tests/host_reconnect_v4.rs:3: //! H-1 to H-6, tests V1 to V6; U1 is a unit test in `src/host.rs`).`
  - `crates/crpg-server/tests/host_records.rs:3: //! in `src/host.rs` and `src/checkpoint.rs`.)`
  - `crates/crpg-server/tests/host_v3_publish.rs:2: //! D5, D13 and D14 are the unit tests in `src/host.rs`): v3 publication, public`
  - `crates/crpg-server/tests/host_v3_session.rs:2: //! pacing unit test in `src/host.rs`, with the staging-bound cases beside it):`
  - `crates/crpg-server/tests/host_v3_timing.rs:2: //! in `src/host.rs`): v3 timing, public API only.`
  - `crates/crpg-server/tests/host_v4_move.rs:2: //! test in `src/host.rs`): the turn-based `DeclareMove`, its retry, and the`
  - `crates/crpg-server/tests/host_v4_session.rs:2: //! are the unit tests in `src/host_v4.rs` and `src/host.rs`): protocol v4`
- `tools/lint/*.py`: no `host.rs` or `src/host.rs` occurrence in `tools/lint/deps.py`, `tools/lint/determinism.py`, `tools/lint/test_deps.py` or `tools/lint/test_determinism.py`. `tools/lint/deps.py:69:     "crpg-server":    (None, {"crpg-godot", "crpg-edit"}),` names the crate; `tools/lint/determinism.py:67: CRATES = ["crpg-core", "crpg-rules", "crpg-sim", "crpg-nav", "crpg-ai"]` does not scan `crpg-server`.
- `tools/tests/fixtures/brief/T023b.md` (fixture brief, not a gate) mentions `host.rs` at lines 213, 530, 1359, 1427, 2176.
- Other modules import the `crate::host` module (not the file path): `crates/crpg-server/src/checkpoint.rs:50`, `quic.rs:47`, `quic.rs:2962`, `run.rs:23`, `run.rs:977`, `save.rs:35`, `main.rs:32`.
- Crate doc outside the listed surfaces: `crates/crpg-server/AGENTS.md:76, 82, 121, 148, 155, 160, 167, 720` name `src/host.rs` (line 167 also names `src/host/pages.rs`).

## 7. Risks

- `PeerView` (host.rs:7206-7209), its fields `grants` 7207 / `map` 7208 and its nine methods 7213-7416 are private; `Host::set_grants` constructs it at host.rs:1993 and tests construct it at 9457 and 9549 and call `candidate_v3` at 9462/9554 — moving `PeerView` to a child/sibling file without visibility widening makes those uses unreachable (`host.rs:7206`, `host.rs:1993`, `host.rs:9457`).
- `widening_ops` (host.rs:7422-7452) is private and called from `Host::set_grants` at host.rs:1997; it also calls private `health_op` (7445) and `turn_op` (7448), so it needs at least `pub(super)` visibility or a sibling-visible path if moved out of host.rs (`host.rs:7422`, `host.rs:1997`).
- Private free functions called from `impl Host` methods (e.g. `lookup` host.rs:6767 called at 1236, `lane_of` 6932 called at 4318, `build_host_record` 7142 called at 5437) become invisible across a child-module boundary unless raised to `pub(super)` or moved with the caller; `pub(crate)` functions `normalize_control` 6719, `normalize_grants` 6729, `normalize_fact_grants` 6681 and `is_narrowing` 6776 are already called from `quic.rs` (quic.rs:2498, 2499, 2545, 2616).
- `mod tests` uses `use super::*;` (host.rs:7456) and directly accesses private `Host` fields (14 names in §2, e.g. `host.sessions` 7589, `host.egress_bytes` 7603, `host.captures` 7896), private free functions (§2: e.g. `map_codec` 7504, `build_host_record` 7922, `commit_v3_stage` 8868), private `PeerView` fields (9457-9460, 9549-9552) and private `Session` fields (e.g. `session.grants` 7591, `session.log` 7594, `session.v3` 8511); moving `mod tests` to a sibling module of the moved items requires those items to be `pub(super)` (`host.rs:7456`, `host.rs:7589`, `host.rs:9457`).
- `#[path]` attributes: none occur in `host.rs`, `host/ai.rs` or `host/pages.rs`; child modules rely on default resolution from `mod ai;` (host.rs:104) and `mod pages;` (host.rs:106) to `src/host/ai.rs` and `src/host/pages.rs` (host.rs:104, host.rs:106).
- `include_str!` paths: `crates/crpg-server/src/host.rs:7550` and `:7795` use the relative path `../tests/fixtures/three_combatants.json` from `src/host.rs`; a moved test file under `src/host/` changes the relative depth (`src/host/tests.rs` would need `../../tests/fixtures/...`). External `include_str!` of the file: `crates/crpg-server/tests/run_source_rules.rs:14` (`../src/host.rs`); external `include_str!` of the child file: `crates/crpg-server/tests/host_pages.rs:1371` and `host_pages_contract.rs:1969` (`../src/host/pages.rs`).
- Macros defined in `host.rs`: none (`macro_rules!` has 0 occurrences in `host.rs`, `host/ai.rs` and `host/pages.rs`).
- `run_source_rules.rs` strips the test module only when `#[cfg(test)]` (exact line) is followed by a line starting with `mod tests` (`crates/crpg-server/tests/run_source_rules.rs:44-49`); its `SOURCES` list has only top-level `src/*.rs` names (lines 13-25) and `source_scan_covers_the_tree` enumerates direct `src` entries only (lines 120-131), so a moved `host/tests/*` file is outside that fence; `host/pages.rs` has its own fence tests at `crates/crpg-server/tests/host_pages.rs:1371` and `host_pages_contract.rs:1969`.

## Agent log

- 2026-12-18 (UTC) · opencode-go/deepseek-v4.1-flash + T177-facts · Wrote the doc-only F0d-1 host split fact pack from the current `host.rs`, `host/ai.rs`, `host/pages.rs`, callers, tests and fences.
