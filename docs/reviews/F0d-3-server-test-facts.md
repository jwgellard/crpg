# F0d-3 server test facts

- Base commit: `92812f1c11c0b407c09f7da0e4c2e9d5cc63c02c` (`git rev-parse HEAD`)
- Date: 2026-12-22 (UTC)
- Scope: ADR-0039 row F0d-3 (`docs/adr/0039-crpg-range-and-scope.md:1790`), R5 F10 and its row F0d-4 (`docs/reviews/architecture-2026-12/R5-code-structure.md:45`, `:433-472`, `:563`).

## 1. Files and existing support module

`git rev-parse HEAD` = `92812f1c11c0b407c09f7da0e4c2e9d5cc63c02c`. Date: 2026-12-22 (UTC).

Files in `crates/crpg-server/tests/` and its subfolders, with `wc -l` each (46 files, 66449 lines total):

| File (under `crates/crpg-server/tests/`) | Lines |
|---|---:|
| `audit_gaps.rs` | 197 |
| `dedicated_smoke.rs` | 1293 |
| `fixtures/three_combatants.json` | 375 |
| `host_ai.rs` | 1303 |
| `host_ai_contract.rs` | 1601 |
| `host_approach_rt.rs` | 1822 |
| `host_approach_tb.rs` | 1146 |
| `host_capture.rs` | 2769 |
| `host_engage.rs` | 453 |
| `host_lane1.rs` | 3592 |
| `host_legal.rs` | 678 |
| `host_nav.rs` | 1361 |
| `host_ops.rs` | 1136 |
| `host_pages.rs` | 1391 |
| `host_pages_contract.rs` | 1989 |
| `host_pause.rs` | 1687 |
| `host_quic.rs` | 2447 |
| `host_quic_move.rs` | 2907 |
| `host_quic_move_resume.rs` | 1352 |
| `host_quic_resume.rs` | 1398 |
| `host_quic_transfer.rs` | 1907 |
| `host_rate_policy.rs` | 257 |
| `host_reconnect.rs` | 1927 |
| `host_reconnect_contract.rs` | 603 |
| `host_reconnect_v4.rs` | 1085 |
| `host_records.rs` | 1204 |
| `host_records_contract.rs` | 2114 |
| `host_rt_fight.rs` | 1039 |
| `host_save.rs` | 1395 |
| `host_script_state.rs` | 343 |
| `host_transfer.rs` | 2331 |
| `host_v3_publish.rs` | 2331 |
| `host_v3_session.rs` | 1870 |
| `host_v3_timing.rs` | 982 |
| `host_v4_move.rs` | 1579 |
| `host_v4_session.rs` | 2730 |
| `run_dedicated.rs` | 1038 |
| `run_intake_observer.rs` | 613 |
| `run_loop.rs` | 2874 |
| `run_loop_contract.rs` | 1154 |
| `run_loop_v4.rs` | 1271 |
| `run_runner.rs` | 815 |
| `run_source_rules.rs` | 361 |
| `server_binary.rs` | 1483 |
| `server_binary_movement.rs` | 1033 |
| `support/quic_host_rig.rs` | 1213 |

Existing support module:

- `support/quic_host_rig.rs` exists (1,213 lines, `crates/crpg-server/tests/support/quic_host_rig.rs`). Its line 1 is `#![allow(dead_code)] // Test support: each case uses a different subset of these helpers.`
- There is no `tests/support/mod.rs`, no `tests/common.rs` and no `tests/common/` directory.
- No file declares `mod support;` in `crates/crpg-server/tests/`. The existing module is included by path in 10 test files, each with `#[path = "support/quic_host_rig.rs"]` followed by `mod rig;`:

  - `dedicated_smoke.rs:15`: `#[path = "support/quic_host_rig.rs"]`; `dedicated_smoke.rs:16`: `mod rig;`
  - `host_quic.rs:21`: `#[path = "support/quic_host_rig.rs"]`; `host_quic.rs:22`: `mod rig;`
  - `host_quic_move.rs:18`: `#[path = "support/quic_host_rig.rs"]`; `host_quic_move.rs:19`: `mod rig;`
  - `host_quic_move_resume.rs:14`: `#[path = "support/quic_host_rig.rs"]`; `host_quic_move_resume.rs:15`: `mod rig;`
  - `host_quic_resume.rs:14`: `#[path = "support/quic_host_rig.rs"]`; `host_quic_resume.rs:15`: `mod rig;`
  - `host_quic_transfer.rs:15`: `#[path = "support/quic_host_rig.rs"]`; `host_quic_transfer.rs:16`: `mod rig;`
  - `run_dedicated.rs:12`: `#[path = "support/quic_host_rig.rs"]`; `run_dedicated.rs:13`: `mod rig;`
  - `run_intake_observer.rs:9`: `#[path = "support/quic_host_rig.rs"]`; `run_intake_observer.rs:10`: `mod rig;`
  - `server_binary.rs:11`: `#[path = "support/quic_host_rig.rs"]`; `server_binary.rs:12`: `mod rig;`
  - `server_binary_movement.rs:13`: `#[path = "support/quic_host_rig.rs"]`; `server_binary_movement.rs:14`: `mod rig;`

- `quic_host_rig.rs` uses `include_str!("../fixtures/three_combatants.json")` at `support/quic_host_rig.rs:44`.

## 2. Duplicate helper table

All file names below are relative to `crates/crpg-server/tests/`. A copy is a top-level `fn` definition (free function); 111 helper names have 3 or more copies. Bodies are compared byte-for-byte from `fn` through the matching closing `}`, including the signature line. "V1..Vk" are the distinct bodies, in first-file order; variant membership lists basenames (line numbers are in the Files column). Signature differences are also listed in section 2b. Diffs are changed lines only: `-` removed, `+` added; lines within one diff are separated by ` / ` and diffs by ` || `. Table-cell `&amp;`, `&lt;`, `&gt;` are HTML escapes for `&`, `<`, `>`, and a backslash-pipe is a literal pipe.

| Helper | Files defining it (file:line) | Byte-identical? Variants and differing lines |
|---|---|---|
| `eid` | audit_gaps.rs:17, host_ai.rs:37, host_ai_contract.rs:32, host_approach_rt.rs:50, host_approach_tb.rs:56, host_capture.rs:81, host_engage.rs:34, host_lane1.rs:65, host_legal.rs:16, host_nav.rs:46, host_ops.rs:49, host_pages.rs:52, host_pages_contract.rs:55, host_pause.rs:47, host_quic_move.rs:62, host_quic_move_resume.rs:55, host_rate_policy.rs:35, host_reconnect.rs:57, host_reconnect_contract.rs:51, host_reconnect_v4.rs:49, host_records.rs:43, host_records_contract.rs:48, host_rt_fight.rs:34, host_save.rs:84, host_transfer.rs:68, host_v3_publish.rs:58, host_v3_session.rs:56, host_v3_timing.rs:48, host_v4_move.rs:65, host_v4_session.rs:66, run_loop.rs:44, run_loop_contract.rs:39, run_loop_v4.rs:50, run_runner.rs:39 | no - 2 body variants. V1 (33): audit_gaps.rs, host_ai.rs, host_ai_contract.rs, host_approach_rt.rs, host_approach_tb.rs, host_capture.rs, host_engage.rs, host_lane1.rs, host_nav.rs, host_ops.rs, host_pages.rs, host_pages_contract.rs, host_pause.rs, host_quic_move.rs, host_quic_move_resume.rs, host_rate_policy.rs, host_reconnect.rs, host_reconnect_contract.rs, host_reconnect_v4.rs, host_records.rs, host_records_contract.rs, host_rt_fight.rs, host_save.rs, host_transfer.rs, host_v3_publish.rs, host_v3_session.rs, host_v3_timing.rs, host_v4_move.rs, host_v4_session.rs, run_loop.rs, run_loop_contract.rs, run_loop_v4.rs, run_runner.rs; V2 (1): host_legal.rs. Diffs: V1-&gt;V2: -    serde_json::from_value(json!({"index": index, "generation": 1})).expect("valid entity id") / +    serde_json::from_value(serde_json::json!({"index": index, "generation": 1})).expect("eid") |
| `a` | audit_gaps.rs:20, host_ai.rs:40, host_ai_contract.rs:35, host_approach_rt.rs:53, host_approach_tb.rs:59, host_capture.rs:85, host_engage.rs:37, host_lane1.rs:68, host_legal.rs:19, host_nav.rs:49, host_ops.rs:52, host_pages.rs:55, host_pages_contract.rs:58, host_pause.rs:50, host_quic_move.rs:65, host_quic_move_resume.rs:58, host_rate_policy.rs:38, host_reconnect.rs:61, host_reconnect_contract.rs:55, host_reconnect_v4.rs:52, host_records.rs:46, host_records_contract.rs:51, host_rt_fight.rs:37, host_transfer.rs:72, host_v3_publish.rs:61, host_v3_session.rs:59, host_v3_timing.rs:51, host_v4_move.rs:68, host_v4_session.rs:69, run_loop.rs:47, run_loop_contract.rs:42, run_loop_v4.rs:53, run_runner.rs:42 | yes - all 33 copies byte-identical (3 lines) |
| `b` | audit_gaps.rs:23, host_ai.rs:43, host_ai_contract.rs:38, host_approach_rt.rs:56, host_approach_tb.rs:62, host_capture.rs:88, host_engage.rs:40, host_lane1.rs:71, host_legal.rs:22, host_nav.rs:52, host_ops.rs:55, host_pages.rs:58, host_pages_contract.rs:61, host_pause.rs:53, host_quic_move.rs:68, host_quic_move_resume.rs:61, host_rate_policy.rs:41, host_reconnect.rs:64, host_reconnect_contract.rs:58, host_reconnect_v4.rs:55, host_records.rs:49, host_records_contract.rs:54, host_rt_fight.rs:40, host_transfer.rs:75, host_v3_publish.rs:64, host_v3_session.rs:62, host_v3_timing.rs:54, host_v4_move.rs:71, host_v4_session.rs:72, run_loop.rs:50, run_loop_contract.rs:45, run_loop_v4.rs:56, run_runner.rs:45 | yes - all 33 copies byte-identical (3 lines) |
| `c` | audit_gaps.rs:26, host_ai.rs:46, host_ai_contract.rs:41, host_approach_rt.rs:59, host_approach_tb.rs:65, host_capture.rs:91, host_engage.rs:43, host_lane1.rs:74, host_legal.rs:25, host_nav.rs:55, host_ops.rs:58, host_pages.rs:61, host_pages_contract.rs:64, host_pause.rs:56, host_quic_move.rs:71, host_quic_move_resume.rs:64, host_rate_policy.rs:44, host_reconnect.rs:67, host_reconnect_contract.rs:61, host_reconnect_v4.rs:58, host_records.rs:52, host_records_contract.rs:57, host_rt_fight.rs:43, host_transfer.rs:78, host_v3_publish.rs:67, host_v3_session.rs:65, host_v3_timing.rs:57, host_v4_move.rs:74, host_v4_session.rs:75, run_loop.rs:53, run_loop_contract.rs:48, run_loop_v4.rs:59, run_runner.rs:48 | yes - all 33 copies byte-identical (3 lines) |
| `full_grants` | audit_gaps.rs:51, host_ai.rs:259, host_ai_contract.rs:300, host_approach_rt.rs:312, host_approach_tb.rs:307, host_capture.rs:146, host_lane1.rs:216, host_legal.rs:63, host_nav.rs:228, host_ops.rs:139, host_pages.rs:327, host_pages_contract.rs:383, host_pause.rs:119, host_quic_move.rs:170, host_quic_move_resume.rs:156, host_rate_policy.rs:69, host_reconnect.rs:110, host_reconnect_contract.rs:98, host_reconnect_v4.rs:170, host_records.rs:118, host_records_contract.rs:92, host_rt_fight.rs:216, host_save.rs:128, host_transfer.rs:121, host_v3_publish.rs:146, host_v3_session.rs:147, host_v3_timing.rs:130, host_v4_move.rs:208, host_v4_session.rs:207, run_loop.rs:99, run_loop_contract.rs:91, run_loop_v4.rs:169, run_runner.rs:86 | no - 16 body variants. V1 (2): audit_gaps.rs, host_rate_policy.rs; V2 (3): host_ai.rs, host_ai_contract.rs, host_nav.rs; V3 (2): host_approach_rt.rs, host_approach_tb.rs; V4 (6): host_capture.rs, host_legal.rs, host_ops.rs, host_records.rs, host_records_contract.rs, host_rt_fight.rs; V5 (5): host_lane1.rs, host_quic_move.rs, host_quic_move_resume.rs, host_reconnect_v4.rs, run_loop_v4.rs; V6 (1): host_pages.rs; V7 (1): host_pages_contract.rs; V8 (3): host_pause.rs, run_loop.rs, run_loop_contract.rs; V9 (2): host_reconnect.rs, host_transfer.rs; V10 (1): host_reconnect_contract.rs; V11 (1): host_save.rs; V12 (1): host_v3_publish.rs; V13 (2): host_v3_session.rs, host_v4_session.rs; V14 (1): host_v3_timing.rs; V15 (1): host_v4_move.rs; V16 (1): run_runner.rs. Diffs: V1-&gt;V2: -fn full_grants() -&gt; DisclosureGrants { / +fn full_grants(entities: &amp;[EntityId]) -&gt; DisclosureGrants { / -        entities: vec![full(a()), full(b()), full(c())], / -        abilities: vec![strike(), smite()], / -        encounters: vec![Ulid::from_u128(601)], / +        entities: entities.iter().copied().map(disclosure).collect(), / +        abilities: Vec::new(), / +        encounters: Vec::new(), \|\| V1-&gt;V3: -fn full_grants() -&gt; DisclosureGrants { / +fn full_grants(entities: &amp;[EntityId]) -&gt; DisclosureGrants { / -        entities: vec![full(a()), full(b()), full(c())], / -        abilities: vec![strike(), smite()], / +        entities: entities.iter().copied().map(disclosure).collect(), / +        abilities: vec![jv(), jw(), jx()], \|\| V1-&gt;V4: -        abilities: vec![strike(), smite()], / -        encounters: vec![Ulid::from_u128(601)], / +        abilities: vec![strike(), smite(), whiff()], / +        encounters: vec![encounter()], \|\| V1-&gt;V5: -fn full_grants() -&gt; DisclosureGrants { / +fn full_grants(entities: &amp;[EntityId]) -&gt; DisclosureGrants { / -        entities: vec![full(a()), full(b()), full(c())], / -        abilities: vec![strike(), smite()], / +        entities: entities.iter().copied().map(disclosure).collect(), / +        abilities: vec![Ulid::from_u128(603), Ulid::from_u128(604)], \|\| V1-&gt;V6: -        abilities: vec![strike(), smite()], / -        encounters: vec![Ulid::from_u128(601)], / +        abilities: vec![strike(), smite(), whiff()], / +        encounters: vec![ulid(601)], \|\| V1-&gt;V7: -        entities: vec![full(a()), full(b()), full(c())], / -        abilities: vec![strike(), smite()], / -        encounters: vec![Ulid::from_u128(601)], / +        entities: vec![disclosure(a()), disclosure(b()), disclosure(c())], / +        abilities: vec![strike(), smite(), whiff()], / +        encounters: vec![u(601)], \|\| V1-&gt;V8: -        abilities: vec![strike(), smite()], / +        abilities: vec![strike(), smite(), whiff()], \|\| V1-&gt;V9: -        abilities: vec![strike(), smite()], / -        encounters: vec![Ulid::from_u128(601)], / +        abilities: vec![strike(), Ulid::from_u128(604), whiff()], / +        encounters: vec![encounter()], \|\| V1-&gt;V10: -        abilities: vec![strike(), smite()], / +        abilities: vec![strike(), Ulid::from_u128(604), Ulid::from_u128(605)], \|\| V1-&gt;V11: -        entities: vec![full(a()), full(b()), full(c())], / -        abilities: vec![strike(), smite()], / +        entities: vec![full(eid(0)), full(eid(1)), full(eid(2))], / +        abilities: vec![ / +            Ulid::from_u128(603), / +            Ulid::from_u128(604), / +            Ulid::from_u128(605), / +        ], \|\| V1-&gt;V12: -fn full_grants() -&gt; DisclosureGrants { / +fn full_grants(entities: &amp;[EntityId]) -&gt; DisclosureGrants { / -        entities: vec![full(a()), full(b()), full(c())], / -        abilities: vec![strike(), smite()], / +        entities: entities.iter().copied().map(disclosure).collect(), / +        abilities: vec![strike(), smite(), Ulid::from_u128(605)], \|\| V1-&gt;V13: -fn full_grants() -&gt; DisclosureGrants { / +fn full_grants(entities: &amp;[EntityId]) -&gt; DisclosureGrants { / -        entities: vec![full(a()), full(b()), full(c())], / -        abilities: vec![strike(), smite()], / +        entities: entities.iter().copied().map(disclosure).collect(), / +        abilities: vec![strike(), smite(), whiff()], \|\| V1-&gt;V14: -        entities: vec![full(a()), full(b()), full(c())], / -        abilities: vec![strike(), smite()], / +        entities: [a(), b(), c()].into_iter().map(disclosure).collect(), / +        abilities: vec![strike(), Ulid::from_u128(604), Ulid::from_u128(605)], \|\| V1-&gt;V15: -fn full_grants() -&gt; DisclosureGrants { / +fn full_grants(entities: &amp;[EntityId]) -&gt; DisclosureGrants { / -        entities: vec![full(a()), full(b()), full(c())], / -        abilities: vec![strike(), smite()], / +        entities: entities.iter().copied().map(disclosure).collect(), / +        abilities: vec![ / +            Ulid::from_u128(603), / +            Ulid::from_u128(604), / +            Ulid::from_u128(605), / +        ], \|\| V1-&gt;V16: -        abilities: vec![strike(), smite()], / +        abilities: vec![ / +            Ulid::from_u128(603), / +            Ulid::from_u128(604), / +            Ulid::from_u128(605), / +        ], (signatures differ: 2, see 2b) |
| `n` | host_ai.rs:276, host_ai_contract.rs:317, host_approach_rt.rs:82, host_approach_tb.rs:88, host_capture.rs:111, host_lane1.rs:84, host_legal.rs:40, host_nav.rs:245, host_ops.rs:73, host_pages_contract.rs:76, host_pause.rs:68, host_quic_move.rs:77, host_quic_move_resume.rs:67, host_reconnect.rs:81, host_reconnect_contract.rs:69, host_reconnect_v4.rs:61, host_records.rs:67, host_records_contract.rs:72, host_rt_fight.rs:198, host_save.rs:97, host_transfer.rs:92, host_v3_publish.rs:80, host_v3_session.rs:81, host_v3_timing.rs:63, host_v4_move.rs:80, host_v4_session.rs:90, run_loop.rs:65, run_loop_contract.rs:60, run_loop_v4.rs:62, run_runner.rs:52 | yes - all 30 copies byte-identical (3 lines) |
| `control` | host_ai.rs:270, host_ai_contract.rs:311, host_approach_rt.rs:357, host_approach_tb.rs:352, host_capture.rs:179, host_lane1.rs:261, host_legal.rs:73, host_nav.rs:239, host_pages.rs:338, host_pause.rs:130, host_quic_move.rs:215, host_quic_move_resume.rs:201, host_reconnect.rs:140, host_reconnect_contract.rs:109, host_reconnect_v4.rs:215, host_rt_fight.rs:226, host_transfer.rs:186, host_v3_publish.rs:196, host_v3_session.rs:197, host_v3_timing.rs:176, host_v4_move.rs:258, host_v4_session.rs:268, run_loop.rs:110, run_loop_contract.rs:101, run_loop_v4.rs:215, run_runner.rs:101 | yes - all 26 copies byte-identical (5 lines) |
| `history_of` | dedicated_smoke.rs:708, host_ai.rs:227, host_ai_contract.rs:268, host_approach_rt.rs:280, host_approach_tb.rs:275, host_engage.rs:156, host_lane1.rs:184, host_nav.rs:196, host_ops.rs:114, host_pages.rs:107, host_pause.rs:94, host_quic_move.rs:145, host_quic_move_resume.rs:131, host_reconnect_v4.rs:138, host_records.rs:93, host_records_contract.rs:180, host_rt_fight.rs:152, host_v3_publish.rs:109, host_v3_session.rs:110, host_v3_timing.rs:92, host_v4_move.rs:175, host_v4_session.rs:170, run_loop.rs:74, run_loop_contract.rs:66, run_loop_v4.rs:136, run_runner.rs:61 | no - 4 body variants. V1 (23): dedicated_smoke.rs, host_ai.rs, host_ai_contract.rs, host_approach_rt.rs, host_approach_tb.rs, host_engage.rs, host_lane1.rs, host_nav.rs, host_ops.rs, host_pause.rs, host_quic_move.rs, host_quic_move_resume.rs, host_reconnect_v4.rs, host_records.rs, host_rt_fight.rs, host_v3_publish.rs, host_v3_session.rs, host_v3_timing.rs, host_v4_move.rs, host_v4_session.rs, run_loop.rs, run_loop_v4.rs, run_runner.rs; V2 (1): host_pages.rs; V3 (1): host_records_contract.rs; V4 (1): run_loop_contract.rs. Diffs: V1-&gt;V2: -fn history_of(value: &amp;Value) -&gt; HistoryWorld { / +fn history_of(value: &amp;Value, quest: bool) -&gt; HistoryWorld { / +    if quest { / +        assert_eq!(history.set_quest_state(ulid(Q), ulid(S)), Ok(None)); / +    } \|\| V1-&gt;V3: -        serde_json::from_value(value.clone()).expect("fixture loads through validated serde"); / +        serde_json::from_str(&amp;value.to_string()).expect("fixture loads through validated serde"); \|\| V1-&gt;V4: -    let mut history: HistoryWorld = / -        serde_json::from_value(value.clone()).expect("fixture loads through validated serde"); / +    let mut history: HistoryWorld = serde_json::from_value(value.clone()).expect("fixture loads"); / -        .expect("acknowledges its own range"); / +        .expect("acks its own range"); (signatures differ: 2, see 2b) |
| `config` | host_ai.rs:236, host_ai_contract.rs:277, host_approach_rt.rs:289, host_approach_tb.rs:284, host_engage.rs:165, host_lane1.rs:193, host_legal.rs:81, host_nav.rs:205, host_ops.rs:156, host_pages.rs:119, host_pages_contract.rs:114, host_pause.rs:136, host_reconnect_v4.rs:147, host_records.rs:135, host_rt_fight.rs:161, host_script_state.rs:54, host_v3_publish.rs:118, host_v3_session.rs:119, host_v4_move.rs:184, host_v4_session.rs:179, run_dedicated.rs:59, run_loop.rs:116, run_loop_contract.rs:106, run_loop_v4.rs:145, run_runner.rs:107 | no - 4 body variants. V1 (21): host_ai.rs, host_ai_contract.rs, host_approach_rt.rs, host_approach_tb.rs, host_engage.rs, host_lane1.rs, host_nav.rs, host_pages.rs, host_pages_contract.rs, host_pause.rs, host_reconnect_v4.rs, host_records.rs, host_rt_fight.rs, host_v3_publish.rs, host_v3_session.rs, host_v4_move.rs, host_v4_session.rs, run_loop.rs, run_loop_contract.rs, run_loop_v4.rs, run_runner.rs; V2 (2): host_legal.rs, run_dedicated.rs; V3 (1): host_ops.rs; V4 (1): host_script_state.rs. Diffs: V1-&gt;V2: -        protocol: ProtocolSelection::V2, / +        protocol: V2, \|\| V1-&gt;V3: -fn config() -&gt; HostConfig { / +fn config(protocol: ProtocolSelection) -&gt; HostConfig { / -        protocol: ProtocolSelection::V2, / +        protocol, \|\| V1-&gt;V4: -        protocol: ProtocolSelection::V2, / +        protocol: ProtocolSelection::V1, (signatures differ: 2, see 2b) |
| `tb3_value` | host_ai.rs:88, host_ai_contract.rs:78, host_approach_rt.rs:134, host_approach_tb.rs:140, host_engage.rs:81, host_lane1.rs:114, host_nav.rs:116, host_ops.rs:77, host_pages.rs:89, host_pages_contract.rs:84, host_pause.rs:72, host_reconnect.rs:492, host_reconnect_v4.rs:86, host_records.rs:71, host_rt_fight.rs:77, host_v3_publish.rs:87, host_v3_session.rs:88, host_v3_timing.rs:70, host_v4_move.rs:119, host_v4_session.rs:113, run_loop.rs:69, run_loop_contract.rs:63, run_loop_v4.rs:84, run_runner.rs:56 | no - 3 body variants. V1 (22): host_ai.rs, host_ai_contract.rs, host_approach_rt.rs, host_approach_tb.rs, host_engage.rs, host_lane1.rs, host_nav.rs, host_ops.rs, host_pages_contract.rs, host_pause.rs, host_reconnect_v4.rs, host_records.rs, host_rt_fight.rs, host_v3_publish.rs, host_v3_session.rs, host_v3_timing.rs, host_v4_move.rs, host_v4_session.rs, run_loop.rs, run_loop_contract.rs, run_loop_v4.rs, run_runner.rs; V2 (1): host_pages.rs; V3 (1): host_reconnect.rs. Diffs: V1-&gt;V2: -    serde_json::from_str(FIXTURE).expect("fixture parses") / +    serde_json::from_str(include_str!("fixtures/three_combatants.json")).expect("fixture parses") \|\| V1-&gt;V3: -fn tb3_value() -&gt; Value { / +fn tb3_value() -&gt; serde_json::Value { (signatures differ: 2, see 2b) |
| `rt3_value` | dedicated_smoke.rs:667, host_ai.rs:99, host_ai_contract.rs:89, host_approach_rt.rs:145, host_approach_tb.rs:151, host_engage.rs:92, host_lane1.rs:125, host_nav.rs:127, host_ops.rs:88, host_pages.rs:93, host_pages_contract.rs:88, host_pause.rs:83, host_quic_move.rs:105, host_quic_move_resume.rs:91, host_reconnect_v4.rs:97, host_records.rs:82, host_rt_fight.rs:88, host_v3_publish.rs:98, host_v3_session.rs:99, host_v3_timing.rs:81, host_v4_move.rs:130, host_v4_session.rs:124, run_loop_v4.rs:95 | no - 2 body variants. V1 (21): dedicated_smoke.rs, host_ai.rs, host_ai_contract.rs, host_approach_rt.rs, host_approach_tb.rs, host_engage.rs, host_lane1.rs, host_nav.rs, host_ops.rs, host_pause.rs, host_quic_move.rs, host_quic_move_resume.rs, host_reconnect_v4.rs, host_records.rs, host_rt_fight.rs, host_v3_publish.rs, host_v3_session.rs, host_v3_timing.rs, host_v4_move.rs, host_v4_session.rs, run_loop_v4.rs; V2 (2): host_pages.rs, host_pages_contract.rs. Diffs: V1-&gt;V2: -    let mut value = tb3c_value(); / +    let mut value = tb3_value(); / +    value["version"] = json!(2); / +    value["world"]["combat"]["clock"] = json!({"round_ticks": 4, "elapsed": 0}); |
| `strike` | audit_gaps.rs:29, host_ai_contract.rs:47, host_capture.rs:95, host_lane1.rs:77, host_legal.rs:28, host_ops.rs:61, host_pages.rs:68, host_pages_contract.rs:67, host_pause.rs:59, host_quic_move.rs:74, host_rate_policy.rs:47, host_reconnect.rs:71, host_reconnect_contract.rs:65, host_records.rs:55, host_records_contract.rs:60, host_rt_fight.rs:186, host_transfer.rs:82, host_v3_publish.rs:70, host_v3_session.rs:68, host_v3_timing.rs:60, host_v4_session.rs:78, run_loop.rs:56, run_loop_contract.rs:51 | no - 3 body variants. V1 (21): audit_gaps.rs, host_ai_contract.rs, host_capture.rs, host_lane1.rs, host_legal.rs, host_ops.rs, host_pause.rs, host_quic_move.rs, host_rate_policy.rs, host_reconnect.rs, host_reconnect_contract.rs, host_records.rs, host_records_contract.rs, host_rt_fight.rs, host_transfer.rs, host_v3_publish.rs, host_v3_session.rs, host_v3_timing.rs, host_v4_session.rs, run_loop.rs, run_loop_contract.rs; V2 (1): host_pages.rs; V3 (1): host_pages_contract.rs. Diffs: V1-&gt;V2: -    Ulid::from_u128(603) / +    ulid(603) \|\| V1-&gt;V3: -    Ulid::from_u128(603) / +    u(603) |
| `tb3c_value` | dedicated_smoke.rs:659, host_ai.rs:92, host_ai_contract.rs:82, host_approach_rt.rs:138, host_approach_tb.rs:144, host_engage.rs:85, host_lane1.rs:118, host_nav.rs:120, host_ops.rs:81, host_pause.rs:76, host_quic_move.rs:98, host_quic_move_resume.rs:84, host_reconnect_v4.rs:90, host_records.rs:75, host_rt_fight.rs:81, host_v3_publish.rs:91, host_v3_session.rs:92, host_v3_timing.rs:74, host_v4_move.rs:123, host_v4_session.rs:117, run_loop_v4.rs:88 | no - 3 body variants. V1 (1): dedicated_smoke.rs; V2 (18): host_ai.rs, host_ai_contract.rs, host_approach_rt.rs, host_approach_tb.rs, host_engage.rs, host_lane1.rs, host_nav.rs, host_ops.rs, host_pause.rs, host_reconnect_v4.rs, host_records.rs, host_rt_fight.rs, host_v3_publish.rs, host_v3_session.rs, host_v3_timing.rs, host_v4_move.rs, host_v4_session.rs, run_loop_v4.rs; V3 (2): host_quic_move.rs, host_quic_move_resume.rs. Diffs: V1-&gt;V2: -    let mut value: Value = serde_json::from_str(MOVEMENT_FIXTURE).expect("fixture parses"); / +    let mut value = tb3_value(); \|\| V1-&gt;V3: -    let mut value: Value = serde_json::from_str(MOVEMENT_FIXTURE).expect("fixture parses"); / +    let mut value: Value = serde_json::from_str(FIXTURE).expect("fixture parses"); |
| `full` | audit_gaps.rs:36, host_capture.rs:130, host_legal.rs:48, host_ops.rs:123, host_pages.rs:311, host_pause.rs:103, host_rate_policy.rs:54, host_reconnect.rs:94, host_reconnect_contract.rs:82, host_records.rs:102, host_records_contract.rs:76, host_rt_fight.rs:201, host_save.rs:112, host_transfer.rs:105, run_loop.rs:83, run_loop_contract.rs:76, run_runner.rs:70 | yes - all 17 copies byte-identical (15 lines) |
| `disclosure` | host_ai.rs:243, host_ai_contract.rs:284, host_approach_rt.rs:296, host_approach_tb.rs:291, host_lane1.rs:200, host_nav.rs:212, host_pages_contract.rs:367, host_quic_move.rs:154, host_quic_move_resume.rs:140, host_reconnect_v4.rs:154, host_v3_publish.rs:129, host_v3_session.rs:130, host_v3_timing.rs:113, host_v4_move.rs:191, host_v4_session.rs:190, run_loop_v4.rs:152 | yes - all 16 copies byte-identical (15 lines) |
| `smite` | audit_gaps.rs:32, host_capture.rs:98, host_legal.rs:31, host_ops.rs:64, host_pages.rs:71, host_pages_contract.rs:70, host_pause.rs:62, host_rate_policy.rs:50, host_records.rs:58, host_records_contract.rs:63, host_rt_fight.rs:189, host_v3_publish.rs:73, host_v3_session.rs:71, host_v4_session.rs:81, run_loop.rs:59, run_loop_contract.rs:54 | no - 3 body variants. V1 (14): audit_gaps.rs, host_capture.rs, host_legal.rs, host_ops.rs, host_pause.rs, host_rate_policy.rs, host_records.rs, host_records_contract.rs, host_rt_fight.rs, host_v3_publish.rs, host_v3_session.rs, host_v4_session.rs, run_loop.rs, run_loop_contract.rs; V2 (1): host_pages.rs; V3 (1): host_pages_contract.rs. Diffs: V1-&gt;V2: -    Ulid::from_u128(604) / +    ulid(604) \|\| V1-&gt;V3: -    Ulid::from_u128(604) / +    u(604) |
| `whiff` | host_capture.rs:101, host_legal.rs:34, host_ops.rs:67, host_pages.rs:74, host_pages_contract.rs:73, host_pause.rs:65, host_reconnect.rs:74, host_records.rs:61, host_records_contract.rs:66, host_rt_fight.rs:192, host_save.rs:93, host_transfer.rs:85, host_v3_session.rs:74, host_v4_session.rs:84, run_loop.rs:62, run_loop_contract.rs:57 | no - 3 body variants. V1 (14): host_capture.rs, host_legal.rs, host_ops.rs, host_pause.rs, host_reconnect.rs, host_records.rs, host_records_contract.rs, host_rt_fight.rs, host_save.rs, host_transfer.rs, host_v3_session.rs, host_v4_session.rs, run_loop.rs, run_loop_contract.rs; V2 (1): host_pages.rs; V3 (1): host_pages_contract.rs. Diffs: V1-&gt;V2: -    Ulid::from_u128(605) / +    ulid(605) \|\| V1-&gt;V3: -    Ulid::from_u128(605) / +    u(605) |
| `movement_edits` | dedicated_smoke.rs:678, host_ai.rs:111, host_ai_contract.rs:101, host_approach_rt.rs:156, host_approach_tb.rs:162, host_engage.rs:103, host_lane1.rs:136, host_nav.rs:139, host_quic_move.rs:115, host_quic_move_resume.rs:101, host_reconnect_v4.rs:108, host_rt_fight.rs:99, host_v4_move.rs:141, host_v4_session.rs:135, run_loop_v4.rs:106 | no - 2 body variants. V1 (14): dedicated_smoke.rs, host_ai.rs, host_ai_contract.rs, host_approach_rt.rs, host_approach_tb.rs, host_engage.rs, host_lane1.rs, host_nav.rs, host_quic_move.rs, host_quic_move_resume.rs, host_reconnect_v4.rs, host_rt_fight.rs, host_v4_move.rs, host_v4_session.rs; V2 (1): run_loop_v4.rs. Diffs: V1-&gt;V2: -         {"position": [3.0, 0.0, 1.0], "velocity": [0.0, 0.0, 0.0]}], / +         {"position": [3.0, 0.0, 1.0], "velocity": [0.0, 0.0, 1.0]}], |
| `m10` | host_ai.rs:76, host_ai_contract.rs:321, host_approach_rt.rs:112, host_approach_tb.rs:118, host_engage.rs:73, host_lane1.rs:106, host_nav.rs:85, host_quic_move.rs:94, host_quic_move_resume.rs:80, host_reconnect_v4.rs:78, host_rt_fight.rs:69, host_v4_move.rs:102, host_v4_session.rs:307, run_loop_v4.rs:80 | no - 2 body variants. V1 (13): host_ai.rs, host_ai_contract.rs, host_approach_rt.rs, host_approach_tb.rs, host_engage.rs, host_lane1.rs, host_nav.rs, host_quic_move.rs, host_quic_move_resume.rs, host_reconnect_v4.rs, host_rt_fight.rs, host_v4_move.rs, run_loop_v4.rs; V2 (1): host_v4_session.rs. Diffs: V1-&gt;V2: -fn m10() -&gt; NavMesh { / -    bake_box(Fx16_16::ZERO, rect(0, 0, 10, 10), &amp;[]).expect("bakes") / +fn m10() -&gt; crpg_nav::NavMesh { / +    crpg_nav::bake_box( / +        Fx16_16::ZERO, / +        crpg_nav::NavRect { / +            min_x: Fx16_16::ZERO, / +            min_z: Fx16_16::ZERO, / +            max_x: Fx16_16::from_int(10), / +            max_z: Fx16_16::from_int(10), / +        }, / +        &amp;[], / +    ) / +    .expect("bakes") (signatures differ: 2, see 2b) |
| `all_fact_flags` | host_approach_rt.rs:323, host_approach_tb.rs:318, host_lane1.rs:227, host_quic_move.rs:181, host_quic_move_resume.rs:167, host_reconnect.rs:516, host_reconnect_v4.rs:181, host_v3_publish.rs:157, host_v3_session.rs:158, host_v3_timing.rs:141, host_v4_move.rs:223, host_v4_session.rs:218, run_loop_v4.rs:180 | yes - all 13 copies byte-identical (9 lines) |
| `facts` | host_approach_rt.rs:333, host_approach_tb.rs:328, host_lane1.rs:237, host_pages_contract.rs:130, host_quic_move.rs:191, host_quic_move_resume.rs:177, host_reconnect_v4.rs:191, host_v3_publish.rs:168, host_v3_session.rs:169, host_v3_timing.rs:152, host_v4_move.rs:234, host_v4_session.rs:229, run_loop_v4.rs:191 | no - 2 body variants. V1 (12): host_approach_rt.rs, host_approach_tb.rs, host_lane1.rs, host_quic_move.rs, host_quic_move_resume.rs, host_reconnect_v4.rs, host_v3_publish.rs, host_v3_session.rs, host_v3_timing.rs, host_v4_move.rs, host_v4_session.rs, run_loop_v4.rs; V2 (1): host_pages_contract.rs. Diffs: V1-&gt;V2: -fn facts() -&gt; FactGrants { / -    FactGrants { / -        entities: vec![ / -            all_fact_flags(a()), / -            all_fact_flags(b()), / -            all_fact_flags(c()), / -        ], / -        encounter: EncounterGrants { / -            mode: true, / -            pending_mode: true, / -            clock: true, / -            timeline: true, / -        }, / -        host: DEFAULT_HOST_GRANTS, / -    } / +fn facts() -&gt; Vec&lt;PlacementFacts&gt; { / +    [(631, 640), (632, 640), (633, 641)] / +        .into_iter() / +        .map(\|(placement, prefab)\| PlacementFacts { / +            placement: u(placement), / +            prefab: u(prefab), / +            tags: Vec::new(), / +        }) / +        .collect() (signatures differ: 2, see 2b) |
| `mv3rt_value` | dedicated_smoke.rs:703, host_approach_rt.rs:185, host_approach_tb.rs:191, host_engage.rs:128, host_lane1.rs:165, host_nav.rs:168, host_quic_move.rs:140, host_quic_move_resume.rs:126, host_reconnect_v4.rs:133, host_rt_fight.rs:124, host_v4_move.rs:170, host_v4_session.rs:165, run_loop_v4.rs:131 | yes - all 13 copies byte-identical (3 lines) |
| `r1` | host_approach_rt.rs:350, host_approach_tb.rs:345, host_lane1.rs:254, host_quic_move.rs:208, host_quic_move_resume.rs:194, host_reconnect.rs:554, host_reconnect_v4.rs:208, host_v3_publish.rs:185, host_v3_session.rs:186, host_v3_timing.rs:169, host_v4_move.rs:251, host_v4_session.rs:253, run_loop_v4.rs:208 | yes - all 13 copies byte-identical (6 lines) |
| `rect` | host_ai.rs:67, host_ai_contract.rs:65, host_approach_rt.rs:102, host_approach_tb.rs:108, host_engage.rs:63, host_lane1.rs:96, host_nav.rs:76, host_quic_move.rs:84, host_quic_move_resume.rs:70, host_reconnect_v4.rs:68, host_rt_fight.rs:59, host_v4_move.rs:92, run_loop_v4.rs:70 | yes - all 13 copies byte-identical (8 lines) |
| `all_actors` | audit_gaps.rs:61, host_capture.rs:185, host_legal.rs:78, host_ops.rs:150, host_pages_contract.rs:394, host_rate_policy.rs:79, host_reconnect.rs:146, host_reconnect_contract.rs:115, host_records.rs:129, host_records_contract.rs:103, host_save.rs:143, host_transfer.rs:192 | no - 3 body variants. V1 (6): audit_gaps.rs, host_ops.rs, host_pages_contract.rs, host_rate_policy.rs, host_records.rs, host_records_contract.rs; V2 (5): host_capture.rs, host_legal.rs, host_reconnect.rs, host_reconnect_contract.rs, host_transfer.rs; V3 (1): host_save.rs. Diffs: V1-&gt;V2: -    ControlGrant { / -        actors: vec![a(), b(), c()], / -    } / +    control(&amp;[a(), b(), c()]) \|\| V1-&gt;V3: -        actors: vec![a(), b(), c()], / +        actors: vec![eid(0), eid(1), eid(2)], |
| `m` | host_ai.rs:54, host_ai_contract.rs:52, host_approach_rt.rs:90, host_approach_tb.rs:96, host_engage.rs:59, host_lane1.rs:92, host_nav.rs:72, host_rt_fight.rs:55, host_v4_move.rs:88, host_v4_session.rs:109 | yes - all 10 copies byte-identical (3 lines) |
| `r` | host_ai.rs:80, host_ai_contract.rs:325, host_approach_rt.rs:116, host_approach_tb.rs:122, host_engage.rs:77, host_lane1.rs:110, host_nav.rs:99, host_reconnect_v4.rs:82, host_rt_fight.rs:73, host_v4_move.rs:106 | yes - all 10 copies byte-identical (3 lines) |
| `drain` | host_ai.rs:375, host_lane1.rs:573, host_nav.rs:288, host_pages.rs:345, host_pages_contract.rs:427, host_v4_move.rs:477, run_loop.rs:212, run_loop_v4.rs:404, run_runner.rs:166 | no - 4 body variants. V1 (4): host_ai.rs, host_lane1.rs, host_nav.rs, host_v4_move.rs; V2 (1): host_pages.rs; V3 (1): host_pages_contract.rs; V4 (3): run_loop.rs, run_loop_v4.rs, run_runner.rs. Diffs: V1-&gt;V2: -fn drain(host: &amp;mut Host, peer: PeerHandle) -&gt; Vec&lt;DeliveryEntry&gt; { / +fn drain(host: &amp;mut Host, peer: PeerHandle) -&gt; Vec&lt;Vec&lt;u8&gt;&gt; { / +    let frames = host.take_delivery(peer).expect("bound"); / +    assert_eq!(frames.len(), entries.len()); / -    entries / +    frames \|\| V1-&gt;V3: -fn drain(host: &amp;mut Host, peer: PeerHandle) -&gt; Vec&lt;DeliveryEntry&gt; { / +fn drain(host: &amp;mut Host, peer: PeerHandle) -&gt; (Vec&lt;Vec&lt;u8&gt;&gt;, Vec&lt;DeliveryEntry&gt;) { / +    let frames = host.take_delivery(peer).expect("bound"); / +    assert_eq!(frames.len(), entries.len()); / -    entries / +    (frames, entries) \|\| V1-&gt;V4: -fn drain(host: &amp;mut Host, peer: PeerHandle) -&gt; Vec&lt;DeliveryEntry&gt; { / -    let entries = host.take_delivery_entries(peer).expect("bound"); / -    if let Some(last) = entries.last() { / -        host.acknowledge_delivery(peer, last.ordinal).expect("acks"); / +fn drain(client: &amp;mut impl Transport) -&gt; Vec&lt;Vec&lt;u8&gt;&gt; { / +    let mut frames = Vec::new(); / +    while let Some(frame) = client.recv() { / +        frames.push(frame); / -    entries / +    frames (signatures differ: 4, see 2b) |
| `encounter` | host_capture.rs:104, host_legal.rs:37, host_ops.rs:70, host_reconnect.rs:77, host_records.rs:64, host_records_contract.rs:69, host_rt_fight.rs:195, host_transfer.rs:88, host_v3_publish.rs:280 | no - 2 body variants. V1 (8): host_capture.rs, host_legal.rs, host_ops.rs, host_reconnect.rs, host_records.rs, host_records_contract.rs, host_rt_fight.rs, host_transfer.rs; V2 (1): host_v3_publish.rs. Diffs: V1-&gt;V2: -fn encounter() -&gt; Ulid { / -    Ulid::from_u128(601) / +fn encounter(mode: Option&lt;NetMode&gt;, pending: Option&lt;Option&lt;NetMode&gt;&gt;, elapsed: u64) -&gt; DeltaOp { / +    DeltaOp::Encounter(EncounterFacts { / +        mode, / +        pending_mode: pending, / +        clock: Some(Some(ClockFact { / +            round_ticks: 4, / +            elapsed, / +        })), / +    }) (signatures differ: 2, see 2b) |
| `fixture` | audit_gaps.rs:67, host_capture.rs:122, host_legal.rs:43, host_reconnect.rs:85, host_reconnect_contract.rs:73, host_save.rs:103, host_script_state.rs:76, host_transfer.rs:96 | no - 5 body variants. V1 (1): audit_gaps.rs; V2 (1): host_capture.rs; V3 (1): host_legal.rs; V4 (4): host_reconnect.rs, host_reconnect_contract.rs, host_save.rs, host_transfer.rs; V5 (1): host_script_state.rs. Diffs: V1-&gt;V2: -    let mut history: HistoryWorld = serde_json::from_str(FIXTURE).expect("fixture"); / -    history.acknowledge(history.last_sequence()).expect("ack"); / +    let mut history = fixture_unacked(); / +    history / +        .acknowledge(history.last_sequence()) / +        .expect("acknowledges its own range"); \|\| V1-&gt;V3: -    let mut history: HistoryWorld = serde_json::from_str(FIXTURE).expect("fixture"); / -    history.acknowledge(history.last_sequence()).expect("ack"); / -    history / +    let mut h: HistoryWorld = serde_json::from_str(FIXTURE).expect("fixture"); / +    h.acknowledge(h.last_sequence()).expect("ack"); / +    h \|\| V1-&gt;V4: -    let mut history: HistoryWorld = serde_json::from_str(FIXTURE).expect("fixture"); / -    history.acknowledge(history.last_sequence()).expect("ack"); / +    let mut history: HistoryWorld = / +        serde_json::from_str(FIXTURE).expect("fixture loads through validated serde"); / +    history / +        .acknowledge(history.last_sequence()) / +        .expect("acknowledges its own range"); \|\| V1-&gt;V5: -fn fixture() -&gt; HistoryWorld { / -    let mut history: HistoryWorld = serde_json::from_str(FIXTURE).expect("fixture"); / -    history.acknowledge(history.last_sequence()).expect("ack"); / +fn fixture() -&gt; Fixture { / +    let mut history = HistoryWorld::new(7); / +    let holder = history / +        .spawn_continuation(k(600)) / +        .expect("a fresh journal has room"); / +    let participant = history / +        .spawn(EntityMeta {}) / +        .expect("a fresh journal has room"); / +        .open_dialogue(participant, dialogue()) / +        .expect("a live participant with none open"); / +    assert_eq!(history.set_quest_state(u(Q), u(S1)), Ok(None)); / +    history / +        .acknowledge(history.last_sequence()) / +        .expect("acknowledges its own range"); / +    Fixture { / +        history, / +        holder, / +        participant, / +    } (signatures differ: 2, see 2b) |
| `pt` | dedicated_smoke.rs:718, host_approach_rt.rs:86, host_approach_tb.rs:92, host_lane1.rs:88, host_reconnect_v4.rs:65, host_v4_move.rs:84, host_v4_session.rs:97, run_loop_v4.rs:66 | yes - all 8 copies byte-identical (3 lines) |
| `use_ability` | host_ai.rs:298, host_ai_contract.rs:236, host_approach_rt.rs:381, host_approach_tb.rs:372, host_ops.rs:407, host_pages.rs:81, host_pages_contract.rs:300, host_pause.rs:188 | yes - all 8 copies byte-identical (7 lines) |
| `assert_unchanged` | host_ai.rs:363, host_approach_rt.rs:631, host_approach_tb.rs:653, host_lane1.rs:538, host_nav.rs:276, host_v4_move.rs:465, host_v4_session.rs:675 | no - 4 body variants. V1 (2): host_ai.rs, host_nav.rs; V2 (3): host_approach_rt.rs, host_approach_tb.rs, host_v4_move.rs; V3 (1): host_lane1.rs; V4 (1): host_v4_session.rs. Diffs: V1-&gt;V2: -fn assert_unchanged(host: &amp;mut Host, before: &amp;State, peers: &amp;[PeerHandle]) { / +fn assert_unchanged(host: &amp;mut Host, before: &amp;State) { / -    for (peer, entries) in &amp;before.deliveries { / -        assert_eq!(host.take_delivery_entries(*peer), Ok(entries.clone())); / -    } / -    let _ = peers; \|\| V1-&gt;V3: -fn assert_unchanged(host: &amp;mut Host, before: &amp;State, peers: &amp;[PeerHandle]) { / -    assert_eq!(host.authority_hash(), before.hash); / -    assert_eq!(host.last_capture(), before.last_capture); / -    assert_eq!(host.executions(), before.executions); / -    assert_eq!(host.nav_revision(), before.nav); / -    for (peer, entries) in &amp;before.deliveries { / -        assert_eq!(host.take_delivery_entries(*peer), Ok(entries.clone())); / +fn assert_unchanged(rig: &amp;mut Rig, before: &amp;State, peers: &amp;[PeerHandle]) { / +    assert_eq!(rig.host.authority_hash(), before.hash); / +    assert_eq!(rig.host.last_capture(), before.last_capture); / +    assert_eq!(rig.host.executions(), before.executions); / +    assert_eq!(rig.host.nav_revision(), before.nav); / +    for peer in peers { / +        assert_eq!(rig.host.take_delivery_entries(*peer), Ok(Vec::new())); / +        assert_v4_queues_empty(&amp;mut rig.host, *peer); / -    let _ = peers; \|\| V1-&gt;V4: -    assert_eq!(host.authority_hash(), before.hash); / +    assert_eq!(host.authority_hash(), before.authority); / -    assert_eq!(host.nav_revision(), before.nav); / -    for (peer, entries) in &amp;before.deliveries { / +    for (peer, (_, entries)) in peers.iter().zip(before.peers.iter()) { / -    let _ = peers; (signatures differ: 3, see 2b) |
| `end` | host_legal.rs:126, host_ops.rs:415, host_pages_contract.rs:308, host_pause.rs:184, host_rt_fight.rs:237, run_loop.rs:123, run_loop_contract.rs:112 | no - 2 body variants. V1 (2): host_legal.rs, host_rt_fight.rs; V2 (5): host_ops.rs, host_pages_contract.rs, host_pause.rs, run_loop.rs, run_loop_contract.rs. Diffs: V1-&gt;V2: -fn end(actor: NetId) -&gt; LegalIntent { / -    LegalIntent { / -        actor, / -        body: IntentBody::EndTurn, / -    } / +fn end(actor: EntityId) -&gt; CombatAction { / +    CombatAction::EndTurn { actor } (signatures differ: 2, see 2b) |
| `receipt` | host_approach_tb.rs:380, host_capture.rs:281, host_reconnect.rs:165, host_records.rs:318, host_transfer.rs:339, host_v3_publish.rs:295, host_v4_move.rs:629 | no - 4 body variants. V1 (2): host_approach_tb.rs, host_v4_move.rs; V2 (3): host_capture.rs, host_reconnect.rs, host_transfer.rs; V3 (1): host_records.rs; V4 (1): host_v3_publish.rs. Diffs: V1-&gt;V2: -fn receipt(epoch: [u8; 16], seq: u64, processed_tick: u64, status: ReceiptV3) -&gt; DeltaOpV3 { / -    DeltaOpV3::Receipt { / +fn receipt(epoch: [u8; 16], seq: u64, tick: u64, status: ReceiptStatus) -&gt; DeltaOp { / +    legacy(protocol::DeltaOp::Receipt { / -        processed_tick, / +        processed_tick: tick, / -    } / +    }) \|\| V1-&gt;V3: -fn receipt(epoch: [u8; 16], seq: u64, processed_tick: u64, status: ReceiptV3) -&gt; DeltaOpV3 { / -    DeltaOpV3::Receipt { / +fn receipt(epoch: [u8; 16], seq: u64, tick: u64, status: ReceiptStatus) -&gt; DeltaOp { / +    DeltaOp::Legacy(protocol::DeltaOp::Receipt { / -        processed_tick, / +        processed_tick: tick, / -    } / +    }) \|\| V1-&gt;V4: -fn receipt(epoch: [u8; 16], seq: u64, processed_tick: u64, status: ReceiptV3) -&gt; DeltaOpV3 { / -    DeltaOpV3::Receipt { / +fn receipt(epoch: [u8; 16], seq: u64, tick: u64, status: ReceiptStatus) -&gt; DeltaOp { / +    DeltaOp::Receipt { / -        processed_tick, / +        processed_tick: tick, (signatures differ: 2, see 2b) |
| `state_of` | host_ai.rs:350, host_ai_contract.rs:338, host_approach_rt.rs:622, host_approach_tb.rs:644, host_lane1.rs:524, host_nav.rs:263, host_v4_move.rs:452 | no - 5 body variants. V1 (2): host_ai.rs, host_nav.rs; V2 (1): host_ai_contract.rs; V3 (2): host_approach_rt.rs, host_approach_tb.rs; V4 (1): host_lane1.rs; V5 (1): host_v4_move.rs. Diffs: V1-&gt;V2: -fn state_of(host: &amp;mut Host, peers: &amp;[PeerHandle]) -&gt; State { / +fn state_of(host: &amp;mut Host) -&gt; State { / -        deliveries: peers / -            .iter() / -            .map(\|peer\| (*peer, host.take_delivery_entries(*peer).expect("bound"))) / -            .collect(), \|\| V1-&gt;V3: -fn state_of(host: &amp;mut Host, peers: &amp;[PeerHandle]) -&gt; State { / +fn state_of(host: &amp;Host) -&gt; State { / -        deliveries: peers / -            .iter() / -            .map(\|peer\| (*peer, host.take_delivery_entries(*peer).expect("bound"))) / -            .collect(), \|\| V1-&gt;V4: -fn state_of(host: &amp;mut Host, peers: &amp;[PeerHandle]) -&gt; State { / +fn state_of(rig: &amp;mut Rig, peers: &amp;[PeerHandle]) -&gt; State { / +    for peer in peers { / +        drain(&amp;mut rig.host, *peer); / +        let _ = rig.host.take_samples(*peer); / +        let _ = rig.host.take_move_receipts(*peer); / +    } / -        hash: host.authority_hash(), / -        last_capture: host.last_capture(), / -        executions: host.executions(), / -        nav: host.nav_revision(), / -        deliveries: peers / -            .iter() / -            .map(\|peer\| (*peer, host.take_delivery_entries(*peer).expect("bound"))) / -            .collect(), / +        hash: rig.host.authority_hash(), / +        last_capture: rig.host.last_capture(), / +        executions: rig.host.executions(), / +        nav: rig.host.nav_revision(), \|\| V1-&gt;V5: +    for peer in peers { / +        drain(host, *peer); / +        assert_eq!(host.take_samples(*peer), Ok(Vec::new())); / +    } / -        deliveries: peers / -            .iter() / -            .map(\|peer\| (*peer, host.take_delivery_entries(*peer).expect("bound"))) / -            .collect(), (signatures differ: 4, see 2b) |
| `end_turn` | audit_gaps.rs:104, host_ai.rs:306, host_ai_contract.rs:244, host_approach_tb.rs:365, host_capture.rs:241, host_legal.rs:110 | no - 5 body variants. V1 (1): audit_gaps.rs; V2 (2): host_ai.rs, host_ai_contract.rs; V3 (1): host_approach_tb.rs; V4 (1): host_capture.rs; V5 (1): host_legal.rs. Diffs: V1-&gt;V2: -fn end_turn(version: u8, epoch: [u8; 16], seq: u64, observed: u64, actor: u64) -&gt; Vec&lt;u8&gt; { / -    let mut out = vec![version]; / -    out.extend_from_slice(&amp;epoch); / -    out.push(LANE_COMBAT); / -    varint(&amp;mut out, seq); / -    varint(&amp;mut out, observed); / -    varint(&amp;mut out, actor); / -    out.push(1); / -    out / +fn end_turn(actor: EntityId) -&gt; CombatAction { / +    CombatAction::EndTurn { actor } \|\| V1-&gt;V3: -fn end_turn(version: u8, epoch: [u8; 16], seq: u64, observed: u64, actor: u64) -&gt; Vec&lt;u8&gt; { / -    let mut out = vec![version]; / -    out.extend_from_slice(&amp;epoch); / -    out.push(LANE_COMBAT); / -    varint(&amp;mut out, seq); / -    varint(&amp;mut out, observed); / -    varint(&amp;mut out, actor); / -    out.push(1); / -    out / +fn end_turn(actor: NetId) -&gt; LegalIntent { / +    LegalIntent { / +        actor, / +        body: IntentBody::EndTurn, / +    } \|\| V1-&gt;V4: -    let mut out = vec![version]; / -    out.extend_from_slice(&amp;epoch); / -    out.push(LANE_COMBAT); / -    varint(&amp;mut out, seq); / -    varint(&amp;mut out, observed); / -    varint(&amp;mut out, actor); / +    let mut out = intent_header(version, epoch, seq, observed, actor); \|\| V1-&gt;V5: -fn end_turn(version: u8, epoch: [u8; 16], seq: u64, observed: u64, actor: u64) -&gt; Vec&lt;u8&gt; { / -    let mut out = vec![version]; / -    out.extend_from_slice(&amp;epoch); / +fn end_turn(v: u8, e: [u8; 16], s: u64, o: u64, actor: u64) -&gt; Vec&lt;u8&gt; { / +    let mut out = vec![v]; / +    out.extend_from_slice(&amp;e); / -    varint(&amp;mut out, seq); / -    varint(&amp;mut out, observed); / +    varint(&amp;mut out, s); / +    varint(&amp;mut out, o); (signatures differ: 4, see 2b) |
| `mv3_value` | host_approach_rt.rs:181, host_approach_tb.rs:187, host_lane1.rs:161, host_nav.rs:164, host_v4_move.rs:166, host_v4_session.rs:160 | yes - all 6 copies byte-identical (3 lines) |
| `case_dir` | host_pages.rs:439, host_pages_contract.rs:971, host_save.rs:183, host_script_state.rs:99, run_source_rules.rs:340 | no - 5 body variants. V1 (1): host_pages.rs; V2 (1): host_pages_contract.rs; V3 (1): host_save.rs; V4 (1): host_script_state.rs; V5 (1): run_source_rules.rs. Diffs: V1-&gt;V2: -fn case_dir() -&gt; PathBuf { / +fn case_dir(case: &amp;str) -&gt; PathBuf { / -        .join("host_pages"); / +        .join("host_pages_contract") / +        .join(case); \|\| V1-&gt;V3: -fn case_dir() -&gt; PathBuf { / +fn case_dir(case: &amp;str, tag: &amp;str) -&gt; PathBuf { / -        .join("host_pages"); / +        .join("host_save") / +        .join(format!("{case}_{tag}")); \|\| V1-&gt;V4: -        .join("host_pages"); / +        .join("host_script_state"); \|\| V1-&gt;V5: -fn case_dir() -&gt; PathBuf { / +fn case_dir(case: &amp;str) -&gt; PathBuf { / -        .join("host_pages"); / +        .join("run_source_rules") / +        .join(case); / -        Err(e) if e.kind() == ErrorKind::NotFound =&gt; {} / -        Err(e) =&gt; panic!("cannot clear {}: {e}", dir.display()), / +        Err(error) if error.kind() == std::io::ErrorKind::NotFound =&gt; {} / +        Err(error) =&gt; panic!("cannot clear {}: {error}", dir.display()), (signatures differ: 3, see 2b) |
| `decode_frame` | host_capture.rs:353, host_quic_transfer.rs:211, host_reconnect.rs:198, host_save.rs:232, host_transfer.rs:400 | no - 3 body variants. V1 (1): host_capture.rs; V2 (3): host_quic_transfer.rs, host_reconnect.rs, host_transfer.rs; V3 (1): host_save.rs. Diffs: V1-&gt;V2: -fn decode_frame(protocol: ProtocolSelection, bytes: &amp;[u8]) -&gt; Frame { / +fn decode_frame(protocol: ProtocolSelection, bytes: &amp;[u8]) -&gt; protocol_v2::DeltaFrame { / -            Frame { / +            protocol_v2::DeltaFrame { / +                lane: frame.lane, / +                server_tick: frame.server_tick, / -                server_tick: frame.server_tick, / -                bytes: bytes.to_vec(), / -        ProtocolSelection::V2 =&gt; { / -            let frame = codec_v2::decode_delta(bytes).expect("v2 delivery decodes"); / -            Frame { / -                event_seq: frame.event_seq, / -                server_tick: frame.server_tick, / -                ops: frame.ops, / -                bytes: bytes.to_vec(), / -            } / -        } / +        ProtocolSelection::V2 =&gt; codec_v2::decode_delta(bytes).expect("v2 delivery decodes"), \|\| V1-&gt;V3: -                bytes: bytes.to_vec(), / -                bytes: bytes.to_vec(), (signatures differ: 2, see 2b) |
| `decode_transfer` | host_quic_resume.rs:333, host_quic_transfer.rs:226, host_reconnect.rs:213, host_reconnect_contract.rs:186, host_transfer.rs:415 | no - 2 body variants. V1 (1): host_quic_resume.rs; V2 (4): host_quic_transfer.rs, host_reconnect.rs, host_reconnect_contract.rs, host_transfer.rs. Diffs: V1-&gt;V2: -    crpg_net::codec_transfer::decode_down(bytes).expect("transfer frame decodes") / +    codec_transfer::decode_down(bytes).expect("transfer frame decodes") |
| `end_frame` | run_dedicated.rs:71, run_loop.rs:151, run_loop_contract.rs:118, run_loop_v4.rs:603, run_runner.rs:135 | no - 2 body variants. V1 (2): run_dedicated.rs, run_loop_contract.rs; V2 (3): run_loop.rs, run_loop_v4.rs, run_runner.rs. Diffs: V1-&gt;V2: -    let frame = IntentFrame { / +    codec_v2::encode_intent(&amp;IntentFrame { / -    }; / -    codec_v2::encode_intent(&amp;frame).expect("encodes") / +    }) / +    .expect("encodes") |
| `epoch_of` | host_capture.rs:247, host_reconnect.rs:150, host_reconnect_contract.rs:119, host_save.rs:164, host_transfer.rs:196 | yes - all 5 copies byte-identical (6 lines) |
| `halt_bytes` | host_lane1.rs:295, host_quic_move.rs:730, host_quic_move_resume.rs:456, host_reconnect_v4.rs:249, server_binary_movement.rs:389 | no - 3 body variants. V1 (2): host_lane1.rs, host_reconnect_v4.rs; V2 (2): host_quic_move.rs, host_quic_move_resume.rs; V3 (1): server_binary_movement.rs. Diffs: V1-&gt;V2: -    bytes(&amp;halt_intent(epoch, seq, actor)) / +    encode_intent(&amp;halt_intent(epoch, seq, actor)).expect("encodes") \|\| V1-&gt;V3: -    bytes(&amp;halt_intent(epoch, seq, actor)) / +    encode_intent(&amp;MoveIntent { / +        epoch, / +        seq, / +        actor: NetId::new(actor).expect("nonzero"), / +        body: MoveBody::Halt, / +    }) / +    .expect("encodes") |
| `host_of` | host_pages.rs:126, host_v3_publish.rs:125, host_v3_session.rs:126, host_v3_timing.rs:101, host_v4_session.rs:186 | no - 3 body variants. V1 (1): host_pages.rs; V2 (3): host_v3_publish.rs, host_v3_session.rs, host_v4_session.rs; V3 (1): host_v3_timing.rs. Diffs: V1-&gt;V2: -fn host_of(value: &amp;Value, quest: bool) -&gt; Host { / -    Host::from_history(history_of(value, quest), config(), 0).expect("wraps") / +fn host_of(value: &amp;Value) -&gt; Host { / +    Host::from_history(history_of(value), config(), 0).expect("wraps") \|\| V1-&gt;V3: -fn host_of(value: &amp;Value, quest: bool) -&gt; Host { / -    Host::from_history(history_of(value, quest), config(), 0).expect("wraps") / +fn host_of(value: &amp;Value) -&gt; Host { / +    Host::from_history( / +        history_of(value), / +        HostConfig { / +            protocol: ProtocolSelection::V2, / +            incarnation: 1, / +        }, / +        0, / +    ) / +    .expect("wraps") (signatures differ: 2, see 2b) |
| `host_record` | host_nav.rs:442, host_ops.rs:400, host_pages_contract.rs:329, host_pause.rs:196, host_records.rs:303 | yes - all 5 copies byte-identical (6 lines) |
| `payloads` | host_ops.rs:179, host_pages.rs:414, host_pages_contract.rs:336, host_pause.rs:177, host_records_contract.rs:384 | no - 3 body variants. V1 (3): host_ops.rs, host_pages_contract.rs, host_pause.rs; V2 (1): host_pages.rs; V3 (1): host_records_contract.rs. Diffs: V1-&gt;V2: -fn payloads(envelopes: &amp;[HistoryEnvelope]) -&gt; Vec&lt;HistoryEvent&gt; { / -    envelopes / +fn payloads(record: &amp;HostRecord) -&gt; Vec&lt;HistoryEvent&gt; { / +    record / +        .events \|\| V1-&gt;V3: -fn payloads(envelopes: &amp;[HistoryEnvelope]) -&gt; Vec&lt;HistoryEvent&gt; { / -    envelopes / -        .iter() / -        .map(\|envelope\| envelope.payload.clone()) / -        .collect() / +fn payloads(events: &amp;[HistoryEnvelope]) -&gt; Vec&lt;HistoryEvent&gt; { / +    events.iter().map(\|e\| e.payload.clone()).collect() (signatures differ: 3, see 2b) |
| `ai3_value` | host_ai.rs:158, host_ai_contract.rs:148, host_approach_rt.rs:251, host_approach_tb.rs:270 | no - 3 body variants. V1 (2): host_ai.rs, host_approach_tb.rs; V2 (1): host_ai_contract.rs; V3 (1): host_approach_rt.rs. Diffs: V1-&gt;V2: -    range_and_pool(movement_edits(tb3_value()), 2) / +    let mut value = movement_edits(tb3_value()); / +    set_ability_range(&amp;mut value, 98304); / +    set_pool(&amp;mut value, 2, 2); / +    value \|\| V1-&gt;V3: -    range_and_pool(movement_edits(tb3_value()), 2) / +    range_and_pool(movement_edits(tb3_value())) |
| `bind_p` | host_v3_publish.rs:483, host_v3_session.rs:207, host_v3_timing.rs:381, host_v4_session.rs:279 | no - 4 body variants. V1 (1): host_v3_publish.rs; V2 (1): host_v3_session.rs; V3 (1): host_v3_timing.rs; V4 (1): host_v4_session.rs. Diffs: V1-&gt;V2: -fn bind_p(host: &amp;mut Host, now: u64) -&gt; (PeerHandle, Client) { / -    bind3( / -        host, / -        &amp;[a()], / +fn bind_p(host: &amp;mut Host, now: u64) -&gt; PeerHandle { / +    host.bind_v3_peer( / +        control(&amp;[a()]), / +    .expect("binds") \|\| V1-&gt;V3: -    bind3( / -        host, / -        &amp;[a()], / -        full_grants(&amp;[a(), b(), c()]), / -        facts(), / -        r1(), / -        now, / -    ) / +    let (peer, client) = bind_unpublished(host, now); / +    assert_eq!( / +        client.publish(host, peer, now), / +        TransferDisposition::Published / +    ); / +    assert_eq!( / +        host.transfer_state(peer), / +        Ok(Some(TransferState { / +            next_transfer: 2, / +            in_flight: None, / +        })) / +    ); / +    (peer, client) \|\| V1-&gt;V4: -fn bind_p(host: &amp;mut Host, now: u64) -&gt; (PeerHandle, Client) { / -    bind3( / -        host, / -        &amp;[a()], / +fn bind_p(host: &amp;mut Host, now: u64) -&gt; PeerHandle { / +    host.bind_v4_peer( / +        control(&amp;[a()]), / +    .expect("binds") (signatures differ: 2, see 2b) |
| `cap` | run_loop.rs:138, run_loop_contract.rs:115, run_loop_v4.rs:221, run_runner.rs:125 | no - 2 body variants. V1 (3): run_loop.rs, run_loop_v4.rs, run_runner.rs; V2 (1): run_loop_contract.rs. Diffs: V1-&gt;V2: -fn cap(capacity: usize) -&gt; NonZeroUsize { / -    NonZeroUsize::new(capacity).expect("nonzero") / +fn cap(n: usize) -&gt; NonZeroUsize { / +    NonZeroUsize::new(n).expect("nonzero capacity") (signatures differ: 2, see 2b) |
| `declare` | audit_gaps.rs:84, host_capture.rs:224, host_legal.rs:98, host_v3_publish.rs:569 | no - 4 body variants. V1 (1): audit_gaps.rs; V2 (1): host_capture.rs; V3 (1): host_legal.rs; V4 (1): host_v3_publish.rs. Diffs: V1-&gt;V2: -    let mut out = vec![version]; / -    out.extend_from_slice(&amp;epoch); / -    out.push(LANE_COMBAT); / -    varint(&amp;mut out, seq); / -    varint(&amp;mut out, observed); / -    varint(&amp;mut out, actor); / +    let mut out = intent_header(version, epoch, seq, observed, actor); \|\| V1-&gt;V3: -fn declare( / -    version: u8, / -    epoch: [u8; 16], / -    seq: u64, / -    observed: u64, / -    actor: u64, / -    ability: Ulid, / -    target: u64, / -) -&gt; Vec&lt;u8&gt; { / -    let mut out = vec![version]; / -    out.extend_from_slice(&amp;epoch); / +fn declare(v: u8, e: [u8; 16], s: u64, o: u64, actor: u64, ab: Ulid, t: u64) -&gt; Vec&lt;u8&gt; { / +    let mut out = vec![v]; / +    out.extend_from_slice(&amp;e); / -    varint(&amp;mut out, seq); / -    varint(&amp;mut out, observed); / +    varint(&amp;mut out, s); / +    varint(&amp;mut out, o); / -    text(&amp;mut out, &amp;ability.to_string()); / -    varint(&amp;mut out, target); / +    text(&amp;mut out, &amp;ab.to_string()); / +    varint(&amp;mut out, t); \|\| V1-&gt;V4: -fn declare( / -    version: u8, / -    epoch: [u8; 16], / -    seq: u64, / -    observed: u64, / -    actor: u64, / -    ability: Ulid, / -    target: u64, / -) -&gt; Vec&lt;u8&gt; { / -    let mut out = vec![version]; / -    out.extend_from_slice(&amp;epoch); / -    out.push(LANE_COMBAT); / -    varint(&amp;mut out, seq); / -    varint(&amp;mut out, observed); / -    varint(&amp;mut out, actor); / -    out.push(0); / -    text(&amp;mut out, &amp;ability.to_string()); / -    varint(&amp;mut out, target); / -    out / +fn declare(ability: Ulid, target: u64) -&gt; IntentBody { / +    IntentBody::DeclareAction { / +        ability, / +        target: n(target), / +    } (signatures differ: 3, see 2b) |
| `decode_begin` | host_quic_transfer.rs:230, host_reconnect.rs:217, host_reconnect_contract.rs:190, host_transfer.rs:419 | yes - all 4 copies byte-identical (6 lines) |
| `decode_cancel` | host_quic_transfer.rs:244, host_reconnect.rs:231, host_reconnect_contract.rs:204, host_transfer.rs:433 | yes - all 4 copies byte-identical (8 lines) |
| `decode_chunk` | host_quic_transfer.rs:237, host_reconnect.rs:224, host_reconnect_contract.rs:197, host_transfer.rs:426 | yes - all 4 copies byte-identical (6 lines) |
| `f1` | host_approach_rt.rs:63, host_approach_tb.rs:69, host_engage.rs:47, host_rt_fight.rs:47 | yes - all 4 copies byte-identical (3 lines) |
| `f2` | host_approach_rt.rs:67, host_approach_tb.rs:73, host_engage.rs:51, host_rt_fight.rs:51 | yes - all 4 copies byte-identical (3 lines) |
| `for_version` | host_capture.rs:314, host_quic_transfer.rs:174, host_reconnect.rs:175, host_transfer.rs:351 | yes - all 4 copies byte-identical (20 lines) |
| `halt_intent` | host_lane1.rs:271, host_quic_move.rs:721, host_quic_move_resume.rs:447, host_reconnect_v4.rs:225 | yes - all 4 copies byte-identical (8 lines) |
| `health` | host_capture.rs:264, host_quic_transfer.rs:139, host_transfer.rs:316, host_v3_session.rs:224 | no - 3 body variants. V1 (2): host_capture.rs, host_transfer.rs; V2 (1): host_quic_transfer.rs; V3 (1): host_v3_session.rs. Diffs: V1-&gt;V2: -        entity: n(id), / +        entity: NetId::new(id).expect("nonzero"), \|\| V1-&gt;V3: -fn health(id: u64, health: u32, max_health: u32, dead: bool) -&gt; DeltaOp { / -    legacy(protocol::DeltaOp::Health { / -        entity: n(id), / +fn health(health: u32, max_health: u32, dead: bool) -&gt; HealthFact { / +    HealthFact { / -    }) / +    } (signatures differ: 2, see 2b) |
| `identity` | host_pages.rs:452, host_pages_contract.rs:963, host_save.rs:150, host_script_state.rs:61 | no - 3 body variants. V1 (1): host_pages.rs; V2 (1): host_pages_contract.rs; V3 (2): host_save.rs, host_script_state.rs. Diffs: V1-&gt;V2: -        campaign_id: ulid(700), / +        campaign_id: u(700), \|\| V1-&gt;V3: -        campaign_id: ulid(700), / +        campaign_id: Ulid::from_u128(700), |
| `kill` | host_engage.rs:55, host_lane1.rs:81, host_pages.rs:131, host_pages_contract.rs:313 | no - 2 body variants. V1 (2): host_engage.rs, host_lane1.rs; V2 (2): host_pages.rs, host_pages_contract.rs. Diffs: V1-&gt;V2: -fn kill() -&gt; Ulid { / -    Ulid::from_u128(604) / +fn kill(host: &amp;mut Host) { / +    let outcome = host.host_action(&amp;use_ability(a(), smite(), c())); / +    assert!(matches!(outcome, Ok(Some(_))), "{outcome:?}"); (signatures differ: 2, see 2b) |
| `legacy` | host_capture.rs:258, host_quic_transfer.rs:131, host_reconnect.rs:161, host_transfer.rs:310 | yes - all 4 copies byte-identical (3 lines) |
| `li` | host_approach_rt.rs:363, host_approach_tb.rs:358, host_legal.rs:120, host_rt_fight.rs:231 | yes - all 4 copies byte-identical (6 lines) |
| `pool_jy` | host_v3_publish.rs:77, host_v3_session.rs:78, host_v4_move.rs:77, host_v4_session.rs:87 | yes - all 4 copies byte-identical (3 lines) |
| `published` | host_quic_transfer.rs:257, host_transfer.rs:847, run_loop.rs:176, run_loop_contract.rs:129 | no - 2 body variants. V1 (1): host_quic_transfer.rs; V2 (3): host_transfer.rs, run_loop.rs, run_loop_contract.rs. Diffs: V1-&gt;V2: -        transfer: transfer_id(transfer), / +        transfer: TransferId::new(transfer).expect("nonzero"), |
| `rejected` | host_capture.rs:337, host_quic.rs:64, host_v3_publish.rs:309, host_v3_timing.rs:225 | no - 3 body variants. V1 (2): host_capture.rs, host_quic.rs; V2 (1): host_v3_publish.rs; V3 (1): host_v3_timing.rs. Diffs: V1-&gt;V2: -fn rejected(code: RejectionCode) -&gt; ReceiptStatus { / -    ReceiptStatus::Rejected(code) / +fn rejected(epoch: [u8; 16], seq: u64, code: RejectionCode) -&gt; DeltaOp { / +    receipt(epoch, seq, 0, ReceiptStatus::Rejected(code)) \|\| V1-&gt;V3: -fn rejected(code: RejectionCode) -&gt; ReceiptStatus { / -    ReceiptStatus::Rejected(code) / +fn rejected(epoch: [u8; 16], seq: u64, code: RejectionCode) -&gt; DeltaOp { / +    DeltaOp::Receipt { / +        epoch, / +        lane: LANE_COMBAT, / +        seq, / +        processed_tick: 0, / +        status: ReceiptStatus::Rejected(code), / +    } (signatures differ: 2, see 2b) |
| `resync` | host_quic_transfer.rs:265, host_reconnect.rs:402, host_transfer.rs:838, run_loop.rs:184 | no - 2 body variants. V1 (3): host_quic_transfer.rs, host_reconnect.rs, host_transfer.rs; V2 (1): run_loop.rs. Diffs: V1-&gt;V2: -fn resync(epoch: [u8; 16], after: Option&lt;u64&gt;, reason: ResyncReason) -&gt; Vec&lt;u8&gt; { / +fn resync(epoch: [u8; 16], transfer: Option&lt;u64&gt;, reason: ResyncReason) -&gt; Vec&lt;u8&gt; { / -        after: after.and_then(TransferId::new), / +        after: transfer.and_then(TransferId::new), (signatures differ: 2, see 2b) |
| `route` | host_approach_rt.rs:121, host_approach_tb.rs:127, host_nav.rs:104, host_v4_move.rs:111 | yes - all 4 copies byte-identical (7 lines) |
| `rp` | host_ai.rs:59, host_ai_contract.rs:57, host_approach_rt.rs:94, host_approach_tb.rs:100 | yes - all 4 copies byte-identical (7 lines) |
| `step` | host_pages.rs:136, host_pages_contract.rs:319, host_script_state.rs:139, host_v3_timing.rs:399 | no - 4 body variants. V1 (1): host_pages.rs; V2 (1): host_pages_contract.rs; V3 (1): host_script_state.rs; V4 (1): host_v3_timing.rs. Diffs: V1-&gt;V2: -    host.advance(50 * i).expect("time only moves forward"); / -    assert_eq!(host.server_tick(), i, "step {i}"); / +    let advanced = host.advance(50 * i).expect("advances"); / +    assert!(advanced.ticked, "step {i} ticks"); / +    assert_eq!(host.server_tick(), i); \|\| V1-&gt;V3: -fn step(host: &amp;mut Host, i: u64) { / -    host.advance(50 * i).expect("time only moves forward"); / -    assert_eq!(host.server_tick(), i, "step {i}"); / +fn step(a: &amp;mut Host, b: &amp;mut Host, i: u64) { / +    a.advance(50 * i).expect("time only moves forward"); / +    b.advance(50 * i).expect("time only moves forward"); / +    assert_eq!(a.server_tick(), i, "step {i}"); / +    assert_eq!(b.server_tick(), i, "step {i}"); / +    assert_eq!( / +        b.authority_hash(), / +        a.authority_hash(), / +        "step {i}: the authority is identical" / +    ); \|\| V1-&gt;V4: -fn step(host: &amp;mut Host, i: u64) { / -    host.advance(50 * i).expect("time only moves forward"); / -    assert_eq!(host.server_tick(), i, "step {i}"); / +fn step( / +    host: &amp;mut Host, / +    mirror: &amp;mut Mirror, / +    client: &amp;mut Client, / +    peer: PeerHandle, / +) -&gt; Vec&lt;DeltaFrame&gt; { / +    let report = host.advance(100).expect("advances"); / +    assert!(report.ticked); / +    mirror.tick(); / +    client.drain(host, peer, 100).deltas (signatures differ: 3, see 2b) |
| `tid` | host_v3_publish.rs:83, host_v3_session.rs:84, host_v3_timing.rs:66, host_v4_session.rs:93 | yes - all 4 copies byte-identical (3 lines) |
| `toggles` | host_pause.rs:143, host_v3_publish.rs:202, host_v3_session.rs:203, host_v4_session.rs:274 | yes - all 4 copies byte-identical (3 lines) |
| `u` | host_pages_contract.rs:52, host_script_state.rs:32, server_binary.rs:37, server_binary_movement.rs:48 | no - 2 body variants. V1 (3): host_pages_contract.rs, server_binary.rs, server_binary_movement.rs; V2 (1): host_script_state.rs. Diffs: V1-&gt;V2: -fn u(n: u128) -&gt; Ulid { / -    Ulid::from_u128(n) / +fn u(n: u8) -&gt; Ulid { / +    format!("{}{n}", "0".repeat(25)) / +        .parse() / +        .expect("26 characters of a valid ULID") (signatures differ: 2, see 2b) |
| `varint` | audit_gaps.rs:73, host_capture.rs:193, host_legal.rs:87, host_records_contract.rs:113 | no - 2 body variants. V1 (3): audit_gaps.rs, host_capture.rs, host_records_contract.rs; V2 (1): host_legal.rs. Diffs: V1-&gt;V2: -fn varint(out: &amp;mut Vec&lt;u8&gt;, mut value: u64) { / -    while value &gt;= 0x80 { / -        out.push((value as u8) \| 0x80); / -        value &gt;&gt;= 7; / +fn varint(out: &amp;mut Vec&lt;u8&gt;, mut v: u64) { / +    while v &gt;= 0x80 { / +        out.push((v as u8) \| 0x80); / +        v &gt;&gt;= 7; / -    out.push(value as u8); / +    out.push(v as u8); (signatures differ: 2, see 2b) |
| `ai3rt_value` | host_ai.rs:175, host_ai_contract.rs:163, host_approach_rt.rs:256 | no - 3 body variants. V1 (1): host_ai.rs; V2 (1): host_ai_contract.rs; V3 (1): host_approach_rt.rs. Diffs: V1-&gt;V2: -    range_and_pool(movement_edits(rt3_value()), 2) / +    let mut value = movement_edits(rt3_value()); / +    set_ability_range(&amp;mut value, 98304); / +    set_pool(&amp;mut value, 2, 2); / +    value \|\| V1-&gt;V3: -    range_and_pool(movement_edits(rt3_value()), 2) / +    range_and_pool(movement_edits(rt3_value())) |
| `bind` | host_save.rs:310, run_loop.rs:133, run_runner.rs:120 | no - 2 body variants. V1 (1): host_save.rs; V2 (2): run_loop.rs, run_runner.rs. Diffs: V1-&gt;V2: -fn bind(host: &amp;mut Host, now: u64) -&gt; PeerHandle { / -    host.bind_peer(all_actors(), full_grants(), now) / +fn bind(host: &amp;mut Host) -&gt; PeerHandle { / +    host.bind_peer(control(&amp;[a(), b(), c()]), full_grants(), 0) (signatures differ: 2, see 2b) |
| `connect_movement` | host_quic_move.rs:373, host_quic_move_resume.rs:350, server_binary_movement.rs:379 | no - 3 body variants. V1 (1): host_quic_move.rs; V2 (1): host_quic_move_resume.rs; V3 (1): server_binary_movement.rs. Diffs: V1-&gt;V2: -    let hello = crpg_net_quic::Hello { / -        wire_version: MOVEMENT_WIRE_VERSION, / -        credential: credential.clone(), / -    }; / -    let pending = std::thread::spawn(move \|\| { / -        QuicClient::connect_movement(client_config(ClientLimits::v1()), addr, &amp;hello) / -    }); / -    let (decision, steps) = decide_hello(qh, clock, 0); / -    let quic = pending / -        .join() / -        .expect("client thread") / -        .expect("connect_movement"); / -    let HelloOutcome::Accepted { invitation, peer } = decision.outcome else { / -        panic!("expected Accepted, got {decision:?}"); / -    }; / -    let _ = invitation; / -    let client = MvClient { / -        quic, / -        conn: decision.conn, / -        peer, / -        lane0: Vec::new(), / -        lane1: Vec::new(), / -        entries: Vec::new(), / -        receipts: Vec::new(), / -        datagrams: Vec::new(), / -        closed: None, / -    }; / -    (client, decision, steps) / +    connect_movement_via(qh, clock, addr, credential) \|\| V1-&gt;V3: -fn connect_movement( / -    qh: &amp;mut QuicHost, / -    clock: &amp;mut TestClock, / -    credential: &amp;Credential, / -) -&gt; (MvClient, HelloDecision, Vec&lt;Step&gt;) { / -    let addr = qh.local_addr(); / -    let hello = crpg_net_quic::Hello { / +fn connect_movement(port: u16) -&gt; Result&lt;QuicClient, ConnectError&gt; { / +    let server = SocketAddr::from(([127, 0, 0, 1], port)); / +    let hello = Hello { / -        credential: credential.clone(), / +        credential: rig::credential(&amp;x()), / -    let pending = std::thread::spawn(move \|\| { / -        QuicClient::connect_movement(client_config(ClientLimits::v1()), addr, &amp;hello) / -    }); / -    let (decision, steps) = decide_hello(qh, clock, 0); / -    let quic = pending / -        .join() / -        .expect("client thread") / -        .expect("connect_movement"); / -    let HelloOutcome::Accepted { invitation, peer } = decision.outcome else { / -        panic!("expected Accepted, got {decision:?}"); / -    }; / -    let _ = invitation; / -    let client = MvClient { / -        quic, / -        conn: decision.conn, / -        peer, / -        lane0: Vec::new(), / -        lane1: Vec::new(), / -        entries: Vec::new(), / -        receipts: Vec::new(), / -        datagrams: Vec::new(), / -        closed: None, / -    }; / -    (client, decision, steps) / +    QuicClient::connect_movement(rig::client_config(ClientLimits::v1()), server, &amp;hello) (signatures differ: 2, see 2b) |
| `decoded` | host_quic.rs:962, host_v3_publish.rs:597, host_v3_session.rs:377 | no - 2 body variants. V1 (1): host_quic.rs; V2 (2): host_v3_publish.rs, host_v3_session.rs. Diffs: V1-&gt;V2: -fn decoded( / -    protocol: ProtocolSelection, / -    delivered: &amp;BTreeMap&lt;PeerHandle, Vec&lt;Vec&lt;u8&gt;&gt;&gt;, / -) -&gt; BTreeMap&lt;PeerHandle, Vec&lt;Frame&gt;&gt; { / -    delivered / -        .iter() / -        .map(\|(peer, frames)\| { / -            ( / -                *peer, / -                frames / -                    .iter() / -                    .map(\|bytes\| decode_frame(protocol, bytes)) / -                    .collect(), / -            ) / -        }) / -        .collect() / +fn decoded(entry: &amp;DeliveryEntry) -&gt; TransferDown { / +    transfer_v3::decode_down(&amp;entry.bytes).expect("a 0x82 frame") (signatures differ: 2, see 2b) |
| `denied` | host_reconnect.rs:458, host_reconnect_contract.rs:175, host_reconnect_v4.rs:494 | yes - all 3 copies byte-identical (6 lines) |
| `died` | host_capture.rs:278, host_quic_transfer.rs:153, host_transfer.rs:330 | no - 2 body variants. V1 (2): host_capture.rs, host_transfer.rs; V2 (1): host_quic_transfer.rs. Diffs: V1-&gt;V2: -    legacy(protocol::DeltaOp::Died { entity: n(id) }) / +    legacy(protocol::DeltaOp::Died { / +        entity: NetId::new(id).expect("nonzero"), / +    }) |
| `e7` | host_ai.rs:49, host_ai_contract.rs:44, host_nav.rs:58 | yes - all 3 copies byte-identical (3 lines) |
| `enter` | host_capture.rs:261, host_quic_transfer.rs:134, host_transfer.rs:313 | no - 2 body variants. V1 (2): host_capture.rs, host_transfer.rs; V2 (1): host_quic_transfer.rs. Diffs: V1-&gt;V2: -    legacy(protocol::DeltaOp::EntityEnter { entity: n(id) }) / +    legacy(protocol::DeltaOp::EntityEnter { / +        entity: NetId::new(id).expect("nonzero"), / +    }) |
| `entries` | host_pages.rs:422, host_pages_contract.rs:325, host_save.rs:198 | no - 3 body variants. V1 (1): host_pages.rs; V2 (1): host_pages_contract.rs; V3 (1): host_save.rs. Diffs: V1-&gt;V2: -    host.read_capture_entries(0, MAX_CAPTURE_PAGE) / -        .expect("readable") / +    host.read_capture_entries(0, 256).expect("readable") \|\| V1-&gt;V3: -fn entries(host: &amp;Host) -&gt; Vec&lt;CaptureEntry&gt; { / -    host.read_capture_entries(0, MAX_CAPTURE_PAGE) / -        .expect("readable") / +fn entries(dir: &amp;Path) -&gt; Vec&lt;String&gt; { / +    let mut names: Vec&lt;String&gt; = fs::read_dir(dir) / +        .expect("readable directory") / +        .map(\|entry\| { / +            entry / +                .expect("readable entry") / +                .file_name() / +                .to_string_lossy() / +                .into_owned() / +        }) / +        .collect(); / +    names.sort(); / +    names (signatures differ: 2, see 2b) |
| `facts_op` | host_v3_publish.rs:241, host_v4_move.rs:675, host_v4_session.rs:404 | no - 2 body variants. V1 (1): host_v3_publish.rs; V2 (2): host_v4_move.rs, host_v4_session.rs. Diffs: V1-&gt;V2: -    DeltaOp::EntityFacts { / +    DeltaOp::V3(DeltaOpV3::EntityFacts { / -    } / +    }) |
| `fill_journal` | host_ai.rs:531, host_ai_contract.rs:486, host_nav.rs:1067 | no - 2 body variants. V1 (2): host_ai.rs, host_nav.rs; V2 (1): host_ai_contract.rs. Diffs: V1-&gt;V2: +    use crpg_net::protocol::ReceiptStatus as RS; / -        assert_eq!(rig.end_turn(peer, seq, active), ReceiptStatus::Applied); / +        assert_eq!(rig.end_turn(peer, seq, active), RS::Applied); / -        rig.drain(peer); / +        let entries = rig.host.take_delivery_entries(peer).expect("bound"); / +        if let Some(last) = entries.last() { / +            rig.host / +                .acknowledge_delivery(peer, last.ordinal) / +                .expect("acks"); / +        } |
| `fs` | host_v3_publish.rs:222, host_v4_move.rs:656, host_v4_session.rs:385 | yes - all 3 copies byte-identical (18 lines) |
| `full_after_1` | host_reconnect.rs:133, host_reconnect_contract.rs:129, host_transfer.rs:233 | yes - all 3 copies byte-identical (6 lines) |
| `hex` | host_save.rs:624, server_binary.rs:60, server_binary_movement.rs:71 | no - 2 body variants. V1 (1): host_save.rs; V2 (2): server_binary.rs, server_binary_movement.rs. Diffs: V1-&gt;V2: -fn hex(text: &amp;str) -&gt; Vec&lt;u8&gt; { / -    let digits: Vec&lt;u8&gt; = text.bytes().filter(\|b\| !b.is_ascii_whitespace()).collect(); / -    digits / -        .chunks(2) / -        .map(\|pair\| { / -            u8::from_str_radix(std::str::from_utf8(pair).expect("ascii"), 16).expect("hex digit") / -        }) / -        .collect() / +fn hex(bytes: &amp;[u8]) -&gt; String { / +    bytes.iter().map(\|b\| format!("{b:02x}")).collect() (signatures differ: 2, see 2b) |
| `id` | dedicated_smoke.rs:38, server_binary.rs:42, server_binary_movement.rs:53 | no - 2 body variants. V1 (1): dedicated_smoke.rs; V2 (2): server_binary.rs, server_binary_movement.rs. Diffs: V1-&gt;V2: -        campaign_id: CAMPAIGN.parse().expect("a campaign id"), / +        campaign_id: u(1), |
| `initial_full_state` | host_capture.rs:671, host_quic_transfer.rs:195, host_transfer.rs:382 | yes - all 3 copies byte-identical (11 lines) |
| `intent_bytes` | host_legal.rs:168, host_v3_publish.rs:528, host_v3_timing.rs:434 | no - 3 body variants. V1 (1): host_legal.rs; V2 (1): host_v3_publish.rs; V3 (1): host_v3_timing.rs. Diffs: V1-&gt;V2: -fn intent_bytes(host: &amp;Host, peer: PeerHandle, seq: u64, o: &amp;LegalIntent) -&gt; Vec&lt;u8&gt; { / -    let e = host.epoch(peer).expect("epoch"); / -    let t = host.server_tick(); / -    match &amp;o.body { / -        IntentBody::DeclareAction { ability, target } =&gt; { / -            declare(2, e, seq, t, o.actor.get(), *ability, target.get()) / -        } / -        IntentBody::EndTurn =&gt; end_turn(2, e, seq, t, o.actor.get()), / -    } / +fn intent_bytes( / +    host: &amp;Host, / +    peer: PeerHandle, / +    seq: u64, / +    actor: u64, / +    observed_tick: u64, / +    body: IntentBody, / +) -&gt; Vec&lt;u8&gt; { / +    codec_v3::encode_intent(&amp;IntentFrame { / +        epoch: host.epoch(peer).expect("bound"), / +        lane: LANE_COMBAT, / +        seq, / +        observed_tick, / +        actor: n(actor), / +        body, / +    }) / +    .expect("encodes") \|\| V1-&gt;V3: -fn intent_bytes(host: &amp;Host, peer: PeerHandle, seq: u64, o: &amp;LegalIntent) -&gt; Vec&lt;u8&gt; { / -    let e = host.epoch(peer).expect("epoch"); / -    let t = host.server_tick(); / -    match &amp;o.body { / -        IntentBody::DeclareAction { ability, target } =&gt; { / -            declare(2, e, seq, t, o.actor.get(), *ability, target.get()) / -        } / -        IntentBody::EndTurn =&gt; end_turn(2, e, seq, t, o.actor.get()), / -    } / +fn intent_bytes(host: &amp;Host, peer: PeerHandle, seq: u64, actor: u64, body: IntentBody) -&gt; Vec&lt;u8&gt; { / +    codec_v3::encode_intent(&amp;IntentFrame { / +        epoch: host.epoch(peer).expect("bound"), / +        lane: LANE_COMBAT, / +        seq, / +        observed_tick: host.server_tick(), / +        actor: n(actor), / +        body, / +    }) / +    .expect("encodes") (signatures differ: 3, see 2b) |
| `jv` | host_ai.rs:294, host_approach_rt.rs:71, host_approach_tb.rs:77 | no - 2 body variants. V1 (1): host_ai.rs; V2 (2): host_approach_rt.rs, host_approach_tb.rs. Diffs: V1-&gt;V2: -    "000000000000000000000000JV".parse().expect("ulid") / +    Ulid::from_u128(603) |
| `move_to_bytes` | host_lane1.rs:299, host_quic_move.rs:734, host_reconnect_v4.rs:253 | no - 2 body variants. V1 (2): host_lane1.rs, host_reconnect_v4.rs; V2 (1): host_quic_move.rs. Diffs: V1-&gt;V2: -fn move_to_bytes(epoch: [u8; 16], seq: u64, actor: u64, to: (i32, i32, i32)) -&gt; Vec&lt;u8&gt; { / -    bytes(&amp;move_to_intent(epoch, seq, actor, to)) / +fn move_to_bytes(epoch: [u8; 16], seq: u64, actor: u64, to: Point) -&gt; Vec&lt;u8&gt; { / +    encode_intent(&amp;MoveIntent { / +        epoch, / +        seq, / +        actor: n(actor), / +        body: MoveBody::MoveTo { destination: to }, / +    }) / +    .expect("encodes") (signatures differ: 2, see 2b) |
| `r0` | host_v3_publish.rs:192, host_v3_session.rs:193, host_v4_session.rs:261 | no - 2 body variants. V1 (2): host_v3_publish.rs, host_v3_session.rs; V2 (1): host_v4_session.rs. Diffs: V1-&gt;V2: -    PauseRights::default() / +    PauseRights { / +        pause: false, / +        unpause: false, / +    } |
| `range_and_pool` | host_ai.rs:137, host_approach_rt.rs:260, host_approach_tb.rs:208 | no - 2 body variants. V1 (2): host_ai.rs, host_approach_tb.rs; V2 (1): host_approach_rt.rs. Diffs: V1-&gt;V2: -fn range_and_pool(mut value: Value, pool_max: u32) -&gt; Value { / +fn range_and_pool(mut value: Value) -&gt; Value { / -    value["world"]["combat"]["definition"]["pool_max"] = json!(pool_max); / -    value["world"]["combat"]["definition"]["pools"][0]["max"] = json!(pool_max); / +    value["world"]["combat"]["definition"]["pool_max"] = json!(2); / +    value["world"]["combat"]["definition"]["pools"][0]["max"] = json!(2); / -        combatant[1]["action_pool"]["max"] = json!(pool_max); / -        combatant[1]["action_pool"]["current"] = json!(pool_max); / +        combatant[1]["action_pool"]["max"] = json!(2); / +        combatant[1]["action_pool"]["current"] = json!(2); (signatures differ: 2, see 2b) |
| `replay` | host_quic.rs:701, host_quic_resume.rs:356, host_quic_transfer.rs:1486 | no - 3 body variants. V1 (1): host_quic.rs; V2 (1): host_quic_resume.rs; V3 (1): host_quic_transfer.rs. Diffs: V1-&gt;V2: -    protocol: ProtocolSelection, / -    grants: &amp;Grants, / -) -&gt; Result&lt;Outcome, String&gt; { / -    let mut host = new_host(protocol); / -    let mut last_take: BTreeMap&lt;PeerHandle, Vec&lt;Vec&lt;u8&gt;&gt;&gt; = BTreeMap::new(); / -    let mut acked: BTreeMap&lt;PeerHandle, u64&gt; = BTreeMap::new(); / -    let mut delivered: BTreeMap&lt;PeerHandle, Vec&lt;Vec&lt;u8&gt;&gt;&gt; = BTreeMap::new(); / +    resume_requests: &amp;BTreeMap&lt;ConnectionId, Vec&lt;u8&gt;&gt;, / +    epoch: [u8; 16], / +) -&gt; Result&lt;(), String&gt; { / +    let mut host = new_host(V2); / -                HostCall::BindPeer { / -                    invitation, result, .. / -                } =&gt; { / -                    let (control, grants) = grants.get(invitation).ok_or("unknown invitation")?; / -                    let got = host.bind_peer(control.clone(), grants.clone(), *now); / +                HostCall::BindPeer { result, .. } =&gt; { / +                    let got = host.bind_peer(all_actors(), full_grants(), *now); / -                HostCall::BindSnapshotPeer { / -                    invitation, result, .. / -                } =&gt; { / -                    let (control, grants) = grants.get(invitation).ok_or("unknown invitation")?; / -                    let got = host.bind_snapshot_peer(control.clone(), grants.clone(), *now); / +                HostCall::BindSnapshotPeer { result, .. } =&gt; { / +                    let got = host.bind_snapshot_peer(all_actors(), full_grants(), *now); / -                    let got = host.take_delivery(*peer); / +                    let got = host.take_delivery_entries(*peer); / -                    } / -                    if let Ok(frames) = got { / -                        last_take.insert(*peer, frames); / -                    let before = acked.get(peer).copied().unwrap_or(0); / -                    let k = (*through - before) as usize; / -                    let frames = last_take.get(peer).ok_or("ack without take")?; / -                    delivered / -                        .entry(*peer) / -                        .or_default() / -                        .extend(frames[..k].iter().cloned()); / -                    acked.insert(*peer, *through); / -                HostCall::IssueResumeTicket { .. } / -                \| HostCall::CheckFrame { .. } / -                \| HostCall::BeginGrace { .. } / -                \| HostCall::ResumePeer { .. } =&gt; { / -                    return Err(format!("step {index}: resume call in a start trace")); / +                HostCall::IssueResumeTicket { peer, result } =&gt; { / +                    let proof = ResumeProof::new(proof(epoch)).expect("32-byte proof"); / +                    let got = host.issue_resume_ticket(*peer, proof); / +                    if got.as_ref().map(\|_\| ()).map_err(Clone::clone) != *result { / +                        return Err(format!("step {index}: ticket {got:?} != {result:?}")); / +                    } / +                } / +                HostCall::CheckFrame { / +                    peer, / +                    fence, / +                    result, / +                    .. / +                } =&gt; { / +                    let got = host.check_frame(*peer, *fence); / +                    if got != *result { / +                        return Err(format!("step {index}: check {got:?} != {result:?}")); / +                    } / +                } / +                HostCall::BeginGrace { peer, result } =&gt; { / +                    let got = host.begin_grace(*peer, *now); / +                    if got != *result { / +                        return Err(format!("step {index}: grace {got:?} != {result:?}")); / +                    } / +                } / +                HostCall::ResumePeer { conn, result } =&gt; { / +                    let bytes = resume_requests / +                        .get(conn) / +                        .ok_or(format!("step {index}: no resume request on {conn:?}"))?; / +                    let request = codec_resume::decode_request(bytes) / +                        .map_err(\|e\| format!("step {index}: resume decode {e:?}"))?; / +                    let got = host.resume_peer(&amp;request, *now); / +                    if got != *result { / +                        return Err(format!("step {index}: resume {got:?} != {result:?}")); / +                    } / -    Ok(outcome_of(&amp;host, delivered)) / +    Ok(()) \|\| V1-&gt;V3: -    grants: &amp;Grants, / +    grants: &amp;BTreeMap&lt;InvitationId, (ControlGrant, DisclosureGrants)&gt;, / +    mirrors: &amp;[Mirror], / +    force_lane0: bool, / +    check_mirrors: bool, / -    let mut last_take: BTreeMap&lt;PeerHandle, Vec&lt;Vec&lt;u8&gt;&gt;&gt; = BTreeMap::new(); / -    let mut acked: BTreeMap&lt;PeerHandle, u64&gt; = BTreeMap::new(); / +    let mut invitation_peer: BTreeMap&lt;InvitationId, PeerHandle&gt; = BTreeMap::new(); / +    let mut pending: BTreeMap&lt;PeerHandle, Vec&lt;crpg_server::host::DeliveryEntry&gt;&gt; = BTreeMap::new(); / +                    if let Ok(peer) = got { / +                        invitation_peer.insert(*invitation, peer); / +                    } / -                    let got = host.bind_snapshot_peer(control.clone(), grants.clone(), *now); / +                    let got = if force_lane0 { / +                        host.bind_peer(control.clone(), grants.clone(), *now) / +                    } else { / +                        host.bind_snapshot_peer(control.clone(), grants.clone(), *now) / +                    }; / +                    } / +                    if let Ok(peer) = got { / +                        invitation_peer.insert(*invitation, peer); / -                    let got = host.take_delivery(*peer); / +                    let got = host.take_delivery_entries(*peer); / -                    if let Ok(frames) = got { / -                        last_take.insert(*peer, frames); / +                    if let Ok(entries) = got { / +                        pending.entry(*peer).or_default().extend(entries); / -                    let before = acked.get(peer).copied().unwrap_or(0); / -                    let k = (*through - before) as usize; / -                    let frames = last_take.get(peer).ok_or("ack without take")?; / -                    delivered / -                        .entry(*peer) / -                        .or_default() / -                        .extend(frames[..k].iter().cloned()); / -                    acked.insert(*peer, *through); / +                    if let Some(entries) = pending.get_mut(peer) { / +                        let mut keep = Vec::new(); / +                        for entry in entries.drain(..) { / +                            if entry.ordinal &lt;= *through { / +                                delivered.entry(*peer).or_default().push(entry.bytes); / +                            } else { / +                                keep.push(entry); / +                            } / +                        } / +                        *entries = keep; / +                    } / +        for mirror in mirrors.iter().filter(\|mirror\| mirror.after == index + 1) { / +            let peer = invitation_peer / +                .get(&amp;mirror.invitation) / +                .copied() / +                .ok_or(format!("step {index}: mirror without a binding"))?; / +            let got = host.set_grants(peer, mirror.grants.clone()); / +            if check_mirrors &amp;&amp; got != Ok(mirror.result.clone()) { / +                return Err(format!( / +                    "step {index}: grants {got:?} != {:?}", / +                    mirror.result / +                )); / +            } / +        } / -    Ok(outcome_of(&amp;host, delivered)) / +    Ok(Outcome { / +        hash: host.authority_hash(), / +        executions: host.executions(), / +        last_capture: host.last_capture(), / +        delivered, / +    }) (signatures differ: 3, see 2b) |
| `report` | host_ai.rs:322, host_ai_contract.rs:260, host_pause.rs:203 | no - 2 body variants. V1 (2): host_ai.rs, host_ai_contract.rs; V2 (1): host_pause.rs. Diffs: V1-&gt;V2: -fn report(steps: Vec&lt;AiStep&gt;, capped: bool) -&gt; Result&lt;AiReport, HostError&gt; { / -    Ok(AiReport { steps, capped }) / +fn report( / +    ticked: bool, / +    timer_ended_turn: Option&lt;EntityId&gt;, / +    paused: Option&lt;PauseReason&gt;, / +) -&gt; AdvanceReport { / +    AdvanceReport { / +        ticked, / +        timer_ended_turn, / +        paused, / +    } (signatures differ: 2, see 2b) |
| `req` | host_reconnect.rs:427, host_reconnect_contract.rs:144, host_reconnect_v4.rs:461 | no - 2 body variants. V1 (2): host_reconnect.rs, host_reconnect_v4.rs; V2 (1): host_reconnect_contract.rs. Diffs: V1-&gt;V2: -fn req(epoch: [u8; 16], fence: u64, proof: ResumeProof) -&gt; ResumeRequest { / +fn req(epoch: [u8; 16], fence_raw: u64, proof: ResumeProof) -&gt; ResumeRequest { / -        fence: ConnectionFence::new(fence).expect("nonzero fence"), / +        fence: fence(fence_raw), / -            lane: 0, / +            lane: LANE_COMBAT, (signatures differ: 2, see 2b) |
| `resolved` | host_capture.rs:290, host_quic_transfer.rs:158, host_records_contract.rs:388 | no - 3 body variants. V1 (1): host_capture.rs; V2 (1): host_quic_transfer.rs; V3 (1): host_records_contract.rs. Diffs: V1-&gt;V2: -        actor: n(actor), / -        target: n(target), / +        actor: NetId::new(actor).expect("nonzero"), / +        target: NetId::new(target).expect("nonzero"), \|\| V1-&gt;V3: -fn resolved(actor: u64, target: u64, ability: Ulid, outcome: &amp;str, damage: u32) -&gt; DeltaOp { / -    DeltaOp::ActionResolved { / -        actor: n(actor), / -        target: n(target), / +fn resolved( / +    actor: EntityId, / +    target: EntityId, / +    ability: Ulid, / +    outcome: &amp;str, / +    damage: u32, / +) -&gt; HistoryEvent { / +    HistoryEvent::ActionResolved { / +        actor, / +        target, (signatures differ: 2, see 2b) |
| `restart` | host_pages.rs:460, host_save.rs:554, host_script_state.rs:153 | no - 3 body variants. V1 (1): host_pages.rs; V2 (1): host_save.rs; V3 (1): host_script_state.rs. Diffs: V1-&gt;V2: -fn restart(host: Host, path: &amp;Path, now_ms: u64) -&gt; Host { / -    save_host_file(path, &amp;host, &amp;identity()).expect("quiescent save"); / +fn restart(run: Run, path: &amp;Path, incarnation: u64) -&gt; Run { / +    save_host_file(path, &amp;run.host, &amp;identity()).expect("quiescent save"); / +    let hash = run.host.authority_hash(); / +    let last_capture = run.host.last_capture(); / +    let capture_acknowledged = run.host.capture_acknowledged(); / +    let records = run.records(); / +    let Run { / +        host, / +        protocol, / +        now, / +        .. / +    } = run; / -    load_host_file(path, &amp;identity(), 2, now_ms) / -        .expect("the fresh save loads") / -        .host / + / +    let LoadedSave { / +        host, / +        engine_version, / +    } = load_host_file(path, &amp;identity(), incarnation, now).expect("loads"); / +    assert_eq!(engine_version, ENGINE_VERSION); / +    assert_eq!(host.incarnation(), incarnation); / +    assert_eq!(host.protocol(), protocol); / +    assert_eq!(host.authority_hash(), hash); / +    assert_eq!(host.last_capture(), last_capture); / +    assert_eq!(host.capture_acknowledged(), capture_acknowledged); / +    assert_eq!( / +        host.read_captures(capture_acknowledged, 256) / +            .expect("readable"), / +        records, / +        "retained records, epochs included, are history" / +    ); / +    assert_eq!(host.executions(), 0, "per host lifetime"); / +    let run = Run::from_host(host, protocol, now); / +    assert_eq!( / +        run.host.epoch(run.peer).expect("bound"), / +        epoch_of(incarnation, 1) / +    ); / +    run \|\| V1-&gt;V3: +    let saved = host.authority_hash(); / -    load_host_file(path, &amp;identity(), 2, now_ms) / +    let mut loaded = load_host_file(path, &amp;identity(), 2, now_ms) / -        .host / +        .host; / +    assert_eq!( / +        loaded.authority_hash(), / +        saved, / +        "the load keeps the authority" / +    ); / +    loaded.unpause(now_ms).expect("a restored host is paused"); / +    loaded (signatures differ: 2, see 2b) |
| `result` | host_capture.rs:657, host_quic.rs:68, host_quic_transfer.rs:752 | yes - all 3 copies byte-identical (9 lines) |
| `samples` | host_lane1.rs:500, host_reconnect_v4.rs:369, host_v4_move.rs:616 | yes - all 3 copies byte-identical (12 lines) |
| `started` | host_capture.rs:299, host_quic_transfer.rs:167, host_transfer.rs:333 | no - 2 body variants. V1 (2): host_capture.rs, host_transfer.rs; V2 (1): host_quic_transfer.rs. Diffs: V1-&gt;V2: -        actor: n(actor), / +        actor: NetId::new(actor).expect("nonzero"), |
| `state` | host_v3_publish.rs:506, host_v3_session.rs:418, host_v4_session.rs:657 | no - 2 body variants. V1 (2): host_v3_publish.rs, host_v3_session.rs; V2 (1): host_v4_session.rs. Diffs: V1-&gt;V2: -        capture_acknowledged: host.capture_acknowledged(), / -        paused: host.paused(), / -        remaining: host.turn_timer_remaining_ms(), |
| `tb3` | run_dedicated.rs:67, run_loop.rs:128, run_runner.rs:115 | no - 2 body variants. V1 (1): run_dedicated.rs; V2 (2): run_loop.rs, run_runner.rs. Diffs: V1-&gt;V2: -fn tb3(now: u64) -&gt; Host { / -    Host::from_history(fixture(), config(), now).expect("wraps an acknowledged authority") / +fn tb3() -&gt; Host { / +    Host::from_history(history_of(&amp;tb3_value()), config(), 0).expect("wraps") (signatures differ: 2, see 2b) |
| `text` | audit_gaps.rs:80, host_capture.rs:201, host_legal.rs:94 | no - 2 body variants. V1 (2): audit_gaps.rs, host_capture.rs; V2 (1): host_legal.rs. Diffs: V1-&gt;V2: -fn text(out: &amp;mut Vec&lt;u8&gt;, value: &amp;str) { / -    varint(out, value.len() as u64); / -    out.extend_from_slice(value.as_bytes()); / +fn text(out: &amp;mut Vec&lt;u8&gt;, v: &amp;str) { / +    varint(out, v.len() as u64); / +    out.extend_from_slice(v.as_bytes()); (signatures differ: 2, see 2b) |
| `turn` | host_capture.rs:272, host_quic_transfer.rs:147, host_transfer.rs:324 | no - 2 body variants. V1 (2): host_capture.rs, host_transfer.rs; V2 (1): host_quic_transfer.rs. Diffs: V1-&gt;V2: -        active: active.map(n), / +        active: active.and_then(NetId::new), |
| `twin_cycle` | run_loop.rs:196, run_loop_v4.rs:378, run_runner.rs:150 | no - 2 body variants. V1 (2): run_loop.rs, run_runner.rs; V2 (1): run_loop_v4.rs. Diffs: V1-&gt;V2: -fn twin_cycle(host: &amp;mut Host, peer: PeerHandle, frames: &amp;[Vec&lt;u8&gt;], now: u64) -&gt; Vec&lt;Vec&lt;u8&gt;&gt; { / -    for frame in frames { / -        assert_eq!(host.ingest(peer, frame, now), Ok(IngestDisposition::Staged)); / +fn twin_cycle(host: &amp;mut Host, peer: PeerHandle, moves: &amp;[Vec&lt;u8&gt;], now: u64) -&gt; Vec&lt;Vec&lt;u8&gt;&gt; { / +    for frame in moves { / +        assert!( / +            matches!( / +                host.ingest_move(peer, frame, now), / +                Ok(MoveAdmission::Admitted { .. }) / +            ), / +            "the suite setup admits every sent move" / +        ); / +    let mut out = Vec::new(); / +    out.extend(entries.into_iter().map(\|entry\| entry.bytes)); / +    out.extend(host.take_move_receipts(peer).expect("receipts")); / +    out.extend(host.take_samples(peer).expect("samples")); / -    entries.into_iter().map(\|entry\| entry.bytes).collect() / +    out (signatures differ: 2, see 2b) |
| `v4_intent` | host_approach_tb.rs:611, host_v4_move.rs:585, host_v4_session.rs:701 | yes - all 3 copies byte-identical (11 lines) |
| `x` | run_intake_observer.rs:29, server_binary.rs:50, server_binary_movement.rs:61 | yes - all 3 copies byte-identical (3 lines) |
| `y` | run_intake_observer.rs:34, server_binary.rs:55, server_binary_movement.rs:66 | yes - all 3 copies byte-identical (3 lines) |

Two-copy or single history builders outside the 3+ table (noted because they are history builders): `history_with` at `host_pages_contract.rs:102` (same shape as the quest variant of `history_of` but uses `u(QUEST)`/`u(START)`), `history_of_v3` at `host_reconnect.rs:496` (body identical to `history_of` V1, different name), and `checkpoint_history` at `host_pages_contract.rs:357` (single copy).

### 2b. Same-named helpers whose signatures differ

Signatures are whitespace-collapsed text before `{`. Only names with 3+ copies and more than one signature variant are listed.

- `full_grants`:
  - SIG1 `fn full_grants() -> DisclosureGrants` - audit_gaps.rs:51, host_capture.rs:146, host_legal.rs:63, host_ops.rs:139, host_pages.rs:327, host_pages_contract.rs:383, host_pause.rs:119, host_rate_policy.rs:69, host_reconnect.rs:110, host_reconnect_contract.rs:98, host_records.rs:118, host_records_contract.rs:92, host_rt_fight.rs:216, host_save.rs:128, host_transfer.rs:121, host_v3_timing.rs:130, run_loop.rs:99, run_loop_contract.rs:91, run_runner.rs:86
  - SIG2 `fn full_grants(entities: &[EntityId]) -> DisclosureGrants` - host_ai.rs:259, host_ai_contract.rs:300, host_approach_rt.rs:312, host_approach_tb.rs:307, host_lane1.rs:216, host_nav.rs:228, host_quic_move.rs:170, host_quic_move_resume.rs:156, host_reconnect_v4.rs:170, host_v3_publish.rs:146, host_v3_session.rs:147, host_v4_move.rs:208, host_v4_session.rs:207, run_loop_v4.rs:169
- `history_of`:
  - SIG1 `fn history_of(value: &Value) -> HistoryWorld` - dedicated_smoke.rs:708, host_ai.rs:227, host_ai_contract.rs:268, host_approach_rt.rs:280, host_approach_tb.rs:275, host_engage.rs:156, host_lane1.rs:184, host_nav.rs:196, host_ops.rs:114, host_pause.rs:94, host_quic_move.rs:145, host_quic_move_resume.rs:131, host_reconnect_v4.rs:138, host_records.rs:93, host_records_contract.rs:180, host_rt_fight.rs:152, host_v3_publish.rs:109, host_v3_session.rs:110, host_v3_timing.rs:92, host_v4_move.rs:175, host_v4_session.rs:170, run_loop.rs:74, run_loop_contract.rs:66, run_loop_v4.rs:136, run_runner.rs:61
  - SIG2 `fn history_of(value: &Value, quest: bool) -> HistoryWorld` - host_pages.rs:107
- `config`:
  - SIG1 `fn config() -> HostConfig` - host_ai.rs:236, host_ai_contract.rs:277, host_approach_rt.rs:289, host_approach_tb.rs:284, host_engage.rs:165, host_lane1.rs:193, host_legal.rs:81, host_nav.rs:205, host_pages.rs:119, host_pages_contract.rs:114, host_pause.rs:136, host_reconnect_v4.rs:147, host_records.rs:135, host_rt_fight.rs:161, host_script_state.rs:54, host_v3_publish.rs:118, host_v3_session.rs:119, host_v4_move.rs:184, host_v4_session.rs:179, run_dedicated.rs:59, run_loop.rs:116, run_loop_contract.rs:106, run_loop_v4.rs:145, run_runner.rs:107
  - SIG2 `fn config(protocol: ProtocolSelection) -> HostConfig` - host_ops.rs:156
- `tb3_value`:
  - SIG1 `fn tb3_value() -> Value` - host_ai.rs:88, host_ai_contract.rs:78, host_approach_rt.rs:134, host_approach_tb.rs:140, host_engage.rs:81, host_lane1.rs:114, host_nav.rs:116, host_ops.rs:77, host_pages.rs:89, host_pages_contract.rs:84, host_pause.rs:72, host_reconnect_v4.rs:86, host_records.rs:71, host_rt_fight.rs:77, host_v3_publish.rs:87, host_v3_session.rs:88, host_v3_timing.rs:70, host_v4_move.rs:119, host_v4_session.rs:113, run_loop.rs:69, run_loop_contract.rs:63, run_loop_v4.rs:84, run_runner.rs:56
  - SIG2 `fn tb3_value() -> serde_json::Value` - host_reconnect.rs:492
- `m10`:
  - SIG1 `fn m10() -> NavMesh` - host_ai.rs:76, host_ai_contract.rs:321, host_approach_rt.rs:112, host_approach_tb.rs:118, host_engage.rs:73, host_lane1.rs:106, host_nav.rs:85, host_quic_move.rs:94, host_quic_move_resume.rs:80, host_reconnect_v4.rs:78, host_rt_fight.rs:69, host_v4_move.rs:102, run_loop_v4.rs:80
  - SIG2 `fn m10() -> crpg_nav::NavMesh` - host_v4_session.rs:307
- `facts`:
  - SIG1 `fn facts() -> FactGrants` - host_approach_rt.rs:333, host_approach_tb.rs:328, host_lane1.rs:237, host_quic_move.rs:191, host_quic_move_resume.rs:177, host_reconnect_v4.rs:191, host_v3_publish.rs:168, host_v3_session.rs:169, host_v3_timing.rs:152, host_v4_move.rs:234, host_v4_session.rs:229, run_loop_v4.rs:191
  - SIG2 `fn facts() -> Vec<PlacementFacts>` - host_pages_contract.rs:130
- `drain`:
  - SIG1 `fn drain(host: &mut Host, peer: PeerHandle) -> Vec<DeliveryEntry>` - host_ai.rs:375, host_lane1.rs:573, host_nav.rs:288, host_v4_move.rs:477
  - SIG2 `fn drain(host: &mut Host, peer: PeerHandle) -> Vec<Vec<u8>>` - host_pages.rs:345
  - SIG3 `fn drain(host: &mut Host, peer: PeerHandle) -> (Vec<Vec<u8>>, Vec<DeliveryEntry>)` - host_pages_contract.rs:427
  - SIG4 `fn drain(client: &mut impl Transport) -> Vec<Vec<u8>>` - run_loop.rs:212, run_loop_v4.rs:404, run_runner.rs:166
- `encounter`:
  - SIG1 `fn encounter() -> Ulid` - host_capture.rs:104, host_legal.rs:37, host_ops.rs:70, host_reconnect.rs:77, host_records.rs:64, host_records_contract.rs:69, host_rt_fight.rs:195, host_transfer.rs:88
  - SIG2 `fn encounter(mode: Option<NetMode>, pending: Option<Option<NetMode>>, elapsed: u64) -> DeltaOp` - host_v3_publish.rs:280
- `fixture`:
  - SIG1 `fn fixture() -> HistoryWorld` - audit_gaps.rs:67, host_capture.rs:122, host_legal.rs:43, host_reconnect.rs:85, host_reconnect_contract.rs:73, host_save.rs:103, host_transfer.rs:96
  - SIG2 `fn fixture() -> Fixture` - host_script_state.rs:76
- `assert_unchanged`:
  - SIG1 `fn assert_unchanged(host: &mut Host, before: &State, peers: &[PeerHandle])` - host_ai.rs:363, host_nav.rs:276, host_v4_session.rs:675
  - SIG2 `fn assert_unchanged(host: &mut Host, before: &State)` - host_approach_rt.rs:631, host_approach_tb.rs:653, host_v4_move.rs:465
  - SIG3 `fn assert_unchanged(rig: &mut Rig, before: &State, peers: &[PeerHandle])` - host_lane1.rs:538
- `end`:
  - SIG1 `fn end(actor: NetId) -> LegalIntent` - host_legal.rs:126, host_rt_fight.rs:237
  - SIG2 `fn end(actor: EntityId) -> CombatAction` - host_ops.rs:415, host_pages_contract.rs:308, host_pause.rs:184, run_loop.rs:123, run_loop_contract.rs:112
- `receipt`:
  - SIG1 `fn receipt(epoch: [u8; 16], seq: u64, processed_tick: u64, status: ReceiptV3) -> DeltaOpV3` - host_approach_tb.rs:380, host_v4_move.rs:629
  - SIG2 `fn receipt(epoch: [u8; 16], seq: u64, tick: u64, status: ReceiptStatus) -> DeltaOp` - host_capture.rs:281, host_reconnect.rs:165, host_records.rs:318, host_transfer.rs:339, host_v3_publish.rs:295
- `state_of`:
  - SIG1 `fn state_of(host: &mut Host, peers: &[PeerHandle]) -> State` - host_ai.rs:350, host_nav.rs:263, host_v4_move.rs:452
  - SIG2 `fn state_of(host: &mut Host) -> State` - host_ai_contract.rs:338
  - SIG3 `fn state_of(host: &Host) -> State` - host_approach_rt.rs:622, host_approach_tb.rs:644
  - SIG4 `fn state_of(rig: &mut Rig, peers: &[PeerHandle]) -> State` - host_lane1.rs:524
- `end_turn`:
  - SIG1 `fn end_turn(version: u8, epoch: [u8; 16], seq: u64, observed: u64, actor: u64) -> Vec<u8>` - audit_gaps.rs:104, host_capture.rs:241
  - SIG2 `fn end_turn(actor: EntityId) -> CombatAction` - host_ai.rs:306, host_ai_contract.rs:244
  - SIG3 `fn end_turn(actor: NetId) -> LegalIntent` - host_approach_tb.rs:365
  - SIG4 `fn end_turn(v: u8, e: [u8; 16], s: u64, o: u64, actor: u64) -> Vec<u8>` - host_legal.rs:110
- `case_dir`:
  - SIG1 `fn case_dir() -> PathBuf` - host_pages.rs:439, host_script_state.rs:99
  - SIG2 `fn case_dir(case: &str) -> PathBuf` - host_pages_contract.rs:971, run_source_rules.rs:340
  - SIG3 `fn case_dir(case: &str, tag: &str) -> PathBuf` - host_save.rs:183
- `decode_frame`:
  - SIG1 `fn decode_frame(protocol: ProtocolSelection, bytes: &[u8]) -> Frame` - host_capture.rs:353, host_save.rs:232
  - SIG2 `fn decode_frame(protocol: ProtocolSelection, bytes: &[u8]) -> protocol_v2::DeltaFrame` - host_quic_transfer.rs:211, host_reconnect.rs:198, host_transfer.rs:400
- `host_of`:
  - SIG1 `fn host_of(value: &Value, quest: bool) -> Host` - host_pages.rs:126
  - SIG2 `fn host_of(value: &Value) -> Host` - host_v3_publish.rs:125, host_v3_session.rs:126, host_v3_timing.rs:101, host_v4_session.rs:186
- `payloads`:
  - SIG1 `fn payloads(envelopes: &[HistoryEnvelope]) -> Vec<HistoryEvent>` - host_ops.rs:179, host_pages_contract.rs:336, host_pause.rs:177
  - SIG2 `fn payloads(record: &HostRecord) -> Vec<HistoryEvent>` - host_pages.rs:414
  - SIG3 `fn payloads(events: &[HistoryEnvelope]) -> Vec<HistoryEvent>` - host_records_contract.rs:384
- `bind_p`:
  - SIG1 `fn bind_p(host: &mut Host, now: u64) -> (PeerHandle, Client)` - host_v3_publish.rs:483, host_v3_timing.rs:381
  - SIG2 `fn bind_p(host: &mut Host, now: u64) -> PeerHandle` - host_v3_session.rs:207, host_v4_session.rs:279
- `cap`:
  - SIG1 `fn cap(capacity: usize) -> NonZeroUsize` - run_loop.rs:138, run_loop_v4.rs:221, run_runner.rs:125
  - SIG2 `fn cap(n: usize) -> NonZeroUsize` - run_loop_contract.rs:115
- `declare`:
  - SIG1 `fn declare( version: u8, epoch: [u8; 16], seq: u64, observed: u64, actor: u64, ability: Ulid, target: u64, ) -> Vec<u8>` - audit_gaps.rs:84, host_capture.rs:224
  - SIG2 `fn declare(v: u8, e: [u8; 16], s: u64, o: u64, actor: u64, ab: Ulid, t: u64) -> Vec<u8>` - host_legal.rs:98
  - SIG3 `fn declare(ability: Ulid, target: u64) -> IntentBody` - host_v3_publish.rs:569
- `health`:
  - SIG1 `fn health(id: u64, health: u32, max_health: u32, dead: bool) -> DeltaOp` - host_capture.rs:264, host_quic_transfer.rs:139, host_transfer.rs:316
  - SIG2 `fn health(health: u32, max_health: u32, dead: bool) -> HealthFact` - host_v3_session.rs:224
- `kill`:
  - SIG1 `fn kill() -> Ulid` - host_engage.rs:55, host_lane1.rs:81
  - SIG2 `fn kill(host: &mut Host)` - host_pages.rs:131, host_pages_contract.rs:313
- `rejected`:
  - SIG1 `fn rejected(code: RejectionCode) -> ReceiptStatus` - host_capture.rs:337, host_quic.rs:64
  - SIG2 `fn rejected(epoch: [u8; 16], seq: u64, code: RejectionCode) -> DeltaOp` - host_v3_publish.rs:309, host_v3_timing.rs:225
- `resync`:
  - SIG1 `fn resync(epoch: [u8; 16], after: Option<u64>, reason: ResyncReason) -> Vec<u8>` - host_quic_transfer.rs:265, host_reconnect.rs:402, host_transfer.rs:838
  - SIG2 `fn resync(epoch: [u8; 16], transfer: Option<u64>, reason: ResyncReason) -> Vec<u8>` - run_loop.rs:184
- `step`:
  - SIG1 `fn step(host: &mut Host, i: u64)` - host_pages.rs:136, host_pages_contract.rs:319
  - SIG2 `fn step(a: &mut Host, b: &mut Host, i: u64)` - host_script_state.rs:139
  - SIG3 `fn step( host: &mut Host, mirror: &mut Mirror, client: &mut Client, peer: PeerHandle, ) -> Vec<DeltaFrame>` - host_v3_timing.rs:399
- `u`:
  - SIG1 `fn u(n: u128) -> Ulid` - host_pages_contract.rs:52, server_binary.rs:37, server_binary_movement.rs:48
  - SIG2 `fn u(n: u8) -> Ulid` - host_script_state.rs:32
- `varint`:
  - SIG1 `fn varint(out: &mut Vec<u8>, mut value: u64)` - audit_gaps.rs:73, host_capture.rs:193, host_records_contract.rs:113
  - SIG2 `fn varint(out: &mut Vec<u8>, mut v: u64)` - host_legal.rs:87
- `bind`:
  - SIG1 `fn bind(host: &mut Host, now: u64) -> PeerHandle` - host_save.rs:310
  - SIG2 `fn bind(host: &mut Host) -> PeerHandle` - run_loop.rs:133, run_runner.rs:120
- `connect_movement`:
  - SIG1 `fn connect_movement( qh: &mut QuicHost, clock: &mut TestClock, credential: &Credential, ) -> (MvClient, HelloDecision, Vec<Step>)` - host_quic_move.rs:373, host_quic_move_resume.rs:350
  - SIG2 `fn connect_movement(port: u16) -> Result<QuicClient, ConnectError>` - server_binary_movement.rs:379
- `decoded`:
  - SIG1 `fn decoded( protocol: ProtocolSelection, delivered: &BTreeMap<PeerHandle, Vec<Vec<u8>>>, ) -> BTreeMap<PeerHandle, Vec<Frame>>` - host_quic.rs:962
  - SIG2 `fn decoded(entry: &DeliveryEntry) -> TransferDown` - host_v3_publish.rs:597, host_v3_session.rs:377
- `entries`:
  - SIG1 `fn entries(host: &Host) -> Vec<CaptureEntry>` - host_pages.rs:422, host_pages_contract.rs:325
  - SIG2 `fn entries(dir: &Path) -> Vec<String>` - host_save.rs:198
- `hex`:
  - SIG1 `fn hex(text: &str) -> Vec<u8>` - host_save.rs:624
  - SIG2 `fn hex(bytes: &[u8]) -> String` - server_binary.rs:60, server_binary_movement.rs:71
- `intent_bytes`:
  - SIG1 `fn intent_bytes(host: &Host, peer: PeerHandle, seq: u64, o: &LegalIntent) -> Vec<u8>` - host_legal.rs:168
  - SIG2 `fn intent_bytes( host: &Host, peer: PeerHandle, seq: u64, actor: u64, observed_tick: u64, body: IntentBody, ) -> Vec<u8>` - host_v3_publish.rs:528
  - SIG3 `fn intent_bytes(host: &Host, peer: PeerHandle, seq: u64, actor: u64, body: IntentBody) -> Vec<u8>` - host_v3_timing.rs:434
- `move_to_bytes`:
  - SIG1 `fn move_to_bytes(epoch: [u8; 16], seq: u64, actor: u64, to: (i32, i32, i32)) -> Vec<u8>` - host_lane1.rs:299, host_reconnect_v4.rs:253
  - SIG2 `fn move_to_bytes(epoch: [u8; 16], seq: u64, actor: u64, to: Point) -> Vec<u8>` - host_quic_move.rs:734
- `range_and_pool`:
  - SIG1 `fn range_and_pool(mut value: Value, pool_max: u32) -> Value` - host_ai.rs:137, host_approach_tb.rs:208
  - SIG2 `fn range_and_pool(mut value: Value) -> Value` - host_approach_rt.rs:260
- `replay`:
  - SIG1 `fn replay( protocol: ProtocolSelection, steps: &[Step], sent: &BTreeMap<ConnectionId, Vec<Vec<u8>>>, grants: &Grants, ) -> Result<Outcome, String>` - host_quic.rs:701
  - SIG2 `fn replay( steps: &[Step], sent: &BTreeMap<ConnectionId, Vec<Vec<u8>>>, resume_requests: &BTreeMap<ConnectionId, Vec<u8>>, epoch: [u8; 16], ) -> Result<(), String>` - host_quic_resume.rs:356
  - SIG3 `fn replay( protocol: ProtocolSelection, steps: &[Step], sent: &BTreeMap<ConnectionId, Vec<Vec<u8>>>, grants: &BTreeMap<InvitationId, (ControlGrant, DisclosureGrants)>, mirrors: &[Mirror], force_lane0: bool, check_mirrors: bool, ) -> Result<Outcome, String>` - host_quic_transfer.rs:1486
- `report`:
  - SIG1 `fn report(steps: Vec<AiStep>, capped: bool) -> Result<AiReport, HostError>` - host_ai.rs:322, host_ai_contract.rs:260
  - SIG2 `fn report( ticked: bool, timer_ended_turn: Option<EntityId>, paused: Option<PauseReason>, ) -> AdvanceReport` - host_pause.rs:203
- `req`:
  - SIG1 `fn req(epoch: [u8; 16], fence: u64, proof: ResumeProof) -> ResumeRequest` - host_reconnect.rs:427, host_reconnect_v4.rs:461
  - SIG2 `fn req(epoch: [u8; 16], fence_raw: u64, proof: ResumeProof) -> ResumeRequest` - host_reconnect_contract.rs:144
- `resolved`:
  - SIG1 `fn resolved(actor: u64, target: u64, ability: Ulid, outcome: &str, damage: u32) -> DeltaOp` - host_capture.rs:290, host_quic_transfer.rs:158
  - SIG2 `fn resolved( actor: EntityId, target: EntityId, ability: Ulid, outcome: &str, damage: u32, ) -> HistoryEvent` - host_records_contract.rs:388
- `restart`:
  - SIG1 `fn restart(host: Host, path: &Path, now_ms: u64) -> Host` - host_pages.rs:460, host_script_state.rs:153
  - SIG2 `fn restart(run: Run, path: &Path, incarnation: u64) -> Run` - host_save.rs:554
- `tb3`:
  - SIG1 `fn tb3(now: u64) -> Host` - run_dedicated.rs:67
  - SIG2 `fn tb3() -> Host` - run_loop.rs:128, run_runner.rs:115
- `text`:
  - SIG1 `fn text(out: &mut Vec<u8>, value: &str)` - audit_gaps.rs:80, host_capture.rs:201
  - SIG2 `fn text(out: &mut Vec<u8>, v: &str)` - host_legal.rs:94
- `twin_cycle`:
  - SIG1 `fn twin_cycle(host: &mut Host, peer: PeerHandle, frames: &[Vec<u8>], now: u64) -> Vec<Vec<u8>>` - run_loop.rs:196, run_runner.rs:150
  - SIG2 `fn twin_cycle(host: &mut Host, peer: PeerHandle, moves: &[Vec<u8>], now: u64) -> Vec<Vec<u8>>` - run_loop_v4.rs:378

## 3. Test-file shapes

All paths are relative to `crates/crpg-server/tests/`. Lines are quoted verbatim from the file; the number before the colon is the 1-based line number. No top-level test file has a `#![allow(...)]` or any other inner attribute; the only inner attribute under `tests/` is `support/quic_host_rig.rs:1` (`#![allow(dead_code)] // Test support: each case uses a different subset of these helpers.`). `#[path]` includes and mod/use lines follow for each file; mid-file `use` lines are included where they occur.

### `audit_gaps.rs` (197 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `audit_gaps.rs:3`: `use crpg_core::{EntityId, Ulid};`
  - `audit_gaps.rs:4`: `use crpg_net::protocol::{ReceiptStatus, RejectionCode, LANE_COMBAT};`
  - `audit_gaps.rs:5`: `use crpg_server::checkpoint::{load_checkpoint, CheckpointError};`
  - `audit_gaps.rs:6`: `use crpg_server::host::{`
  - `audit_gaps.rs:7`: `    ControlGrant, DisclosureGrants, EntityDisclosure, Host, HostConfig, IngestDisposition,`
  - `audit_gaps.rs:8`: `    ProtocolSelection,`
  - `audit_gaps.rs:9`: `};`
  - `audit_gaps.rs:10`: `use crpg_sim::HistoryWorld;`
  - `audit_gaps.rs:11`: `use serde_json::json;`

### `dedicated_smoke.rs` (1293 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]` `dedicated_smoke.rs:15`: `#[path = "support/quic_host_rig.rs"]`
- mod/use lines:
  - `dedicated_smoke.rs:16`: `mod rig;`
  - `dedicated_smoke.rs:18`: `use std::collections::{BTreeMap, BTreeSet};`
  - `dedicated_smoke.rs:19`: `use std::io::{BufRead, BufReader, Write};`
  - `dedicated_smoke.rs:20`: `use std::net::SocketAddr;`
  - `dedicated_smoke.rs:21`: `use std::path::{Path, PathBuf};`
  - `dedicated_smoke.rs:22`: `use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};`
  - `dedicated_smoke.rs:23`: `use std::sync::mpsc::{self, Receiver, RecvTimeoutError};`
  - `dedicated_smoke.rs:24`: `use std::time::{Duration, Instant};`
  - `dedicated_smoke.rs:26`: `use crpg_net::protocol::{ReceiptStatus, RejectionCode};`
  - `dedicated_smoke.rs:27`: `use crpg_net::protocol_v2::DeltaOp;`
  - `dedicated_smoke.rs:28`: `use crpg_net_quic::{ClientLimits, Hello, QuicClient};`
  - `dedicated_smoke.rs:29`: `use crpg_server::save::{load_host_file, save_host_file, SaveIdentity};`
  - `dedicated_smoke.rs:30`: `use crpg_sim::{CombatAction, HistoryWorld};`
  - `dedicated_smoke.rs:31`: `use rig::{Frame, Replica, State};`
  - `dedicated_smoke.rs:32`: `use serde_json::{json, Value};`
  - `dedicated_smoke.rs:636`: `use crpg_net::movement_v4::{`
  - `dedicated_smoke.rs:637`: `    decode_down, encode_intent, MoveBody, MoveDown, MoveIntent, MoveOutcome, MoveReceipt,`
  - `dedicated_smoke.rs:638`: `};`
  - `dedicated_smoke.rs:639`: `use crpg_net::outbox_v4::MoveOutbox;`
  - `dedicated_smoke.rs:640`: `use crpg_net::pool_v4::{`
  - `dedicated_smoke.rs:641`: `    GateMode, ReassemblyPoolV4, ReceiverIdV4, ReplicaUpdateV4, TransferLimitsV3,`
  - `dedicated_smoke.rs:642`: `};`
  - `dedicated_smoke.rs:643`: `use crpg_net::protocol::NetId;`
  - `dedicated_smoke.rs:644`: `use crpg_net::protocol_transfer::{TransferId, TransferUp};`
  - `dedicated_smoke.rs:645`: `use crpg_net::protocol_v3::{PauseRights, RejectionCode as MoveCode};`
  - `dedicated_smoke.rs:646`: `use crpg_net::protocol_v4::{Point, SessionEpoch};`
  - `dedicated_smoke.rs:647`: `use crpg_net::replica_v4::ReplicaWorldV4;`
  - `dedicated_smoke.rs:648`: `use crpg_net::transfer_v3;`
  - `dedicated_smoke.rs:649`: `use crpg_net_quic::{Channel, MOVEMENT_WIRE_VERSION};`
  - `dedicated_smoke.rs:650`: `use crpg_server::host::{`
  - `dedicated_smoke.rs:651`: `    DeliveryKind, EntityFactGrant, FactGrants, Host, PeerHandle, TransferDisposition,`
  - `dedicated_smoke.rs:652`: `    DEFAULT_HOST_GRANTS,`
  - `dedicated_smoke.rs:653`: `};`

### `host_ai.rs` (1303 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_ai.rs:14`: `use crpg_ai::{host_route, Decision, SideId, Sides};`
  - `host_ai.rs:15`: `use crpg_core::{EntityId, Fx16_16, Ulid};`
  - `host_ai.rs:16`: `use crpg_nav::{bake_box, NavMesh, NavRect};`
  - `host_ai.rs:17`: `use crpg_net::codec_v2;`
  - `host_ai.rs:18`: `use crpg_net::protocol::{IntentBody, IntentFrame, NetId, ReceiptStatus, LANE_COMBAT};`
  - `host_ai.rs:19`: `use crpg_net::protocol_v3::PauseReason;`
  - `host_ai.rs:20`: `use crpg_server::checkpoint::load_checkpoint;`
  - `host_ai.rs:21`: `use crpg_server::host::{`
  - `host_ai.rs:22`: `    AiBudget, AiReport, AiStep, ControlGrant, DeliveryEntry, DisclosureGrants, EntityDisclosure,`
  - `host_ai.rs:23`: `    Host, HostConfig, HostError, PeerHandle, ProtocolSelection, MVP_AI_BUDGET,`
  - `host_ai.rs:24`: `};`
  - `host_ai.rs:25`: `use crpg_sim::{`
  - `host_ai.rs:26`: `    history_hash, legal_actions, CombatAction, HistoryWorld, MoveRoute, NavRevision, RouteTag,`
  - `host_ai.rs:27`: `    StandingOrder,`
  - `host_ai.rs:28`: `};`
  - `host_ai.rs:29`: `use serde_json::{json, Value};`

### `host_ai_contract.rs` (1601 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_ai_contract.rs:9`: `use crpg_ai::{Decision, SideId, Sides, AI_ROUTE_TAG};`
  - `host_ai_contract.rs:10`: `use crpg_core::{EntityId, Fx16_16, Ulid};`
  - `host_ai_contract.rs:11`: `use crpg_nav::{bake_box, NavMesh, NavRect};`
  - `host_ai_contract.rs:12`: `use crpg_net::codec_v2;`
  - `host_ai_contract.rs:13`: `use crpg_net::protocol::{IntentBody, IntentFrame, NetId, ReceiptStatus, LANE_COMBAT};`
  - `host_ai_contract.rs:14`: `use crpg_net::protocol_v3::PauseReason;`
  - `host_ai_contract.rs:15`: `use crpg_server::checkpoint::load_checkpoint;`
  - `host_ai_contract.rs:16`: `use crpg_server::host::{`
  - `host_ai_contract.rs:17`: `    AiBudget, AiReport, AiStep, ControlGrant, DisclosureGrants, EntityDisclosure, Host, HostConfig,`
  - `host_ai_contract.rs:18`: `    HostError, PeerHandle, ProtocolSelection, HOST_ROUTE_TAG, MVP_AI_BUDGET,`
  - `host_ai_contract.rs:19`: `};`
  - `host_ai_contract.rs:20`: `use crpg_sim::{`
  - `host_ai_contract.rs:21`: `    history_hash, legal_actions, CombatAction, CombatError, HistoryWorld, LegalActionsError,`
  - `host_ai_contract.rs:22`: `    MoveRoute, NavRevision, RouteTag, RT_CLOCK_MAX,`
  - `host_ai_contract.rs:23`: `};`
  - `host_ai_contract.rs:24`: `use serde_json::{json, Value};`

### `host_approach_rt.rs` (1822 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_approach_rt.rs:19`: `use crpg_ai::{Decision, SideId, Sides};`
  - `host_approach_rt.rs:20`: `use crpg_core::{EntityId, Fx16_16, Ulid};`
  - `host_approach_rt.rs:21`: `use crpg_nav::{bake_box, NavMesh, NavRect};`
  - `host_approach_rt.rs:22`: `use crpg_net::codec_v3;`
  - `host_approach_rt.rs:23`: `use crpg_net::codec_v4;`
  - `host_approach_rt.rs:24`: `use crpg_net::facts_v3::EncounterGrants;`
  - `host_approach_rt.rs:25`: `use crpg_net::movement_v4::{encode_intent, MoveBody, MoveIntent};`
  - `host_approach_rt.rs:26`: `use crpg_net::protocol::{IntentBody, NetId, ReceiptStatus, RejectionCode, LANE_COMBAT};`
  - `host_approach_rt.rs:27`: `use crpg_net::protocol_v3::{`
  - `host_approach_rt.rs:28`: `    IntentBody as IntentBodyV3, IntentFrame as IntentFrameV3, PauseReason, PauseRights,`
  - `host_approach_rt.rs:29`: `};`
  - `host_approach_rt.rs:30`: `use crpg_net::protocol_v4::{IntentBody as IntentBodyV4, IntentFrame as IntentFrameV4, Point};`
  - `host_approach_rt.rs:31`: `use crpg_server::capture::CaptureEntry;`
  - `host_approach_rt.rs:32`: `use crpg_server::checkpoint::load_checkpoint;`
  - `host_approach_rt.rs:33`: `use crpg_server::host::{`
  - `host_approach_rt.rs:34`: `    AdmissionResult, ApproachIntent, ControlGrant, DisclosureGrants, EntityDisclosure,`
  - `host_approach_rt.rs:35`: `    EntityFactGrant, FactGrants, Host, HostConfig, HostError, IngestDisposition, LegalIntent,`
  - `host_approach_rt.rs:36`: `    MoveAdmission, PeerHandle, ProtocolSelection, DEFAULT_HOST_GRANTS,`
  - `host_approach_rt.rs:37`: `};`
  - `host_approach_rt.rs:38`: `use crpg_sim::{`
  - `host_approach_rt.rs:39`: `    history_hash, state_hash, validate_action, CombatAction, CombatError, EncounterMode,`
  - `host_approach_rt.rs:40`: `    HistoryEvent, HistoryWorld, MoveRoute, NavRevision, RouteTag, StandingOrder,`
  - `host_approach_rt.rs:41`: `};`
  - `host_approach_rt.rs:42`: `use serde_json::{json, Value};`

### `host_approach_tb.rs` (1146 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_approach_tb.rs:23`: `use crpg_core::{EntityId, Fx16_16, Ulid};`
  - `host_approach_tb.rs:24`: `use crpg_nav::{bake_box, NavMesh, NavRect};`
  - `host_approach_tb.rs:25`: `use crpg_net::codec_v3;`
  - `host_approach_tb.rs:26`: `use crpg_net::codec_v4;`
  - `host_approach_tb.rs:27`: `use crpg_net::facts_v3::EncounterGrants;`
  - `host_approach_tb.rs:28`: `use crpg_net::protocol::{IntentBody, NetId, ReceiptStatus, RejectionCode, LANE_COMBAT};`
  - `host_approach_tb.rs:29`: `use crpg_net::protocol_transfer::{TransferId, TransferUp};`
  - `host_approach_tb.rs:30`: `use crpg_net::protocol_v3::{`
  - `host_approach_tb.rs:31`: `    DeltaOp as DeltaOpV3, IntentBody as IntentBodyV3, IntentFrame as IntentFrameV3, PauseRights,`
  - `host_approach_tb.rs:32`: `    ReceiptStatus as ReceiptV3,`
  - `host_approach_tb.rs:33`: `};`
  - `host_approach_tb.rs:34`: `use crpg_net::protocol_v4::{`
  - `host_approach_tb.rs:35`: `    DeltaOp, IntentBody as IntentBodyV4, IntentFrame as IntentFrameV4, Point,`
  - `host_approach_tb.rs:36`: `};`
  - `host_approach_tb.rs:37`: `use crpg_net::transfer_v3;`
  - `host_approach_tb.rs:38`: `use crpg_server::capture::CaptureEntry;`
  - `host_approach_tb.rs:39`: `use crpg_server::host::{`
  - `host_approach_tb.rs:40`: `    AdmissionResult, ApproachIntent, ControlGrant, DeliveryEntry, DisclosureGrants,`
  - `host_approach_tb.rs:41`: `    EntityDisclosure, EntityFactGrant, FactGrants, Host, HostConfig, HostError, IngestDisposition,`
  - `host_approach_tb.rs:42`: `    LegalIntent, PeerHandle, ProtocolSelection, TransferDisposition, DEFAULT_HOST_GRANTS,`
  - `host_approach_tb.rs:43`: `};`
  - `host_approach_tb.rs:44`: `use crpg_sim::{`
  - `host_approach_tb.rs:45`: `    history_hash, CombatAction, CombatError, EncounterMode, HistoryEvent, HistoryWorld, MoveRoute,`
  - `host_approach_tb.rs:46`: `    NavRevision, RouteTag,`
  - `host_approach_tb.rs:47`: `};`
  - `host_approach_tb.rs:48`: `use serde_json::{json, Value};`

### `host_capture.rs` (2769 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_capture.rs:25`: `use std::collections::{BTreeMap, BTreeSet};`
  - `host_capture.rs:27`: `use crpg_core::{EntityId, Ulid};`
  - `host_capture.rs:28`: `use crpg_net::codec;`
  - `host_capture.rs:29`: `use crpg_net::codec_v2;`
  - `host_capture.rs:30`: `use crpg_net::protocol::{`
  - `host_capture.rs:31`: `    self, IntentBody, IntentFrame, NetId, ReceiptStatus, RejectionCode, LANE_COMBAT,`
  - `host_capture.rs:32`: `    MAX_INTENT_FRAME_BYTES, SEQ_LAST,`
  - `host_capture.rs:33`: `};`
  - `host_capture.rs:34`: `use crpg_net::protocol_v2::{self, DeltaOp};`
  - `host_capture.rs:35`: `use crpg_server::capture::{`
  - `host_capture.rs:36`: `    CapturedHealth, CapturedOutcome, CapturedRecord, CapturedTurn, CapturedView, MAX_CAPTURE_PAGE,`
  - `host_capture.rs:37`: `    MAX_CAPTURE_RECORDS, MAX_CAPTURE_RECORD_BYTES, MAX_DELIVERY_BYTES_PER_COMMAND_PEER,`
  - `host_capture.rs:38`: `    MAX_DELIVERY_OPS_PER_COMMAND, MAX_NEW_EVENTS_PER_COMMAND,`
  - `host_capture.rs:39`: `};`
  - `host_capture.rs:40`: `use crpg_server::checkpoint::{`
  - `host_capture.rs:41`: `    load_checkpoint, load_checkpoint_from_reader, CheckpointError, CHECKPOINT_VERSION,`
  - `host_capture.rs:42`: `    MAX_CHECKPOINT_BYTES,`
  - `host_capture.rs:43`: `};`
  - `host_capture.rs:44`: `use crpg_server::host::{`
  - `host_capture.rs:45`: `    AdmissionResult, ControlGrant, DisclosureGrants, EntityDisclosure, GrantUpdate, Host,`
  - `host_capture.rs:46`: `    HostConfig, HostError, IngestDisposition, PeerHandle, ProtocolSelection, PumpSummary,`
  - `host_capture.rs:47`: `    MAX_PEERS,`
  - `host_capture.rs:48`: `};`
  - `host_capture.rs:49`: `use crpg_sim::{`
  - `host_capture.rs:50`: `    history_hash, CombatAction, CombatError, HistoryEnvelope, HistoryEvent, HistoryWorld,`
  - `host_capture.rs:51`: `};`
  - `host_capture.rs:52`: `use serde_json::json;`

### `host_engage.rs` (453 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_engage.rs:18`: `use crpg_ai::{SideId, Sides};`
  - `host_engage.rs:19`: `use crpg_core::{EntityId, Fx16_16, Ulid};`
  - `host_engage.rs:20`: `use crpg_nav::{bake_box, NavMesh, NavRect};`
  - `host_engage.rs:21`: `use crpg_net::protocol_v3::PauseReason;`
  - `host_engage.rs:22`: `use crpg_server::host::{AdvanceReport, Host, HostConfig, ProtocolSelection, MVP_AI_BUDGET};`
  - `host_engage.rs:23`: `use crpg_sim::{`
  - `host_engage.rs:24`: `    history_hash, CombatAction, EncounterMode, HistoryWorld, MoveRoute, NavRevision, RouteTag,`
  - `host_engage.rs:25`: `};`
  - `host_engage.rs:26`: `use serde_json::{json, Value};`

### `host_lane1.rs` (3592 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_lane1.rs:25`: `use crpg_core::{EntityId, Fx16_16, Ulid};`
  - `host_lane1.rs:26`: `use crpg_nav::{bake_box, NavMesh, NavRect};`
  - `host_lane1.rs:27`: `use crpg_net::codec_v4;`
  - `host_lane1.rs:28`: `use crpg_net::facts_v3::EncounterGrants;`
  - `host_lane1.rs:29`: `use crpg_net::movement_v4::{`
  - `host_lane1.rs:30`: `    decode_down, encode_intent, MoveBody, MoveDown, MoveIntent, MoveOutcome as MoveVerdict,`
  - `host_lane1.rs:31`: `    MoveReceipt, MoveSample, SampleEntry,`
  - `host_lane1.rs:32`: `};`
  - `host_lane1.rs:33`: `use crpg_net::outbox_v4::MoveOutbox;`
  - `host_lane1.rs:34`: `use crpg_net::pool_v4::{`
  - `host_lane1.rs:35`: `    GateMode, ReassemblyPoolV4, ReceiverIdV4, ReplicaUpdateV4, TransferLimitsV3,`
  - `host_lane1.rs:36`: `};`
  - `host_lane1.rs:37`: `use crpg_net::protocol::{`
  - `host_lane1.rs:38`: `    NetId, ReceiptStatus, LANE_COMBAT, POLICY_INGRESS_BYTES_PER_PEER,`
  - `host_lane1.rs:39`: `    POLICY_INGRESS_FRAMES_PER_PEER,`
  - `host_lane1.rs:40`: `};`
  - `host_lane1.rs:41`: `use crpg_net::protocol_transfer::{TransferId, TransferUp};`
  - `host_lane1.rs:42`: `use crpg_net::protocol_v3::{PauseRights, RejectionCode as CodeV3};`
  - `host_lane1.rs:43`: `use crpg_net::protocol_v4::SessionEpoch;`
  - `host_lane1.rs:44`: `use crpg_net::protocol_v4::{IntentBody as IntentBodyV4, IntentFrame as IntentFrameV4, Point};`
  - `host_lane1.rs:45`: `use crpg_net::replica_v4::ReplicaWorldV4;`
  - `host_lane1.rs:46`: `use crpg_net::transfer_v3;`
  - `host_lane1.rs:47`: `use crpg_server::capture::CaptureEntry;`
  - `host_lane1.rs:48`: `use crpg_server::host::{`
  - `host_lane1.rs:49`: `    AdvanceReport, ControlGrant, DeliveryEntry, DisclosureGrants, EntityDisclosure,`
  - `host_lane1.rs:50`: `    EntityFactGrant, FactGrants, GrantUpdate, Host, HostConfig, HostError, IngestDisposition,`
  - `host_lane1.rs:51`: `    MoveAdmission, PeerHandle, ProtocolSelection, TransferDisposition, TransferState,`
  - `host_lane1.rs:52`: `    DEFAULT_HOST_GRANTS,`
  - `host_lane1.rs:53`: `};`
  - `host_lane1.rs:54`: `use crpg_sim::{`
  - `host_lane1.rs:55`: `    history_hash, CombatAction, HistoryEvent, HistoryWorld, MoveRoute, NavRevision, RouteTag,`
  - `host_lane1.rs:56`: `};`
  - `host_lane1.rs:57`: `use serde_json::{json, Value};`

### `host_legal.rs` (678 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_legal.rs:3`: `use crpg_core::{EntityId, Ulid};`
  - `host_legal.rs:4`: `use crpg_net::protocol::{`
  - `host_legal.rs:5`: `    IntentBody, NetId, ReceiptStatus, RejectionCode, LANE_COMBAT, MAX_INTENT_FRAME_BYTES,`
  - `host_legal.rs:6`: `};`
  - `host_legal.rs:7`: `use crpg_server::host::{`
  - `host_legal.rs:8`: `    ControlGrant, DisclosureGrants, EntityDisclosure, Host, HostConfig, HostError,`
  - `host_legal.rs:9`: `    IngestDisposition, LegalIntent, PeerHandle, ProtocolSelection,`
  - `host_legal.rs:10`: `};`
  - `host_legal.rs:11`: `use crpg_sim::{legal_actions, CombatAction, HistoryWorld};`

### `host_nav.rs` (1361 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_nav.rs:23`: `use crpg_core::{EntityId, Fx16_16};`
  - `host_nav.rs:24`: `use crpg_nav::{bake_box, BakeError, NavError, NavMesh, NavRect};`
  - `host_nav.rs:25`: `use crpg_net::codec_v2;`
  - `host_nav.rs:26`: `use crpg_net::protocol::{IntentBody, IntentFrame, NetId, ReceiptStatus, LANE_COMBAT};`
  - `host_nav.rs:27`: `use crpg_net::protocol_v3::PauseRights;`
  - `host_nav.rs:28`: `use crpg_server::capture::{CaptureEntry, HostOp, HostRecord};`
  - `host_nav.rs:29`: `use crpg_server::checkpoint::load_checkpoint;`
  - `host_nav.rs:30`: `use crpg_server::host::{`
  - `host_nav.rs:31`: `    ControlGrant, DeliveryEntry, DisclosureGrants, EntityDisclosure, FactGrants, Host, HostConfig,`
  - `host_nav.rs:32`: `    HostError, NavBinding, PeerHandle, ProtocolSelection, HOST_ROUTE_TAG,`
  - `host_nav.rs:33`: `};`
  - `host_nav.rs:34`: `use crpg_sim::{`
  - `host_nav.rs:35`: `    history_hash, CombatAction, CombatError, EncounterMode, HistoryWorld, MoveError, MoveOutcome,`
  - `host_nav.rs:36`: `    MoveRoute, NavRevision, RouteTag,`
  - `host_nav.rs:37`: `};`
  - `host_nav.rs:38`: `use serde_json::{json, Value};`

### `host_ops.rs` (1136 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_ops.rs:23`: `use crpg_core::{EntityId, Ulid};`
  - `host_ops.rs:24`: `use crpg_net::codec;`
  - `host_ops.rs:25`: `use crpg_net::codec_v2;`
  - `host_ops.rs:26`: `use crpg_net::protocol::{`
  - `host_ops.rs:27`: `    IntentBody, IntentFrame, NetId, ReceiptStatus, RejectionCode, LANE_COMBAT,`
  - `host_ops.rs:28`: `};`
  - `host_ops.rs:29`: `use crpg_server::capture::{`
  - `host_ops.rs:30`: `    CaptureEntry, HostOp, HostRecord, MAX_CAPTURE_PAGE, MAX_CAPTURE_RECORDS,`
  - `host_ops.rs:31`: `};`
  - `host_ops.rs:32`: `use crpg_server::checkpoint::load_checkpoint;`
  - `host_ops.rs:33`: `use crpg_server::host::{`
  - `host_ops.rs:34`: `    AdmissionResult, ControlGrant, DeliveryEntry, DisclosureGrants, EntityDisclosure, Host,`
  - `host_ops.rs:35`: `    HostConfig, HostError, IngestDisposition, PeerHandle, ProtocolSelection, TransferState,`
  - `host_ops.rs:36`: `};`
  - `host_ops.rs:37`: `use crpg_sim::{`
  - `host_ops.rs:38`: `    history_hash, ActionOutcome, CombatAction, CombatError, EncounterMode, HistoryEnvelope,`
  - `host_ops.rs:39`: `    HistoryEvent, HistoryWorld, RT_CLOCK_MAX,`
  - `host_ops.rs:40`: `};`
  - `host_ops.rs:41`: `use serde_json::{json, Value};`

### `host_pages.rs` (1391 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_pages.rs:15`: `use std::fs;`
  - `host_pages.rs:16`: `use std::io::ErrorKind;`
  - `host_pages.rs:17`: `use std::path::{Path, PathBuf};`
  - `host_pages.rs:19`: `use crpg_core::{EntityId, Ulid};`
  - `host_pages.rs:20`: `use crpg_net::codec_v3;`
  - `host_pages.rs:21`: `use crpg_net::protocol::{NetId, ReceiptStatus, LANE_COMBAT};`
  - `host_pages.rs:22`: `use crpg_net::protocol_transfer::{TransferId, TransferUp};`
  - `host_pages.rs:23`: `use crpg_net::protocol_v3::{IntentBody, IntentFrame, PauseRights};`
  - `host_pages.rs:24`: `use crpg_net::transfer_v3;`
  - `host_pages.rs:25`: `use crpg_script::{`
  - `host_pages.rs:26`: `    AdvanceReport, Fault, Interpreter, Limits, PageVocabulary, PlacementFacts, ScriptEvent,`
  - `host_pages.rs:27`: `    SliceCause, SliceOutcome, SliceReport, SubjectIndex,`
  - `host_pages.rs:28`: `};`
  - `host_pages.rs:29`: `use crpg_server::capture::{CaptureEntry, HostOp, HostRecord, MAX_CAPTURE_PAGE};`
  - `host_pages.rs:30`: `use crpg_server::checkpoint::load_checkpoint;`
  - `host_pages.rs:31`: `use crpg_server::host::{`
  - `host_pages.rs:32`: `    AdmissionResult, ControlGrant, DisclosureGrants, EntityDisclosure, FactGrants, Host,`
  - `host_pages.rs:33`: `    HostConfig, HostError, HostSettings, IngestDisposition, PageRun, PageTrigger, PeerHandle,`
  - `host_pages.rs:34`: `    ProtocolSelection, TransferDisposition, MAX_PAGE_RUNS,`
  - `host_pages.rs:35`: `};`
  - `host_pages.rs:36`: `use crpg_server::save::{load_host_file, save_host_file, SaveIdentity};`
  - `host_pages.rs:37`: `use crpg_sim::{CombatAction, HistoryEvent, HistoryWorld};`
  - `host_pages.rs:38`: `use serde_json::{json, Value};`

### `host_pages_contract.rs` (1989 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_pages_contract.rs:17`: `use std::fs;`
  - `host_pages_contract.rs:18`: `use std::io::ErrorKind;`
  - `host_pages_contract.rs:19`: `use std::path::{Path, PathBuf};`
  - `host_pages_contract.rs:21`: `use crpg_core::{EntityId, Ulid};`
  - `host_pages_contract.rs:22`: `use crpg_net::codec_v2;`
  - `host_pages_contract.rs:23`: `use crpg_net::codec_v3;`
  - `host_pages_contract.rs:24`: `use crpg_net::facts_v3::EncounterGrants;`
  - `host_pages_contract.rs:25`: `use crpg_net::pool_v3::{GateMode, ReassemblyPoolV3, ReplicaUpdateV3, TransferLimitsV3};`
  - `host_pages_contract.rs:26`: `use crpg_net::protocol::{IntentBody, IntentFrame, NetId, ReceiptStatus, LANE_COMBAT};`
  - `host_pages_contract.rs:27`: `use crpg_net::protocol_transfer::TransferUp;`
  - `host_pages_contract.rs:28`: `use crpg_net::protocol_v3::PauseRights;`
  - `host_pages_contract.rs:29`: `use crpg_net::transfer_v3;`
  - `host_pages_contract.rs:30`: `use crpg_script::{`
  - `host_pages_contract.rs:31`: `    AdvanceReport as ScriptReport, Fault, Interpreter, Limits, PageVocabulary, PlacementFacts,`
  - `host_pages_contract.rs:32`: `    ScriptEvent, SliceCause, SliceOutcome, SliceReport, SubjectIndex,`
  - `host_pages_contract.rs:33`: `};`
  - `host_pages_contract.rs:34`: `use crpg_server::capture::{CaptureEntry, HostOp, HostRecord};`
  - `host_pages_contract.rs:35`: `use crpg_server::checkpoint::load_checkpoint;`
  - `host_pages_contract.rs:36`: `use crpg_server::host::{`
  - `host_pages_contract.rs:37`: `    ControlGrant, DeliveryEntry, DeliveryKind, DisclosureGrants, EntityDisclosure, EntityFactGrant,`
  - `host_pages_contract.rs:38`: `    FactGrants, Host, HostConfig, HostError, IngestDisposition, PageRun, PageTrigger, PeerHandle,`
  - `host_pages_contract.rs:39`: `    ProtocolSelection, DEFAULT_HOST_GRANTS, MAX_PAGE_RUNS,`
  - `host_pages_contract.rs:40`: `};`
  - `host_pages_contract.rs:41`: `use crpg_server::save::{load_host_file, save_host_file, SaveIdentity};`
  - `host_pages_contract.rs:42`: `use crpg_sim::{CombatAction, HistoryEnvelope, HistoryEvent, HistoryWorld, ScriptContinuation};`
  - `host_pages_contract.rs:43`: `use serde::de::DeserializeOwned;`
  - `host_pages_contract.rs:44`: `use serde_json::{json, Value};`

### `host_pause.rs` (1687 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_pause.rs:23`: `use crpg_core::{EntityId, Ulid};`
  - `host_pause.rs:24`: `use crpg_net::codec_v2;`
  - `host_pause.rs:25`: `use crpg_net::protocol::{IntentBody, IntentFrame, NetId, ReceiptStatus, LANE_COMBAT};`
  - `host_pause.rs:26`: `use crpg_net::protocol_v3::{AutoPauseToggles, AutoPauseTrigger, PauseReason};`
  - `host_pause.rs:27`: `use crpg_server::capture::{`
  - `host_pause.rs:28`: `    CaptureEntry, HostOp, HostRecord, MAX_CAPTURE_PAGE, MAX_CAPTURE_RECORDS,`
  - `host_pause.rs:29`: `};`
  - `host_pause.rs:30`: `use crpg_server::checkpoint::load_checkpoint;`
  - `host_pause.rs:31`: `use crpg_server::host::{`
  - `host_pause.rs:32`: `    AdmissionResult, AdvanceReport, ControlGrant, DeliveryEntry, DisclosureGrants,`
  - `host_pause.rs:33`: `    EntityDisclosure, Host, HostConfig, HostError, HostSettings, IngestDisposition, PeerHandle,`
  - `host_pause.rs:34`: `    ProtocolSelection, TransferState, SINGLE_PLAYER_AUTO_PAUSE_BITS,`
  - `host_pause.rs:35`: `};`
  - `host_pause.rs:36`: `use crpg_sim::{`
  - `host_pause.rs:37`: `    history_hash, CombatAction, EncounterMode, HistoryEnvelope, HistoryEvent, HistoryWorld,`
  - `host_pause.rs:38`: `};`
  - `host_pause.rs:39`: `use serde_json::{json, Value};`

### `host_quic.rs` (2447 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]` `host_quic.rs:21`: `#[path = "support/quic_host_rig.rs"]`
- mod/use lines:
  - `host_quic.rs:22`: `mod rig;`
  - `host_quic.rs:24`: `use std::collections::{BTreeMap, VecDeque};`
  - `host_quic.rs:26`: `use crpg_net::protocol::{ReceiptStatus, RejectionCode};`
  - `host_quic.rs:27`: `use crpg_net_quic::{`
  - `host_quic.rs:28`: `    ClientLimits, CloseCode, CloseMode, CloseReason, ConnectError, ConnectionId, ServerLimits,`
  - `host_quic.rs:29`: `    Welcome,`
  - `host_quic.rs:30`: `};`
  - `host_quic.rs:31`: `use crpg_server::capture::{CapturedRecord, MAX_CAPTURE_PAGE};`
  - `host_quic.rs:32`: `use crpg_server::checkpoint::load_checkpoint;`
  - `host_quic.rs:33`: `use crpg_server::host::{`
  - `host_quic.rs:34`: `    AdmissionResult, ControlGrant, DisclosureGrants, Host, HostError, IngestDisposition,`
  - `host_quic.rs:35`: `    PeerHandle, ProtocolSelection, PumpSummary,`
  - `host_quic.rs:36`: `};`
  - `host_quic.rs:37`: `use crpg_server::quic::{`
  - `host_quic.rs:38`: `    Fence, FenceCause, GrantChange, HelloOutcome, HostCall, InvitationId, QuicHost, QuicHostError,`
  - `host_quic.rs:39`: `    QuicPumpReport, INVITATION_CREDENTIAL_BYTES, MAX_DRAIN_PER_CONNECTION, MAX_INVITATIONS,`
  - `host_quic.rs:40`: `    STALL_TIMEOUT_MS,`
  - `host_quic.rs:41`: `};`
  - `host_quic.rs:42`: `use crpg_sim::{history_hash, CombatAction, HistoryWorld};`
  - `host_quic.rs:43`: `use rig::*;`

### `host_quic_move.rs` (2907 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]` `host_quic_move.rs:18`: `#[path = "support/quic_host_rig.rs"]`
- mod/use lines:
  - `host_quic_move.rs:19`: `mod rig;`
  - `host_quic_move.rs:21`: `use std::collections::BTreeMap;`
  - `host_quic_move.rs:22`: `use std::time::{Duration, Instant};`
  - `host_quic_move.rs:24`: `use crpg_core::{EntityId, Fx16_16, Ulid};`
  - `host_quic_move.rs:25`: `use crpg_nav::{bake_box, NavMesh, NavRect};`
  - `host_quic_move.rs:26`: `use crpg_net::codec_v4;`
  - `host_quic_move.rs:27`: `use crpg_net::facts_v3::EncounterGrants;`
  - `host_quic_move.rs:28`: `use crpg_net::movement_v4::{`
  - `host_quic_move.rs:29`: `    decode_down, encode_down, encode_intent, MoveBody, MoveDown, MoveIntent, MoveOutcome,`
  - `host_quic_move.rs:30`: `    MoveReceipt,`
  - `host_quic_move.rs:31`: `};`
  - `host_quic_move.rs:32`: `use crpg_net::outbox_v4::MoveOutbox;`
  - `host_quic_move.rs:33`: `use crpg_net::protocol::{NetId, LANE_COMBAT};`
  - `host_quic_move.rs:34`: `use crpg_net::protocol_v3::{PauseRights, RejectionCode as CodeV3};`
  - `host_quic_move.rs:35`: `use crpg_net::protocol_v4::{IntentBody, IntentFrame, Point};`
  - `host_quic_move.rs:36`: `use crpg_net_quic::{`
  - `host_quic_move.rs:37`: `    Channel, ClientLimits, CloseCode, CloseMode, CloseReason, ConnectError, ConnectionId,`
  - `host_quic_move.rs:38`: `    Credential, Framing, QuicClient, QuicServer, ServerConfig, ServerLimits, Welcome,`
  - `host_quic_move.rs:39`: `    MOVEMENT_WIRE_VERSION,`
  - `host_quic_move.rs:40`: `};`
  - `host_quic_move.rs:41`: `use crpg_server::host::{`
  - `host_quic_move.rs:42`: `    ControlGrant, DeliveryKind, DisclosureGrants, EntityDisclosure, EntityFactGrant, FactGrants,`
  - `host_quic_move.rs:43`: `    Host, HostError, IngestDisposition, MoveAdmission, PeerHandle, DEFAULT_HOST_GRANTS,`
  - `host_quic_move.rs:44`: `    MAX_CONTROLLED_PER_PEER,`
  - `host_quic_move.rs:45`: `};`
  - `host_quic_move.rs:46`: `use crpg_server::quic::{`
  - `host_quic_move.rs:47`: `    Fence, FenceCause, GrantChange, HelloDecision, HelloOutcome, HostCall, Invitation,`
  - `host_quic_move.rs:48`: `    InvitationId, Lane1Call, Lane1Trace, QuicHost, QuicHostError, QuicPumpReport, V4Invitation,`
  - `host_quic_move.rs:49`: `    MAX_DRAIN_PER_CONNECTION, MAX_INVITATIONS,`
  - `host_quic_move.rs:50`: `};`
  - `host_quic_move.rs:51`: `use crpg_sim::HistoryWorld;`
  - `host_quic_move.rs:52`: `use serde_json::{json, Value};`
  - `host_quic_move.rs:54`: `use rig::*;`

### `host_quic_move_resume.rs` (1352 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]` `host_quic_move_resume.rs:14`: `#[path = "support/quic_host_rig.rs"]`
- mod/use lines:
  - `host_quic_move_resume.rs:15`: `mod rig;`
  - `host_quic_move_resume.rs:17`: `use std::net::SocketAddr;`
  - `host_quic_move_resume.rs:18`: `use std::time::{Duration, Instant};`
  - `host_quic_move_resume.rs:20`: `use crpg_core::{EntityId, Fx16_16, Ulid};`
  - `host_quic_move_resume.rs:21`: `use crpg_nav::{bake_box, NavMesh, NavRect};`
  - `host_quic_move_resume.rs:22`: `use crpg_net::codec_resume;`
  - `host_quic_move_resume.rs:23`: `use crpg_net::facts_v3::EncounterGrants;`
  - `host_quic_move_resume.rs:24`: `use crpg_net::movement_v4::{`
  - `host_quic_move_resume.rs:25`: `    encode_down, encode_intent, MoveBody, MoveDown, MoveIntent, MoveOutcome, MoveReceipt,`
  - `host_quic_move_resume.rs:26`: `};`
  - `host_quic_move_resume.rs:27`: `use crpg_net::protocol::NetId;`
  - `host_quic_move_resume.rs:28`: `use crpg_net::protocol_resume::{ConnectionFence, LaneClaim, ResumeProof, ResumeRequest};`
  - `host_quic_move_resume.rs:29`: `use crpg_net::protocol_transfer::{TransferDown, TransferUp};`
  - `host_quic_move_resume.rs:30`: `use crpg_net::protocol_v3::{PauseRights, RejectionCode as CodeV3};`
  - `host_quic_move_resume.rs:31`: `use crpg_net::transfer_v3;`
  - `host_quic_move_resume.rs:32`: `use crpg_net_quic::{`
  - `host_quic_move_resume.rs:33`: `    Channel, ClientLimits, CloseReason, ConnectError, ConnectionId, Credential, QuicClient,`
  - `host_quic_move_resume.rs:34`: `    QuicServer, ServerConfig, ServerLimits, Welcome, MOVEMENT_WIRE_VERSION,`
  - `host_quic_move_resume.rs:35`: `};`
  - `host_quic_move_resume.rs:36`: `use crpg_server::host::{`
  - `host_quic_move_resume.rs:37`: `    ControlGrant, DisclosureGrants, EntityDisclosure, EntityFactGrant, FactGrants, Host,`
  - `host_quic_move_resume.rs:38`: `    MoveAdmission, PeerHandle, TransferDisposition, DEFAULT_HOST_GRANTS,`
  - `host_quic_move_resume.rs:39`: `};`
  - `host_quic_move_resume.rs:40`: `use crpg_server::quic::{`
  - `host_quic_move_resume.rs:41`: `    Fence, FenceCause, HelloDecision, HelloOutcome, HostCall, InvitationId, Lane1Call, Lane1Trace,`
  - `host_quic_move_resume.rs:42`: `    QuicHost, QuicPumpReport, Rejection, ResumeOutcome, ResumeReport, V4Invitation,`
  - `host_quic_move_resume.rs:43`: `};`
  - `host_quic_move_resume.rs:44`: `use crpg_sim::HistoryWorld;`
  - `host_quic_move_resume.rs:45`: `use serde_json::{json, Value};`
  - `host_quic_move_resume.rs:47`: `use rig::*;`

### `host_quic_resume.rs` (1398 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]` `host_quic_resume.rs:14`: `#[path = "support/quic_host_rig.rs"]`
- mod/use lines:
  - `host_quic_resume.rs:15`: `mod rig;`
  - `host_quic_resume.rs:17`: `use std::collections::BTreeMap;`
  - `host_quic_resume.rs:18`: `use std::net::SocketAddr;`
  - `host_quic_resume.rs:19`: `use std::time::Duration;`
  - `host_quic_resume.rs:21`: `use crpg_net::codec_resume;`
  - `host_quic_resume.rs:22`: `use crpg_net::protocol::{self, ReceiptStatus};`
  - `host_quic_resume.rs:23`: `use crpg_net::protocol_resume::{`
  - `host_quic_resume.rs:24`: `    ConnectionFence, LaneClaim, ResumeProof, ResumeRejection, ResumeRequest,`
  - `host_quic_resume.rs:25`: `};`
  - `host_quic_resume.rs:26`: `use crpg_net::protocol_transfer::TransferDown;`
  - `host_quic_resume.rs:27`: `use crpg_net::protocol_v2::DeltaOp;`
  - `host_quic_resume.rs:28`: `use crpg_net_quic::{`
  - `host_quic_resume.rs:29`: `    Channel, ClientLimits, CloseReason, ConnectError, ConnectionId, Framing, Hello, QuicClient,`
  - `host_quic_resume.rs:30`: `    QuicServer, ServerConfig, ServerLimits, Welcome,`
  - `host_quic_resume.rs:31`: `};`
  - `host_quic_resume.rs:32`: `use crpg_server::host::{PeerHandle, ResumeAnswer};`
  - `host_quic_resume.rs:33`: `use crpg_server::quic::{`
  - `host_quic_resume.rs:34`: `    Fence, FenceCause, GrantChange, HelloOutcome, HostCall, InvitationId, QuicHost, QuicHostError,`
  - `host_quic_resume.rs:35`: `    ResumeOutcome, ResumeReport,`
  - `host_quic_resume.rs:36`: `};`
  - `host_quic_resume.rs:37`: `use rig::*;`

### `host_quic_transfer.rs` (1907 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]` `host_quic_transfer.rs:15`: `#[path = "support/quic_host_rig.rs"]`
- mod/use lines:
  - `host_quic_transfer.rs:16`: `mod rig;`
  - `host_quic_transfer.rs:18`: `use std::collections::BTreeMap;`
  - `host_quic_transfer.rs:19`: `use std::time::Duration;`
  - `host_quic_transfer.rs:21`: `use crpg_core::Ulid;`
  - `host_quic_transfer.rs:22`: `use crpg_net::codec;`
  - `host_quic_transfer.rs:23`: `use crpg_net::codec_transfer;`
  - `host_quic_transfer.rs:24`: `use crpg_net::codec_v2;`
  - `host_quic_transfer.rs:25`: `use crpg_net::protocol::{self, NetId, ReceiptStatus, RejectionCode};`
  - `host_quic_transfer.rs:26`: `use crpg_net::protocol_transfer::{`
  - `host_quic_transfer.rs:27`: `    BeginTransfer, CancelReason, HealthFact, ResyncReason, SnapshotBody, SnapshotEntity,`
  - `host_quic_transfer.rs:28`: `    TransferDown, TransferId, TransferUp, TurnFact,`
  - `host_quic_transfer.rs:29`: `};`
  - `host_quic_transfer.rs:30`: `use crpg_net::protocol_v2::{self, DeltaOp};`
  - `host_quic_transfer.rs:31`: `use crpg_net::reassembly::{`
  - `host_quic_transfer.rs:32`: `    DeltaWire, GateMode, GatedDelta, ReassemblyPool, ReceiverId, ReplicaUpdate, TransferLimits,`
  - `host_quic_transfer.rs:33`: `};`
  - `host_quic_transfer.rs:34`: `use crpg_net_quic::{`
  - `host_quic_transfer.rs:35`: `    Channel, ClientLimits, CloseCode, CloseMode, CloseReason, ConnectError, ConnectionId, Framing,`
  - `host_quic_transfer.rs:36`: `    Hello, QuicClient, QuicServer, ServerConfig, ServerLimits,`
  - `host_quic_transfer.rs:37`: `};`
  - `host_quic_transfer.rs:38`: `use crpg_server::host::{`
  - `host_quic_transfer.rs:39`: `    AdmissionResult, ControlGrant, DisclosureGrants, GrantUpdate, PeerHandle, ProtocolSelection,`
  - `host_quic_transfer.rs:40`: `    PumpSummary, TransferDisposition, TransferState,`
  - `host_quic_transfer.rs:41`: `};`
  - `host_quic_transfer.rs:42`: `use crpg_server::quic::{`
  - `host_quic_transfer.rs:43`: `    FenceCause, GrantChange, HelloOutcome, HostCall, InvitationId, QuicHost, QuicPumpReport,`
  - `host_quic_transfer.rs:44`: `};`
  - `host_quic_transfer.rs:45`: `use rig::*;`

### `host_rate_policy.rs` (257 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_rate_policy.rs:11`: `use crpg_core::{EntityId, Ulid};`
  - `host_rate_policy.rs:12`: `use crpg_net::protocol::{ReceiptStatus, RejectionCode};`
  - `host_rate_policy.rs:13`: `use crpg_server::host::{`
  - `host_rate_policy.rs:14`: `    ControlGrant, DisclosureGrants, EntityDisclosure, Host, HostConfig, IngestDisposition,`
  - `host_rate_policy.rs:15`: `    PeerHandle, ProtocolSelection,`
  - `host_rate_policy.rs:16`: `};`
  - `host_rate_policy.rs:17`: `use serde_json::json;`

### `host_reconnect.rs` (1927 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_reconnect.rs:8`: `use crpg_core::{EntityId, Ulid};`
  - `host_reconnect.rs:9`: `use crpg_net::codec;`
  - `host_reconnect.rs:10`: `use crpg_net::codec_transfer;`
  - `host_reconnect.rs:11`: `use crpg_net::codec_v2;`
  - `host_reconnect.rs:12`: `use crpg_net::protocol::{`
  - `host_reconnect.rs:13`: `    self, IntentBody, IntentFrame, NetId, ReceiptStatus, RejectionCode, LANE_COMBAT,`
  - `host_reconnect.rs:14`: `};`
  - `host_reconnect.rs:15`: `use crpg_net::protocol_resume::{`
  - `host_reconnect.rs:16`: `    ConnectionFence, LaneClaim, LaneProgress, ResumeAccepted, ResumeProof, ResumeRejected,`
  - `host_reconnect.rs:17`: `    ResumeRejection, ResumeRequest,`
  - `host_reconnect.rs:18`: `};`
  - `host_reconnect.rs:19`: `use crpg_net::protocol_transfer::{`
  - `host_reconnect.rs:20`: `    BeginTransfer, CancelReason, ResyncReason, TransferDown, TransferId, TransferUp,`
  - `host_reconnect.rs:21`: `};`
  - `host_reconnect.rs:22`: `use crpg_net::protocol_v2::{self, DeltaOp};`
  - `host_reconnect.rs:23`: `use crpg_server::checkpoint::load_checkpoint;`
  - `host_reconnect.rs:24`: `use crpg_server::host::{`
  - `host_reconnect.rs:25`: `    ControlGrant, DisclosureGrants, EntityDisclosure, GrantUpdate, Host, HostConfig, HostError,`
  - `host_reconnect.rs:26`: `    IngestDisposition, PeerHandle, ProtocolSelection, ResumeAnswer, TransferState,`
  - `host_reconnect.rs:27`: `    POLICY_RECONNECT_GRACE_MS,`
  - `host_reconnect.rs:28`: `};`
  - `host_reconnect.rs:29`: `use crpg_sim::HistoryWorld;`
  - `host_reconnect.rs:30`: `use serde_json::json;`
  - `host_reconnect.rs:482`: `use crpg_net::facts_v3::EncounterGrants;`
  - `host_reconnect.rs:483`: `use crpg_net::pool_v3::{`
  - `host_reconnect.rs:484`: `    GateMode, ReassemblyPoolV3, ReceiverIdV3, ReplicaUpdateV3, TransferLimitsV3,`
  - `host_reconnect.rs:485`: `};`
  - `host_reconnect.rs:486`: `use crpg_net::protocol_v3::SessionEpoch as SessionEpochV3;`
  - `host_reconnect.rs:487`: `use crpg_net::protocol_v3::{DeltaFrame as DeltaFrameV3, PauseRights};`
  - `host_reconnect.rs:488`: `use crpg_net::replica_v3::ReplicaWorldV3;`
  - `host_reconnect.rs:489`: `use crpg_net::transfer_v3;`
  - `host_reconnect.rs:490`: `use crpg_server::host::{EntityFactGrant, FactGrants, DEFAULT_HOST_GRANTS};`

### `host_reconnect_contract.rs` (603 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_reconnect_contract.rs:14`: `use crpg_core::{EntityId, Ulid};`
  - `host_reconnect_contract.rs:15`: `use crpg_net::codec_transfer;`
  - `host_reconnect_contract.rs:16`: `use crpg_net::codec_v2;`
  - `host_reconnect_contract.rs:17`: `use crpg_net::protocol::{IntentBody, IntentFrame, NetId, ReceiptStatus, LANE_COMBAT};`
  - `host_reconnect_contract.rs:18`: `use crpg_net::protocol_resume::{`
  - `host_reconnect_contract.rs:19`: `    ConnectionFence, LaneClaim, LaneProgress, ResumeAccepted, ResumeProof, ResumeRejected,`
  - `host_reconnect_contract.rs:20`: `    ResumeRejection, ResumeRequest,`
  - `host_reconnect_contract.rs:21`: `};`
  - `host_reconnect_contract.rs:22`: `use crpg_net::protocol_transfer::{BeginTransfer, CancelReason, TransferDown, TransferId};`
  - `host_reconnect_contract.rs:23`: `use crpg_server::host::{`
  - `host_reconnect_contract.rs:24`: `    ControlGrant, DeliveryEntry, DeliveryKind, DisclosureGrants, EntityDisclosure, Host,`
  - `host_reconnect_contract.rs:25`: `    HostConfig, HostError, IngestDisposition, PeerHandle, ProtocolSelection, ResumeAnswer,`
  - `host_reconnect_contract.rs:26`: `    TransferState,`
  - `host_reconnect_contract.rs:27`: `};`
  - `host_reconnect_contract.rs:28`: `use crpg_sim::HistoryWorld;`
  - `host_reconnect_contract.rs:29`: `use serde_json::json;`

### `host_reconnect_v4.rs` (1085 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_reconnect_v4.rs:13`: `use crpg_core::{EntityId, Fx16_16, Ulid};`
  - `host_reconnect_v4.rs:14`: `use crpg_nav::{bake_box, NavMesh, NavRect};`
  - `host_reconnect_v4.rs:15`: `use crpg_net::facts_v3::EncounterGrants;`
  - `host_reconnect_v4.rs:16`: `use crpg_net::movement_v4::{`
  - `host_reconnect_v4.rs:17`: `    decode_down, encode_down, encode_intent, MoveBody, MoveDown, MoveIntent,`
  - `host_reconnect_v4.rs:18`: `    MoveOutcome as MoveVerdict, MoveReceipt, MoveSample,`
  - `host_reconnect_v4.rs:19`: `};`
  - `host_reconnect_v4.rs:20`: `use crpg_net::outbox_v4::MoveOutbox;`
  - `host_reconnect_v4.rs:21`: `use crpg_net::pool_v4::{`
  - `host_reconnect_v4.rs:22`: `    GateMode, ReassemblyPoolV4, ReceiverIdV4, ReplicaUpdateV4, TransferLimitsV3,`
  - `host_reconnect_v4.rs:23`: `};`
  - `host_reconnect_v4.rs:24`: `use crpg_net::protocol::NetId;`
  - `host_reconnect_v4.rs:25`: `use crpg_net::protocol_resume::{`
  - `host_reconnect_v4.rs:26`: `    ConnectionFence, LaneClaim, LaneProgress, ResumeAccepted, ResumeProof, ResumeRejected,`
  - `host_reconnect_v4.rs:27`: `    ResumeRejection, ResumeRequest,`
  - `host_reconnect_v4.rs:28`: `};`
  - `host_reconnect_v4.rs:29`: `use crpg_net::protocol_transfer::{TransferId, TransferUp};`
  - `host_reconnect_v4.rs:30`: `use crpg_net::protocol_v3::{PauseRights, RejectionCode as CodeV3};`
  - `host_reconnect_v4.rs:31`: `use crpg_net::protocol_v4::Point;`
  - `host_reconnect_v4.rs:32`: `use crpg_net::protocol_v4::SessionEpoch;`
  - `host_reconnect_v4.rs:33`: `use crpg_net::replica_v4::ReplicaWorldV4;`
  - `host_reconnect_v4.rs:34`: `use crpg_net::transfer_v3;`
  - `host_reconnect_v4.rs:35`: `use crpg_server::host::{`
  - `host_reconnect_v4.rs:36`: `    AdvanceReport, ControlGrant, DisclosureGrants, EntityDisclosure, EntityFactGrant, FactGrants,`
  - `host_reconnect_v4.rs:37`: `    Host, HostConfig, HostError, MoveAdmission, PeerHandle, ProtocolSelection, ResumeAnswer,`
  - `host_reconnect_v4.rs:38`: `    TransferDisposition, DEFAULT_HOST_GRANTS,`
  - `host_reconnect_v4.rs:39`: `};`
  - `host_reconnect_v4.rs:40`: `use crpg_sim::{HistoryWorld, NavRevision};`
  - `host_reconnect_v4.rs:41`: `use serde_json::{json, Value};`

### `host_records.rs` (1204 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_records.rs:16`: `use crpg_core::{EntityId, Ulid};`
  - `host_records.rs:17`: `use crpg_net::codec_v2;`
  - `host_records.rs:18`: `use crpg_net::protocol::{self, IntentBody, IntentFrame, NetId, ReceiptStatus, LANE_COMBAT};`
  - `host_records.rs:19`: `use crpg_net::protocol_v2::{self, DeltaOp};`
  - `host_records.rs:20`: `use crpg_server::capture::{`
  - `host_records.rs:21`: `    CaptureEntry, CapturedRecord, HostOp, HostRecord, MAX_CAPTURE_PAGE, MAX_CAPTURE_RECORDS,`
  - `host_records.rs:22`: `    MAX_CAPTURE_RECORD_BYTES, MAX_NEW_EVENTS_PER_COMMAND, MAX_NEW_EVENTS_PER_COMMAND_RT,`
  - `host_records.rs:23`: `};`
  - `host_records.rs:24`: `use crpg_server::checkpoint::{`
  - `host_records.rs:25`: `    load_checkpoint, CheckpointError, CHECKPOINT_VERSION, CHECKPOINT_VERSION_HOST_RECORDS,`
  - `host_records.rs:26`: `};`
  - `host_records.rs:27`: `use crpg_server::host::{`
  - `host_records.rs:28`: `    AdmissionResult, ControlGrant, DisclosureGrants, EntityDisclosure, Host, HostConfig, HostError,`
  - `host_records.rs:29`: `    IngestDisposition, PeerHandle, ProtocolSelection,`
  - `host_records.rs:30`: `};`
  - `host_records.rs:31`: `use crpg_sim::{`
  - `host_records.rs:32`: `    history_hash, CombatAction, EncounterMode, HistoryEnvelope, HistoryEvent, HistoryWorld,`
  - `host_records.rs:33`: `};`
  - `host_records.rs:34`: `use serde::Serialize;`
  - `host_records.rs:35`: `use serde_json::{json, Value};`

### `host_records_contract.rs` (2114 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_records_contract.rs:17`: `use crpg_core::{EntityId, Ulid};`
  - `host_records_contract.rs:18`: `use crpg_net::codec;`
  - `host_records_contract.rs:19`: `use crpg_net::codec_v2;`
  - `host_records_contract.rs:20`: `use crpg_net::protocol::{self, NetId, ReceiptStatus, LANE_COMBAT};`
  - `host_records_contract.rs:21`: `use crpg_net::protocol_v2::DeltaOp;`
  - `host_records_contract.rs:22`: `use crpg_server::capture::{`
  - `host_records_contract.rs:23`: `    CaptureEntry, CapturedRecord, HostOp, HostRecord, MAX_CAPTURE_BYTES, MAX_CAPTURE_PAGE,`
  - `host_records_contract.rs:24`: `    MAX_CAPTURE_RECORDS, MAX_CAPTURE_RECORD_BYTES, MAX_HOST_RECORD_BYTES, MAX_HOST_RECORD_EVENTS,`
  - `host_records_contract.rs:25`: `    MAX_NEW_EVENTS_PER_COMMAND, MAX_NEW_EVENTS_PER_COMMAND_RT,`
  - `host_records_contract.rs:26`: `};`
  - `host_records_contract.rs:27`: `use crpg_server::checkpoint::{`
  - `host_records_contract.rs:28`: `    load_checkpoint, CheckpointError, CHECKPOINT_VERSION, CHECKPOINT_VERSION_HOST_RECORDS,`
  - `host_records_contract.rs:29`: `};`
  - `host_records_contract.rs:30`: `use crpg_server::host::{`
  - `host_records_contract.rs:31`: `    ControlGrant, DisclosureGrants, EntityDisclosure, Host, HostConfig, HostError,`
  - `host_records_contract.rs:32`: `    IngestDisposition, PeerHandle, ProtocolSelection,`
  - `host_records_contract.rs:33`: `};`
  - `host_records_contract.rs:34`: `use crpg_sim::{`
  - `host_records_contract.rs:35`: `    history_hash, CombatAction, EncounterMode, HistoryEnvelope, HistoryEvent, HistoryWorld,`
  - `host_records_contract.rs:36`: `};`
  - `host_records_contract.rs:37`: `use serde_json::{json, Value};`

### `host_rt_fight.rs` (1039 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_rt_fight.rs:12`: `use crpg_ai::{Decision, SideId, Sides};`
  - `host_rt_fight.rs:13`: `use crpg_core::{EntityId, Fx16_16, Ulid};`
  - `host_rt_fight.rs:14`: `use crpg_nav::{bake_box, NavMesh, NavRect};`
  - `host_rt_fight.rs:15`: `use crpg_net::protocol::{IntentBody, NetId};`
  - `host_rt_fight.rs:16`: `use crpg_net::protocol_v3::{PauseReason, PauseRights};`
  - `host_rt_fight.rs:17`: `use crpg_server::host::{`
  - `host_rt_fight.rs:18`: `    AdvanceReport, AiReport, AiStep, ControlGrant, DisclosureGrants, EntityDisclosure, FactGrants,`
  - `host_rt_fight.rs:19`: `    Host, HostConfig, HostError, HostSettings, LegalIntent, PeerHandle, ProtocolSelection,`
  - `host_rt_fight.rs:20`: `    MVP_AI_BUDGET,`
  - `host_rt_fight.rs:21`: `};`
  - `host_rt_fight.rs:22`: `use crpg_sim::{`
  - `host_rt_fight.rs:23`: `    history_hash, CombatAction, EncounterMode, HistoryWorld, MoveRoute, NavRevision, RouteTag,`
  - `host_rt_fight.rs:24`: `    RT_CLOCK_MAX,`
  - `host_rt_fight.rs:25`: `};`
  - `host_rt_fight.rs:26`: `use serde_json::{json, Value};`

### `host_save.rs` (1395 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_save.rs:29`: `use std::fs;`
  - `host_save.rs:30`: `use std::io::ErrorKind;`
  - `host_save.rs:31`: `use std::path::{Path, PathBuf};`
  - `host_save.rs:33`: `use crpg_core::{EntityId, Ulid};`
  - `host_save.rs:34`: `use crpg_net::codec;`
  - `host_save.rs:35`: `use crpg_net::codec_v2;`
  - `host_save.rs:36`: `use crpg_net::protocol::{`
  - `host_save.rs:37`: `    self, IntentBody, IntentFrame, NetId, ReceiptStatus, RejectionCode, LANE_COMBAT,`
  - `host_save.rs:38`: `};`
  - `host_save.rs:39`: `use crpg_net::protocol_v2::DeltaOp;`
  - `host_save.rs:40`: `use crpg_persist::{`
  - `host_save.rs:41`: `    encode_envelope, load_file, save_file, EnvelopeError, FileError, FileOp, PayloadKind,`
  - `host_save.rs:42`: `    MAX_ENVELOPE_BYTES, MAX_PAYLOAD_BYTES, TEMP_SUFFIX,`
  - `host_save.rs:43`: `};`
  - `host_save.rs:44`: `use crpg_server::capture::CapturedRecord;`
  - `host_save.rs:45`: `use crpg_server::checkpoint::CheckpointError;`
  - `host_save.rs:46`: `use crpg_server::host::{`
  - `host_save.rs:47`: `    ControlGrant, DisclosureGrants, EntityDisclosure, Host, HostConfig, IngestDisposition,`
  - `host_save.rs:48`: `    PeerHandle, ProtocolSelection,`
  - `host_save.rs:49`: `};`
  - `host_save.rs:50`: `use crpg_server::save::{`
  - `host_save.rs:51`: `    decode_host_save, encode_host_save, load_host_file, save_host_file, LoadedSave, SaveError,`
  - `host_save.rs:52`: `    SaveIdentity, ENGINE_VERSION, HOST_SAVE_FIXED_BYTES, HOST_SAVE_KIND, HOST_SAVE_VERSION,`
  - `host_save.rs:53`: `    MAX_HOST_SAVE_HEADER_BYTES, MAX_VERSION_TEXT_BYTES,`
  - `host_save.rs:54`: `};`
  - `host_save.rs:55`: `use crpg_sim::{history_hash, CombatAction, HistoryWorld};`
  - `host_save.rs:56`: `use serde_json::json;`

### `host_script_state.rs` (343 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_script_state.rs:15`: `use std::fs;`
  - `host_script_state.rs:16`: `use std::io::ErrorKind;`
  - `host_script_state.rs:17`: `use std::path::{Path, PathBuf};`
  - `host_script_state.rs:19`: `use crpg_core::{EntityId, Ulid};`
  - `host_script_state.rs:20`: `use crpg_script::{Interpreter, Limits, PageVocabulary, SubjectIndex};`
  - `host_script_state.rs:21`: `use crpg_server::host::{Host, HostConfig, ProtocolSelection};`
  - `host_script_state.rs:22`: `use crpg_server::save::{load_host_file, save_host_file, SaveIdentity};`
  - `host_script_state.rs:23`: `use crpg_sim::{EntityMeta, HistoryWorld, OpenDialogue, ScriptContinuation};`

### `host_transfer.rs` (2331 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_transfer.rs:14`: `use std::collections::BTreeMap;`
  - `host_transfer.rs:16`: `use crpg_core::{EntityId, Ulid};`
  - `host_transfer.rs:17`: `use crpg_net::codec;`
  - `host_transfer.rs:18`: `use crpg_net::codec_transfer;`
  - `host_transfer.rs:19`: `use crpg_net::codec_v2;`
  - `host_transfer.rs:20`: `use crpg_net::protocol::{`
  - `host_transfer.rs:21`: `    self, IntentBody, IntentFrame, NetId, ReceiptStatus, RejectionCode, LANE_COMBAT,`
  - `host_transfer.rs:22`: `    MAX_INTENT_FRAME_BYTES,`
  - `host_transfer.rs:23`: `};`
  - `host_transfer.rs:24`: `use crpg_net::protocol_transfer::{`
  - `host_transfer.rs:25`: `    BeginTransfer, CancelReason, HealthFact, ResyncReason, SnapshotBody, SnapshotEntity,`
  - `host_transfer.rs:26`: `    TransferDown, TransferId, TransferUp, TurnFact,`
  - `host_transfer.rs:27`: `};`
  - `host_transfer.rs:28`: `use crpg_net::protocol_v2::{self, DeltaOp};`
  - `host_transfer.rs:29`: `use crpg_net::reassembly::{`
  - `host_transfer.rs:30`: `    DeltaOutcome, DeltaWire, GateMode, GatedDelta, ReassemblyPool, ReceiverId, ReplicaUpdate,`
  - `host_transfer.rs:31`: `    TransferError, TransferLimits, TransferOutcome,`
  - `host_transfer.rs:32`: `};`
  - `host_transfer.rs:33`: `use crpg_server::host::{`
  - `host_transfer.rs:34`: `    AdmissionResult, ControlGrant, DeliveryEntry, DeliveryKind, DisclosureGrants, EntityDisclosure,`
  - `host_transfer.rs:35`: `    GrantUpdate, Host, HostConfig, HostError, IngestDisposition, PeerHandle, ProtocolSelection,`
  - `host_transfer.rs:36`: `    PumpSummary, TransferDisposition, TransferRefusal, TransferState, MAX_CONTROLLED_PER_PEER,`
  - `host_transfer.rs:37`: `    MAX_PEERS,`
  - `host_transfer.rs:38`: `};`
  - `host_transfer.rs:39`: `use crpg_sim::HistoryWorld;`
  - `host_transfer.rs:40`: `use serde_json::json;`

### `host_v3_publish.rs` (2331 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_v3_publish.rs:21`: `use crpg_core::{EntityId, Ulid};`
  - `host_v3_publish.rs:22`: `use crpg_net::codec_v2;`
  - `host_v3_publish.rs:23`: `use crpg_net::codec_v3;`
  - `host_v3_publish.rs:24`: `use crpg_net::facts_v3::{EncounterGrants, HostGrants};`
  - `host_v3_publish.rs:25`: `use crpg_net::pool_v3::{`
  - `host_v3_publish.rs:26`: `    DeltaOutcome, GateMode, ReassemblyPoolV3, ReceiverIdV3, ReplicaUpdateV3, TransferLimitsV3,`
  - `host_v3_publish.rs:27`: `    TransferOutcome,`
  - `host_v3_publish.rs:28`: `};`
  - `host_v3_publish.rs:29`: `use crpg_net::protocol::{`
  - `host_v3_publish.rs:30`: `    DeltaOp as OpV1, ReceiptStatus as StatusV1, RejectionCode as CodeV1, LANE_COMBAT,`
  - `host_v3_publish.rs:31`: `};`
  - `host_v3_publish.rs:32`: `use crpg_net::protocol_transfer::{TransferDown, TransferId, TransferUp, TurnFact};`
  - `host_v3_publish.rs:33`: `use crpg_net::protocol_v2::DeltaOp as OpV2;`
  - `host_v3_publish.rs:34`: `use crpg_net::protocol_v3::{`
  - `host_v3_publish.rs:35`: `    AutoPauseToggles, AutoPauseTrigger, ClockFact, DeltaFrame, DeltaOp, EncounterFacts,`
  - `host_v3_publish.rs:36`: `    EncounterMode as NetMode, FactSet, HostFacts, IntentBody, IntentFrame, NetId, OrderFact,`
  - `host_v3_publish.rs:37`: `    PauseReason, PauseRights, PoolFact, ReceiptStatus, RejectionCode, SessionEpoch, StatFact,`
  - `host_v3_publish.rs:38`: `    StatValue, TimelineEntry,`
  - `host_v3_publish.rs:39`: `};`
  - `host_v3_publish.rs:40`: `use crpg_net::replica_v3::{PauseState, ReplicaWorldV3};`
  - `host_v3_publish.rs:41`: `use crpg_net::transfer_v3;`
  - `host_v3_publish.rs:42`: `use crpg_server::capture::{CaptureEntry, CapturedHealth, CapturedTurn, CapturedView};`
  - `host_v3_publish.rs:43`: `use crpg_server::host::{`
  - `host_v3_publish.rs:44`: `    AdmissionResult, ControlGrant, DeliveryEntry, DeliveryKind, DisclosureGrants, EntityDisclosure,`
  - `host_v3_publish.rs:45`: `    EntityFactGrant, FactGrants, GrantUpdate, Host, HostConfig, HostError, HostSettings,`
  - `host_v3_publish.rs:46`: `    IngestDisposition, PeerHandle, ProtocolSelection, TransferDisposition, TransferState,`
  - `host_v3_publish.rs:47`: `    DEFAULT_HOST_GRANTS,`
  - `host_v3_publish.rs:48`: `};`
  - `host_v3_publish.rs:49`: `use crpg_sim::{history_hash, CombatAction, CombatError, EncounterMode, HistoryWorld};`
  - `host_v3_publish.rs:50`: `use serde_json::{json, Value};`

### `host_v3_session.rs` (1870 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_v3_session.rs:23`: `use crpg_core::{EntityId, Ulid};`
  - `host_v3_session.rs:24`: `use crpg_net::codec_transfer;`
  - `host_v3_session.rs:25`: `use crpg_net::codec_v2;`
  - `host_v3_session.rs:26`: `use crpg_net::facts_v3::{EncounterGrants, HostGrants};`
  - `host_v3_session.rs:27`: `use crpg_net::pool_v3::{`
  - `host_v3_session.rs:28`: `    DeltaOutcome, GateMode, ReassemblyPoolV3, ReceiverIdV3, ReplicaUpdateV3, TransferLimitsV3,`
  - `host_v3_session.rs:29`: `    TransferOutcome,`
  - `host_v3_session.rs:30`: `};`
  - `host_v3_session.rs:31`: `use crpg_net::protocol::{IntentBody, IntentFrame, NetId, LANE_COMBAT};`
  - `host_v3_session.rs:32`: `use crpg_net::protocol_transfer::{`
  - `host_v3_session.rs:33`: `    CancelReason, HealthFact, ResyncReason, TransferDown, TransferId, TransferUp, TurnFact,`
  - `host_v3_session.rs:34`: `};`
  - `host_v3_session.rs:35`: `use crpg_net::protocol_v3::{`
  - `host_v3_session.rs:36`: `    AutoPauseToggles, DeltaFrame, DeltaOp, EncounterFacts, EncounterMode as NetMode, FactSet,`
  - `host_v3_session.rs:37`: `    HostFacts, OrderFact, PauseRights, PoolFact, SessionEpoch, StatFact, StatValue, TimelineEntry,`
  - `host_v3_session.rs:38`: `};`
  - `host_v3_session.rs:39`: `use crpg_net::replica_v3::{PauseState, ReplicaEntityV3, ReplicaWorldV3};`
  - `host_v3_session.rs:40`: `use crpg_net::transfer_v3;`
  - `host_v3_session.rs:41`: `use crpg_server::host::{`
  - `host_v3_session.rs:42`: `    ControlGrant, DeliveryEntry, DeliveryKind, DisclosureGrants, EntityDisclosure, EntityFactGrant,`
  - `host_v3_session.rs:43`: `    FactGrants, GrantUpdate, Host, HostConfig, HostError, IngestDisposition, PeerHandle,`
  - `host_v3_session.rs:44`: `    ProtocolSelection, TransferDisposition, TransferRefusal, TransferState, DEFAULT_HOST_GRANTS,`
  - `host_v3_session.rs:45`: `    HOST_UNBOUND_AREA,`
  - `host_v3_session.rs:46`: `};`
  - `host_v3_session.rs:47`: `use crpg_sim::{history_hash, CombatAction, EncounterMode, HistoryWorld};`
  - `host_v3_session.rs:48`: `use serde_json::{json, Value};`

### `host_v3_timing.rs` (982 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_v3_timing.rs:19`: `use crpg_core::{EntityId, Ulid};`
  - `host_v3_timing.rs:20`: `use crpg_net::codec_v3;`
  - `host_v3_timing.rs:21`: `use crpg_net::facts_v3::EncounterGrants;`
  - `host_v3_timing.rs:22`: `use crpg_net::pool_v3::{`
  - `host_v3_timing.rs:23`: `    DeltaOutcome, GateMode, ReassemblyPoolV3, ReceiverIdV3, ReplicaUpdateV3, TransferLimitsV3,`
  - `host_v3_timing.rs:24`: `    TransferOutcome,`
  - `host_v3_timing.rs:25`: `};`
  - `host_v3_timing.rs:26`: `use crpg_net::protocol::{ReceiptStatus as StatusV1, LANE_COMBAT};`
  - `host_v3_timing.rs:27`: `use crpg_net::protocol_transfer::{ResyncReason, TransferDown, TransferId, TransferUp};`
  - `host_v3_timing.rs:28`: `use crpg_net::protocol_v3::{`
  - `host_v3_timing.rs:29`: `    ClockFact, DeltaFrame, DeltaOp, EncounterFacts, EncounterMode as NetMode, IntentBody,`
  - `host_v3_timing.rs:30`: `    IntentFrame, NetId, PauseReason, PauseRights, ReceiptStatus, RejectionCode, SessionEpoch,`
  - `host_v3_timing.rs:31`: `};`
  - `host_v3_timing.rs:32`: `use crpg_net::replica_v3::{PauseState, ReplicaWorldV3};`
  - `host_v3_timing.rs:33`: `use crpg_net::transfer_v3;`
  - `host_v3_timing.rs:34`: `use crpg_server::host::{`
  - `host_v3_timing.rs:35`: `    AdmissionResult, ControlGrant, DeliveryEntry, DeliveryKind, DisclosureGrants, EntityDisclosure,`
  - `host_v3_timing.rs:36`: `    EntityFactGrant, FactGrants, Host, HostConfig, IngestDisposition, PeerHandle,`
  - `host_v3_timing.rs:37`: `    ProtocolSelection, TransferDisposition, TransferState, DEFAULT_HOST_GRANTS,`
  - `host_v3_timing.rs:38`: `};`
  - `host_v3_timing.rs:39`: `use crpg_sim::{history_hash, CombatAction, HistoryWorld};`
  - `host_v3_timing.rs:40`: `use serde_json::{json, Value};`

### `host_v4_move.rs` (1579 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_v4_move.rs:24`: `use crpg_core::{EntityId, Fx16_16, Ulid};`
  - `host_v4_move.rs:25`: `use crpg_nav::{bake_box, NavMesh, NavRect};`
  - `host_v4_move.rs:26`: `use crpg_net::codec_v2;`
  - `host_v4_move.rs:27`: `use crpg_net::codec_v4;`
  - `host_v4_move.rs:28`: `use crpg_net::facts_v3::EncounterGrants;`
  - `host_v4_move.rs:29`: `use crpg_net::movement_v4::{decode_down, MoveDown, MoveSample};`
  - `host_v4_move.rs:30`: `use crpg_net::pool_v4::{`
  - `host_v4_move.rs:31`: `    DeltaOutcome, GateMode, ReassemblyPoolV4, ReceiverIdV4, ReplicaUpdateV4, TransferLimitsV3,`
  - `host_v4_move.rs:32`: `    TransferOutcome,`
  - `host_v4_move.rs:33`: `};`
  - `host_v4_move.rs:34`: `use crpg_net::protocol::{self as protocol_v1, NetId, ReceiptStatus, RejectionCode, LANE_COMBAT};`
  - `host_v4_move.rs:35`: `use crpg_net::protocol_transfer::{TransferId, TransferUp};`
  - `host_v4_move.rs:36`: `use crpg_net::protocol_v3::{`
  - `host_v4_move.rs:37`: `    DeltaOp as DeltaOpV3, FactSet, OrderFact, PauseRights, PoolFact, ReceiptStatus as ReceiptV3,`
  - `host_v4_move.rs:38`: `    RejectionCode as CodeV3, StatFact, StatValue,`
  - `host_v4_move.rs:39`: `};`
  - `host_v4_move.rs:40`: `use crpg_net::protocol_v4::{`
  - `host_v4_move.rs:41`: `    DeltaFrame, DeltaOp, IntentBody as IntentBodyV4, IntentFrame as IntentFrameV4, Point,`
  - `host_v4_move.rs:42`: `    SessionEpoch,`
  - `host_v4_move.rs:43`: `};`
  - `host_v4_move.rs:44`: `use crpg_net::replica_v4::{PositionState, ReplicaWorldV4};`
  - `host_v4_move.rs:45`: `use crpg_net::transfer_v3;`
  - `host_v4_move.rs:46`: `use crpg_server::capture::{CaptureEntry, CapturedHealth, CapturedTurn, CapturedView};`
  - `host_v4_move.rs:47`: `use crpg_server::checkpoint::load_checkpoint;`
  - `host_v4_move.rs:48`: `use crpg_server::host::{`
  - `host_v4_move.rs:49`: `    AdmissionResult, ControlGrant, DeliveryEntry, DisclosureGrants, EntityDisclosure,`
  - `host_v4_move.rs:50`: `    EntityFactGrant, FactGrants, Host, HostConfig, HostError, IngestDisposition, PeerHandle,`
  - `host_v4_move.rs:51`: `    ProtocolSelection, TransferDisposition, DEFAULT_HOST_GRANTS, POLICY_SAMPLE_REFRESH_TICKS,`
  - `host_v4_move.rs:52`: `};`
  - `host_v4_move.rs:53`: `use crpg_sim::{`
  - `host_v4_move.rs:54`: `    history_hash, validate_move, CombatError, HistoryWorld, MoveError, MoveRoute, NavRevision,`
  - `host_v4_move.rs:55`: `    RouteTag,`
  - `host_v4_move.rs:56`: `};`
  - `host_v4_move.rs:57`: `use serde_json::{json, Value};`

### `host_v4_session.rs` (2730 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `host_v4_session.rs:22`: `use crpg_core::{EntityId, Fx16_16, Ulid};`
  - `host_v4_session.rs:23`: `use crpg_net::codec_v3;`
  - `host_v4_session.rs:24`: `use crpg_net::codec_v4;`
  - `host_v4_session.rs:25`: `use crpg_net::facts_v3::EncounterGrants;`
  - `host_v4_session.rs:26`: `use crpg_net::pool_v3::{ReassemblyPoolV3, ReceiverIdV3, ReplicaUpdateV3};`
  - `host_v4_session.rs:27`: `use crpg_net::pool_v4::{`
  - `host_v4_session.rs:28`: `    DeltaOutcome, GateMode, ReassemblyPoolV4, ReceiverIdV4, ReplicaUpdateV4, TransferLimitsV3,`
  - `host_v4_session.rs:29`: `    TransferOutcome,`
  - `host_v4_session.rs:30`: `};`
  - `host_v4_session.rs:31`: `use crpg_net::protocol::LANE_COMBAT;`
  - `host_v4_session.rs:32`: `use crpg_net::protocol::{IntentBody as IntentBodyV1, NetId, ReceiptStatus, RejectionCode};`
  - `host_v4_session.rs:33`: `use crpg_net::protocol_transfer::{`
  - `host_v4_session.rs:34`: `    CancelReason, HealthFact, ResyncReason, TransferDown, TransferId, TransferUp, TurnFact,`
  - `host_v4_session.rs:35`: `};`
  - `host_v4_session.rs:36`: `use crpg_net::protocol_v3::{`
  - `host_v4_session.rs:37`: `    AutoPauseToggles, DeltaFrame as DeltaFrameV3, DeltaOp as DeltaOpV3, FactSet, HostFacts,`
  - `host_v4_session.rs:38`: `    IntentBody as IntentBodyV3, IntentFrame as IntentFrameV3, OrderFact, PauseReason, PauseRights,`
  - `host_v4_session.rs:39`: `    PoolFact, ReceiptStatus as ReceiptV3, StatFact, StatValue,`
  - `host_v4_session.rs:40`: `};`
  - `host_v4_session.rs:41`: `use crpg_net::protocol_v4::{`
  - `host_v4_session.rs:42`: `    DeltaFrame, DeltaOp, IntentBody as IntentBodyV4, IntentFrame as IntentFrameV4, Point,`
  - `host_v4_session.rs:43`: `    PositionFact, SessionEpoch,`
  - `host_v4_session.rs:44`: `};`
  - `host_v4_session.rs:45`: `use crpg_net::replica_v3::{ReplicaEntityV3, ReplicaWorldV3};`
  - `host_v4_session.rs:46`: `use crpg_net::replica_v4::{PositionState, ReplicaWorldV4};`
  - `host_v4_session.rs:47`: `use crpg_net::transfer_v3;`
  - `host_v4_session.rs:48`: `use crpg_server::capture::{`
  - `host_v4_session.rs:49`: `    CaptureEntry, CapturedHealth, CapturedRecord, CapturedTurn, CapturedView,`
  - `host_v4_session.rs:50`: `};`
  - `host_v4_session.rs:51`: `use crpg_server::host::{`
  - `host_v4_session.rs:52`: `    AdmissionResult, ControlGrant, DeliveryEntry, DeliveryKind, DisclosureGrants, EntityDisclosure,`
  - `host_v4_session.rs:53`: `    EntityFactGrant, FactGrants, GrantUpdate, Host, HostConfig, HostError, IngestDisposition,`
  - `host_v4_session.rs:54`: `    PeerHandle, ProtocolSelection, TransferDisposition, TransferState, DEFAULT_HOST_GRANTS,`
  - `host_v4_session.rs:55`: `    HOST_ROUTE_TAG,`
  - `host_v4_session.rs:56`: `};`
  - `host_v4_session.rs:57`: `use crpg_sim::{CombatAction, EncounterMode, HistoryWorld};`
  - `host_v4_session.rs:58`: `use serde_json::{json, Value};`

### `run_dedicated.rs` (1038 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]` `run_dedicated.rs:12`: `#[path = "support/quic_host_rig.rs"]`
- mod/use lines:
  - `run_dedicated.rs:13`: `mod rig;`
  - `run_dedicated.rs:15`: `use std::fs;`
  - `run_dedicated.rs:16`: `use std::path::{Path, PathBuf};`
  - `run_dedicated.rs:17`: `use std::sync::{Arc, Mutex};`
  - `run_dedicated.rs:18`: `use std::time::{Duration, Instant};`
  - `run_dedicated.rs:20`: `use crpg_ai::{SideId, Sides};`
  - `run_dedicated.rs:21`: `use crpg_core::Ulid;`
  - `run_dedicated.rs:22`: `use crpg_net::codec_v2;`
  - `run_dedicated.rs:23`: `use crpg_net::facts_v3::EncounterGrants;`
  - `run_dedicated.rs:24`: `use crpg_net::protocol::{IntentBody, IntentFrame, LANE_COMBAT};`
  - `run_dedicated.rs:25`: `use crpg_net::protocol_transfer::{TransferId, TransferUp};`
  - `run_dedicated.rs:26`: `use crpg_net::protocol_v3::{PauseReason, PauseRights};`
  - `run_dedicated.rs:27`: `use crpg_net::transfer_v3;`
  - `run_dedicated.rs:28`: `use crpg_net::transport::Transport;`
  - `run_dedicated.rs:29`: `use crpg_net_quic::{`
  - `run_dedicated.rs:30`: `    Channel, ClientLimits, CloseReason, ConnectError, Framing, Hello, QuicClient, QuicServer,`
  - `run_dedicated.rs:31`: `    ServerConfig, ServerLimits, MOVEMENT_WIRE_VERSION,`
  - `run_dedicated.rs:32`: `};`
  - `run_dedicated.rs:33`: `use crpg_server::host::{`
  - `run_dedicated.rs:34`: `    AiBudget, DeliveryKind, DisclosureGrants, EntityFactGrant, FactGrants, Host, HostConfig,`
  - `run_dedicated.rs:35`: `    HostError, HostSettings, PeerHandle, ProtocolSelection, TransferDisposition,`
  - `run_dedicated.rs:36`: `    DEFAULT_HOST_GRANTS, MVP_AI_BUDGET,`
  - `run_dedicated.rs:37`: `};`
  - `run_dedicated.rs:38`: `use crpg_server::quic::{`
  - `run_dedicated.rs:39`: `    GrantChange, HelloOutcome, HostCall, InvitationId, QuicHost, QuicHostError, V4Invitation,`
  - `run_dedicated.rs:40`: `};`
  - `run_dedicated.rs:41`: `use crpg_server::run::{HostLoop, LocalHost, LoopError, QuicAiHook, QuicHosting};`
  - `run_dedicated.rs:42`: `use crpg_server::runner::{spawn, SystemClock};`
  - `run_dedicated.rs:43`: `use crpg_server::save::{load_host_file, save_host_file, SaveIdentity};`
  - `run_dedicated.rs:44`: `use rig::*;`

### `run_intake_observer.rs` (613 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]` `run_intake_observer.rs:9`: `#[path = "support/quic_host_rig.rs"]`
- mod/use lines:
  - `run_intake_observer.rs:10`: `mod rig;`
  - `run_intake_observer.rs:12`: `use std::net::SocketAddr;`
  - `run_intake_observer.rs:13`: `use std::sync::{Arc, Mutex};`
  - `run_intake_observer.rs:14`: `use std::time::{Duration, Instant};`
  - `run_intake_observer.rs:16`: `use crpg_net::protocol::{ReceiptStatus, RejectionCode};`
  - `run_intake_observer.rs:17`: `use crpg_net_quic::{`
  - `run_intake_observer.rs:18`: `    ClientLimits, CloseCode, ConnectError, Framing, Hello, QuicClient, QuicServer, ServerConfig,`
  - `run_intake_observer.rs:19`: `    ServerLimits,`
  - `run_intake_observer.rs:20`: `};`
  - `run_intake_observer.rs:21`: `use crpg_server::host::{IngestDisposition, PeerHandle, ProtocolSelection};`
  - `run_intake_observer.rs:22`: `use crpg_server::quic::{`
  - `run_intake_observer.rs:23`: `    HelloOutcome, HostCall, QuicHost, QuicPumpReport, Rejection, STALL_TIMEOUT_MS,`
  - `run_intake_observer.rs:24`: `};`
  - `run_intake_observer.rs:25`: `use crpg_server::run::{HostLoop, IntakeObserver, QuicHosting};`
  - `run_intake_observer.rs:26`: `use rig::*;`

### `run_loop.rs` (2874 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `run_loop.rs:12`: `use std::cell::RefCell;`
  - `run_loop.rs:13`: `use std::num::{NonZeroU64, NonZeroUsize};`
  - `run_loop.rs:14`: `use std::rc::Rc;`
  - `run_loop.rs:15`: `use std::sync::{Arc, Mutex};`
  - `run_loop.rs:17`: `use crpg_core::{EntityId, Ulid};`
  - `run_loop.rs:18`: `use crpg_net::codec_transfer;`
  - `run_loop.rs:19`: `use crpg_net::codec_v2;`
  - `run_loop.rs:20`: `use crpg_net::facts_v3::EncounterGrants;`
  - `run_loop.rs:21`: `use crpg_net::protocol::{IntentBody, IntentFrame, NetId, LANE_COMBAT};`
  - `run_loop.rs:22`: `use crpg_net::protocol_transfer::{ResyncReason, TransferId, TransferUp};`
  - `run_loop.rs:23`: `use crpg_net::protocol_v3::{PauseReason, PauseRights};`
  - `run_loop.rs:24`: `use crpg_net::transfer_v3;`
  - `run_loop.rs:25`: `use crpg_net::transport::Transport;`
  - `run_loop.rs:26`: `use crpg_server::host::{`
  - `run_loop.rs:27`: `    AdvanceReport, ControlGrant, DisclosureGrants, EntityDisclosure, EntityFactGrant, FactGrants,`
  - `run_loop.rs:28`: `    GrantUpdate, Host, HostConfig, HostError, IngestDisposition, PeerHandle, ProtocolSelection,`
  - `run_loop.rs:29`: `    TransferState, DEFAULT_HOST_GRANTS, MAX_PEERS,`
  - `run_loop.rs:30`: `};`
  - `run_loop.rs:31`: `use crpg_server::run::{`
  - `run_loop.rs:32`: `    AiHook, CycleReport, HostLoop, Hosting, LinkError, LinkStats, LocalClient, LocalError,`
  - `run_loop.rs:33`: `    LocalHost, LoopError, StepReport, MAX_RETIRED_RECORDS, TICK_PERIOD_MS,`
  - `run_loop.rs:34`: `};`
  - `run_loop.rs:35`: `use crpg_sim::{CombatAction, HistoryWorld};`
  - `run_loop.rs:36`: `use serde_json::{json, Value};`

### `run_loop_contract.rs` (1154 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `run_loop_contract.rs:10`: `use std::cell::RefCell;`
  - `run_loop_contract.rs:11`: `use std::num::{NonZeroU64, NonZeroUsize};`
  - `run_loop_contract.rs:12`: `use std::rc::Rc;`
  - `run_loop_contract.rs:13`: `use std::sync::{Arc, Mutex};`
  - `run_loop_contract.rs:15`: `use crpg_core::{EntityId, Ulid};`
  - `run_loop_contract.rs:16`: `use crpg_net::codec_transfer;`
  - `run_loop_contract.rs:17`: `use crpg_net::codec_v2;`
  - `run_loop_contract.rs:18`: `use crpg_net::protocol::{IntentBody, IntentFrame, NetId, LANE_COMBAT};`
  - `run_loop_contract.rs:19`: `use crpg_net::protocol_transfer::{TransferId, TransferUp};`
  - `run_loop_contract.rs:20`: `use crpg_net::protocol_v3::PauseReason;`
  - `run_loop_contract.rs:21`: `use crpg_net::transport::Transport;`
  - `run_loop_contract.rs:22`: `use crpg_server::host::{`
  - `run_loop_contract.rs:23`: `    AdvanceReport, ControlGrant, DisclosureGrants, EntityDisclosure, GrantUpdate, Host, HostConfig,`
  - `run_loop_contract.rs:24`: `    HostError, PeerHandle, ProtocolSelection, TransferState, MAX_PEERS,`
  - `run_loop_contract.rs:25`: `};`
  - `run_loop_contract.rs:26`: `use crpg_server::run::{`
  - `run_loop_contract.rs:27`: `    AiHook, HostLoop, Hosting, LinkError, LinkStats, LocalClient, LocalError, LocalHost, LoopError,`
  - `run_loop_contract.rs:28`: `    MAX_RETIRED_RECORDS, TICK_PERIOD_MS,`
  - `run_loop_contract.rs:29`: `};`
  - `run_loop_contract.rs:30`: `use crpg_sim::{CombatAction, HistoryWorld};`
  - `run_loop_contract.rs:31`: `use serde_json::{json, Value};`

### `run_loop_v4.rs` (1271 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `run_loop_v4.rs:14`: `use std::num::NonZeroUsize;`
  - `run_loop_v4.rs:16`: `use crpg_core::{EntityId, Fx16_16, Ulid};`
  - `run_loop_v4.rs:17`: `use crpg_nav::{bake_box, NavMesh, NavRect};`
  - `run_loop_v4.rs:18`: `use crpg_net::codec_v2;`
  - `run_loop_v4.rs:19`: `use crpg_net::codec_v4;`
  - `run_loop_v4.rs:20`: `use crpg_net::facts_v3::EncounterGrants;`
  - `run_loop_v4.rs:21`: `use crpg_net::movement_v4::{`
  - `run_loop_v4.rs:22`: `    decode_down, encode_intent, MoveBody, MoveDown, MoveIntent, MoveOutcome, MOVEMENT_VERSION,`
  - `run_loop_v4.rs:23`: `};`
  - `run_loop_v4.rs:24`: `use crpg_net::pool_v4::{`
  - `run_loop_v4.rs:25`: `    GateMode, ReassemblyPoolV4, ReceiverIdV4, ReplicaUpdateV4, TransferLimitsV3,`
  - `run_loop_v4.rs:26`: `};`
  - `run_loop_v4.rs:27`: `use crpg_net::protocol::{IntentBody, IntentFrame, NetId, LANE_COMBAT};`
  - `run_loop_v4.rs:28`: `use crpg_net::protocol_transfer::{TransferId, TransferUp};`
  - `run_loop_v4.rs:29`: `use crpg_net::protocol_v3::{PauseRights, RejectionCode as CodeV3};`
  - `run_loop_v4.rs:30`: `use crpg_net::protocol_v4::SessionEpoch;`
  - `run_loop_v4.rs:31`: `use crpg_net::protocol_v4::{IntentBody as IntentBodyV4, IntentFrame as IntentFrameV4, Point};`
  - `run_loop_v4.rs:32`: `use crpg_net::replica_v4::ReplicaWorldV4;`
  - `run_loop_v4.rs:33`: `use crpg_net::transfer_v3;`
  - `run_loop_v4.rs:34`: `use crpg_net::transport::Transport;`
  - `run_loop_v4.rs:35`: `use crpg_server::host::{`
  - `run_loop_v4.rs:36`: `    ControlGrant, DeliveryKind, DisclosureGrants, EntityDisclosure, EntityFactGrant, FactGrants,`
  - `run_loop_v4.rs:37`: `    Host, HostConfig, HostError, MoveAdmission, PeerHandle, ProtocolSelection, TransferDisposition,`
  - `run_loop_v4.rs:38`: `    DEFAULT_HOST_GRANTS,`
  - `run_loop_v4.rs:39`: `};`
  - `run_loop_v4.rs:40`: `use crpg_server::run::{HostLoop, LocalHost};`
  - `run_loop_v4.rs:41`: `use crpg_sim::{HistoryWorld, NavRevision};`
  - `run_loop_v4.rs:42`: `use serde_json::{json, Value};`

### `run_runner.rs` (815 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `run_runner.rs:14`: `use std::fmt;`
  - `run_runner.rs:15`: `use std::num::{NonZeroU64, NonZeroUsize};`
  - `run_runner.rs:16`: `use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};`
  - `run_runner.rs:17`: `use std::sync::Arc;`
  - `run_runner.rs:18`: `use std::time::{Duration, Instant};`
  - `run_runner.rs:20`: `use crpg_core::{EntityId, Ulid};`
  - `run_runner.rs:21`: `use crpg_net::codec_v2;`
  - `run_runner.rs:22`: `use crpg_net::protocol::{IntentBody, IntentFrame, NetId, LANE_COMBAT};`
  - `run_runner.rs:23`: `use crpg_net::transport::Transport;`
  - `run_runner.rs:24`: `use crpg_server::host::{`
  - `run_runner.rs:25`: `    AdvanceReport, ControlGrant, DisclosureGrants, EntityDisclosure, Host, HostConfig, HostError,`
  - `run_runner.rs:26`: `    IngestDisposition, PeerHandle, ProtocolSelection,`
  - `run_runner.rs:27`: `};`
  - `run_runner.rs:28`: `use crpg_server::run::{HostLoop, LocalHost, LoopError};`
  - `run_runner.rs:29`: `use crpg_server::runner::{spawn, Clock, RunnerGone, RunnerHandle, RunnerPanicked, SystemClock};`
  - `run_runner.rs:30`: `use crpg_sim::HistoryWorld;`
  - `run_runner.rs:31`: `use serde_json::{json, Value};`

### `run_source_rules.rs` (361 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]`: none.
- mod/use lines:
  - `run_source_rules.rs:17`: `use std::fs;`
  - `run_source_rules.rs:18`: `use std::path::{Path, PathBuf};`
- `#[cfg]` lines (not a mod/use/allow):
  - `run_source_rules.rs:102`: `        if line.trim() == "#[cfg(test)]" && next_is_tests {`
  - `run_source_rules.rs:225`: `        "#[cfg(test)]",`
  - `run_source_rules.rs:304`: `            "fn p() {}\n#[cfg(test)]\nmod tests {\nuse std::time::Instant;\n}",`

### `server_binary.rs` (1483 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]` `server_binary.rs:11`: `#[path = "support/quic_host_rig.rs"]`
- mod/use lines:
  - `server_binary.rs:12`: `mod rig;`
  - `server_binary.rs:14`: `use std::io::{BufRead, BufReader, Write};`
  - `server_binary.rs:15`: `use std::net::SocketAddr;`
  - `server_binary.rs:16`: `use std::path::{Path, PathBuf};`
  - `server_binary.rs:17`: `use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};`
  - `server_binary.rs:18`: `use std::sync::mpsc::{self, Receiver, RecvTimeoutError};`
  - `server_binary.rs:19`: `use std::thread::JoinHandle;`
  - `server_binary.rs:20`: `use std::time::{Duration, Instant};`
  - `server_binary.rs:22`: `use crpg_core::Ulid;`
  - `server_binary.rs:23`: `use crpg_net_quic::{ClientLimits, ConnectError, Framing, Hello, QuicClient};`
  - `server_binary.rs:24`: `use crpg_server::host::Host;`
  - `server_binary.rs:25`: `use crpg_server::save::{load_host_file, save_host_file, SaveIdentity};`
  - `server_binary.rs:26`: `use rustls_pki_types::pem::PemObject;`
  - `server_binary.rs:27`: `use rustls_pki_types::{CertificateDer, PrivatePkcs8KeyDer};`
  - `server_binary.rs:28`: `use serde_json::{json, Value};`
- `#[cfg]` lines (not a mod/use/allow):
  - `server_binary.rs:1045`: `#[cfg(unix)]`
  - `server_binary.rs:1074`: `#[cfg(unix)]`

### `server_binary_movement.rs` (1033 lines)
- `#![allow(...)]`: none; no inner attribute.
- `#[path]` `server_binary_movement.rs:13`: `#[path = "support/quic_host_rig.rs"]`
- mod/use lines:
  - `server_binary_movement.rs:14`: `mod rig;`
  - `server_binary_movement.rs:16`: `use std::io::{BufRead, BufReader, Write};`
  - `server_binary_movement.rs:17`: `use std::net::SocketAddr;`
  - `server_binary_movement.rs:18`: `use std::path::{Path, PathBuf};`
  - `server_binary_movement.rs:19`: `use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};`
  - `server_binary_movement.rs:20`: `use std::sync::mpsc::{self, Receiver, RecvTimeoutError};`
  - `server_binary_movement.rs:21`: `use std::thread::JoinHandle;`
  - `server_binary_movement.rs:22`: `use std::time::{Duration, Instant};`
  - `server_binary_movement.rs:24`: `use crpg_core::Ulid;`
  - `server_binary_movement.rs:25`: `use crpg_net::codec_v4;`
  - `server_binary_movement.rs:26`: `use crpg_net::movement_v4::{encode_intent, MoveBody, MoveIntent};`
  - `server_binary_movement.rs:27`: `use crpg_net::pool_v4::{`
  - `server_binary_movement.rs:28`: `    GateMode, ReassemblyPoolV4, ReceiverIdV4, ReplicaUpdateV4, TransferLimitsV3,`
  - `server_binary_movement.rs:29`: `};`
  - `server_binary_movement.rs:30`: `use crpg_net::protocol::{NetId, LANE_COMBAT};`
  - `server_binary_movement.rs:31`: `use crpg_net::protocol_transfer::{TransferId, TransferUp};`
  - `server_binary_movement.rs:32`: `use crpg_net::protocol_v3::{`
  - `server_binary_movement.rs:33`: `    DeltaOp as OpV3, PauseReason, PauseRights, ReceiptStatus, RejectionCode,`
  - `server_binary_movement.rs:34`: `};`
  - `server_binary_movement.rs:35`: `use crpg_net::protocol_v4::{DeltaOp, IntentBody, IntentFrame, SessionEpoch};`
  - `server_binary_movement.rs:36`: `use crpg_net::replica_v3::PauseState;`
  - `server_binary_movement.rs:37`: `use crpg_net::replica_v4::ReplicaWorldV4;`
  - `server_binary_movement.rs:38`: `use crpg_net::transfer_v3;`
  - `server_binary_movement.rs:39`: `use crpg_net_quic::{`
  - `server_binary_movement.rs:40`: `    Channel, ClientLimits, ConnectError, Framing, Hello, QuicClient, MOVEMENT_WIRE_VERSION,`
  - `server_binary_movement.rs:41`: `};`
  - `server_binary_movement.rs:42`: `use crpg_server::save::{load_host_file, save_host_file, SaveIdentity};`
  - `server_binary_movement.rs:43`: `use serde_json::{json, Value};`

## 4. Constraints for a shared module

- **Each test file is its own integration crate.** `crates/crpg-server/Cargo.toml` has one `[lib]` and one `[[bin]]` and no `[features]` (only `[dependencies]` at `crates/crpg-server/Cargo.toml:16`); there are 44 top-level `tests/*.rs` files under `crates/crpg-server/tests/`, so each compiles as a separate test binary. Helpers unused by a given binary are dead code there. The existing `crpg-server` support file handles this with an inner attribute at `crates/crpg-server/tests/support/quic_host_rig.rs:1`: `#![allow(dead_code)] // Test support: each case uses a different subset of these helpers.`, and is included through `#[path = "support/quic_host_rig.rs"]` in the 10 files listed in section 1.
- **How other crates handle dead code on shared test support:**
  - `crates/crpg-script/tests/campaign_pages.rs:23-24`: `#[allow(dead_code)]` then `mod support;`; `crates/crpg-script/tests/campaign_pages_contract.rs:7-8` the same; `crates/crpg-script/tests/interpreter.rs:23` and `crates/crpg-script/tests/interpreter_contract.rs:10` use plain `mod support;`.
  - `crates/crpg-sim/tests/ability_range.rs:7-8`: `#[allow(dead_code)]` then `mod support;` (same pattern in many `crates/crpg-sim/tests/*.rs`).
  - `crates/crpg-net/tests/reconnect_wire.rs:12-16`: `#[allow(dead_code)]` before `#[path = "support/driver.rs"]` + `mod driver;` and before `#[path = "support/fixture.rs"]` + `mod fixture;`.
  - `crates/crpg-net-quic/tests/hostile_welcome.rs:10`: `#![allow(dead_code)] // The raw server and helpers are shared across every row.`
  - `crates/crpg-data/tests/*.rs` use plain `mod support;` (e.g. `crates/crpg-data/tests/campaign_index.rs:4`); `crates/crpg-data/tests/support/mod.rs:1` is `use crpg_data::SourcePath;` (no allow inside).
  - Item-level `#[allow(dead_code)]` already appears in `crpg-server` tests at `host_approach_tb.rs:269`, `host_reconnect.rs:362`, `host_reconnect.rs:629`, `host_v4_session.rs:164`, `host_v4_session.rs:700`.
- **File-local consts used by helpers:** `tb3_value` (e.g. `host_ai.rs:88-90`) reads `FIXTURE` (`host_ai.rs:31`; defined in 32 files, e.g. `audit_gaps.rs:13`, `host_v4_session.rs:60`); `host_pages.rs:89` inlines `include_str!("fixtures/three_combatants.json")` instead. `tb3c_value` at `dedicated_smoke.rs:659-664` reads `MOVEMENT_FIXTURE` (`dedicated_smoke.rs:655`); at `host_quic_move.rs:98` it reads `FIXTURE` (`host_quic_move.rs:56`); at `host_ai.rs:92` it calls `tb3_value()`. `fixture` (e.g. `audit_gaps.rs:67-71`) reads `FIXTURE`; `host_script_state.rs:76-96` returns local `Fixture` (`host_script_state.rs:70`) built with local `k` (`:38`), `dialogue` (`:46`), `u` (`:32`) and consts `Q`/`S1` (`:29-30`). `history_of` at `host_pages.rs:107-117` takes an extra `quest: bool` and calls local `ulid` (`host_pages.rs:48`) with `Q` (`:44`) and `S` (`:45`). `include_str!` inside a module under `tests/support/` resolves relative to that file; `support/quic_host_rig.rs:44` already spells `../fixtures/three_combatants.json`.
- **File-local types/helpers used by helpers:**
  - `full_grants` V2/V3/V5/V7/V13/V15 call `disclosure` (e.g. `host_ai.rs:243`); V3 calls `jv()`/`jw()`/`jx()` (`host_approach_rt.rs:71,75,79`; `host_approach_tb.rs:77,81,85`); `host_pages.rs:327` calls local `ulid` (`host_pages.rs:48`); `host_pages_contract.rs:383` calls local `u` (`host_pages_contract.rs:52`).
  - `config` at `host_legal.rs:81` and `run_dedicated.rs:59` reads const `V2` (`host_legal.rs:14`, `run_dedicated.rs:46`); `host_script_state.rs:54` uses literal `ProtocolSelection::V1`.
  - `m10` V1 (e.g. `host_ai.rs:76-78`) calls local `rect`; V2 `host_v4_session.rs:307-319` spells `crpg_nav::NavMesh`, `crpg_nav::bake_box`, `crpg_nav::NavRect`.
  - `assert_unchanged` and `state_of` take/return local `State`/`Rig` types: `State` is defined in 13 files with differing fields (e.g. `host_ai.rs:342`, `host_lane1.rs:515`, `host_v4_session.rs:650`); `Rig` in 17 files (e.g. `host_lane1.rs:307`). `assert_unchanged` signatures: `host_ai.rs:363` (`&mut Host, &State, &[PeerHandle]`), `host_approach_rt.rs:631` (`&mut Host, &State`), `host_lane1.rs:538` (`&mut Rig, &State, &[PeerHandle]`), `host_v4_session.rs:675` (`&mut Host, &State, &[PeerHandle]`).
  - `bind_p` variants call local `bind3` (`host_v3_publish.rs:483`) or `bind_unpublished` (`host_v3_timing.rs:381`) and return `(PeerHandle, Client)` or `PeerHandle` (`host_v3_publish.rs:483`, `host_v3_session.rs:207`); `Client` is a separate struct in 8 files (`host_lane1.rs:600`, `host_reconnect_v4.rs:386`, `host_v3_publish.rs:388`, `host_v3_session.rs:274`, `host_v3_timing.rs:287`, `host_v4_move.rs:495`, `host_v4_session.rs:446`, `run_loop_v4.rs:265`).
  - `connect_movement` uses local `MvClient` (`host_quic_move.rs:289`, `host_quic_move_resume.rs:275`), `Step` and `HelloDecision`; `replay` uses local `Step`, `Grants`, `Outcome` (`host_quic.rs:678`, `host_quic_transfer.rs:1475`), `Mirror` (`host_quic_transfer.rs:733`).
  - `decode_frame` returns local `Frame` at `host_capture.rs:353` and `host_save.rs:232` (definitions `host_capture.rs:346`, `host_save.rs:226`) and `protocol_v2::DeltaFrame` at `host_quic_transfer.rs:211`, `host_reconnect.rs:198`, `host_transfer.rs:400`. `decode_transfer` at `host_quic_resume.rs:333` fully qualifies `crpg_net::codec_transfer`; the other four call `codec_transfer::decode_down`.
  - `declare`/`end_turn` at `host_capture.rs:224`/`:241` call local `intent_header` (`host_capture.rs:213`); other files inline the same header bytes. `host_reconnect.rs:492` spells `serde_json::Value`; `u` at `host_script_state.rs:32` takes `u8` while `host_pages_contract.rs:52`, `server_binary.rs:37` and `server_binary_movement.rs:48` take `u128` and call `Ulid::from_u128`.
- **`#[cfg]` and feature gates:** no `#[cfg(feature = ...)]` appears under `crates/crpg-server/` and `crates/crpg-server/Cargo.toml` has no `[features]` block. The only `cfg` attributes in the tests are `#[cfg(unix)]` on `server_binary.rs:1045` (`fn signal_case`) and `server_binary.rs:1074` (`fn signals_stop_and_save`); no section 2 helper is cfg-gated.

## 5. Fences

- `crates/crpg-server/tests/run_source_rules.rs` walks `src/` only, not `tests/`: `:144-145` `fn src_root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("src")`. Its doc lines `:6-8` say "the scan walks every `.rs` file under `src/` instead of the old eleven-file fixed list"; `LEGACY_SOURCES` at `:28-40` lists eleven `src/` file names (`"host.rs"` ... `"main.rs"`). No line in the file names `tests/`.
- `tools/lint/deps.py` reads manifests only: `:94` `for cargo in sorted(crates_dir.glob("*/Cargo.toml")):`. It does not read `crates/crpg-server/tests/` or list its files.
- `tools/lint/determinism.py` scans only five crates: `:67` `CRATES = ["crpg-core", "crpg-rules", "crpg-sim", "crpg-nav", "crpg-ai"]`; `:291` `base = root / "crates" / crate`; `:292` `sources = sorted(base.rglob("*.rs")) if base.is_dir() else []`. `crpg-server` is not in `CRATES`, so `crates/crpg-server/tests/` is not scanned by it.
- `tools/agents/verify_task.py` weakening check `check_weakening` (`:626-655`) checks only modified or deleted files: `:630` `if info["status"] not in ("M", "D"):`; `is_test_file` classifies any `.rs` matching `:660` `if re.match(r"^crates/[^/]+/tests/", path):` as a test file (`:658-663`); it fails on `:643-647` `if ( after["test"] < before["test"] or after["assert"] < before["assert"] or after["ignore"] > before["ignore"] ):`. `counts` at `:666-671` counts `_TEST_MARKERS` (`:76`), `_ASSERT_MARKERS` (`:77`) and `_IGNORE_MARKERS` (`:78`). A new support file is status A and skipped at `:630`; each modified test file (`M`) is checked.
- `tools/agents/verify_task.py` `_in_tests_dir` (`:992-1001`): `:999-1001` `if os.path.basename(path) == "tests.rs": return True; return "tests" in parts[:-1]`. `check_asserts` calls it at `:1179` `tests_dir = _in_tests_dir(path)`, then `:1180` `new_tests = _rust_tests(_mask_rust(new), new, tests_dir)` and `:1181-1182` `if not new_tests: continue`; `:1188` `base_tests = _rust_tests(_mask_rust(base), base, tests_dir)`. Any path under `crates/crpg-server/tests/` (including `tests/support/mod.rs`) is in a tests dir by `:1001`.

## 6. Risks

- `full_grants` has 16 body variants and 2 signatures across 33 files (`host_ai.rs:259` takes no argument; `host_approach_rt.rs:312` takes `&[EntityId]`), so one shared signature does not match every call site.
- `history_of` has 4 body variants and 2 signatures across 26 files: `host_pages.rs:107` adds `quest: bool`, `host_records_contract.rs:180` uses `serde_json::from_str(&value.to_string())`, and `run_loop_contract.rs:66` has different expect strings.
- `fixture` has 5 variants across 8 files: `host_script_state.rs:76` returns local `Fixture` (`host_script_state.rs:70`) while `host_reconnect.rs:85`, `host_reconnect_contract.rs:73`, `host_save.rs:103` and `host_transfer.rs:96` share the V4 body and `audit_gaps.rs:67`/`host_legal.rs:43` differ in text.
- `tb3_value`/`tb3c_value` depend on file-local `FIXTURE`/`MOVEMENT_FIXTURE` (`host_ai.rs:88` uses `FIXTURE`; `dedicated_smoke.rs:659` uses `MOVEMENT_FIXTURE`; `host_pages.rs:89` inlines the path), and `include_str!` base changes under `tests/support/` (cf. `support/quic_host_rig.rs:44` uses `../fixtures/`).
- `State`, `Rig` and `Client` types are defined differently in 13, 17 and 8 files respectively (`host_ai.rs:342`, `host_lane1.rs:515`, `host_v4_session.rs:650`; `host_lane1.rs:307`; `host_v3_publish.rs:388`), blocking a move of `state_of`, `assert_unchanged` and `bind_p`.
- `movement_edits` is not byte-identical: `run_loop_v4.rs:119` has `"velocity": [0.0, 0.0, 1.0]` where the other 14 copies (e.g. `host_ai.rs:124`) have `[0.0, 0.0, 0.0]`.
- `eid` has one differing copy at `host_legal.rs:16-18` (`serde_json::json!` and `expect("eid")`) vs the other 33 (`json!` and `expect("valid entity id")`).
- `m10` needs either local `rect` (`host_ai.rs:76` uses `rect(0, 0, 10, 10)`) or the fully-qualified form at `host_v4_session.rs:307-319`.
- `replay` is three different functions with 3 signatures and bodies (`host_quic.rs:701`, `host_quic_resume.rs:356`, `host_quic_transfer.rs:1486`), not one helper.
- `end_turn` has 4 signatures (`audit_gaps.rs:104`, `host_ai.rs:306`, `host_approach_tb.rs:365`, `host_legal.rs:110`; `host_capture.rs:241` shares V1 semantics via `intent_header`) and `declare` has 3 signatures (`audit_gaps.rs:84`, `host_legal.rs:98`, `host_v3_publish.rs:569`), so name-only deduplication cannot merge them.
- `decode_frame` returns local `Frame` in `host_capture.rs:353` and `host_save.rs:232` but `protocol_v2::DeltaFrame` in `host_quic_transfer.rs:211`, `host_reconnect.rs:198`, `host_transfer.rs:400`; `drain` has 4 signatures/return types (`host_ai.rs:375`, `host_pages.rs:345`, `host_pages_contract.rs:427`, `run_loop.rs:212`).
- Each of the 44 top-level test files is its own test crate; shared helpers not used by one file produce dead-code warnings unless the module is allowed (`crates/crpg-server/tests/support/quic_host_rig.rs:1`; precedent `crates/crpg-script/tests/campaign_pages.rs:23-24`).
- A new `tests/support/mod.rs` would sit beside the existing `tests/support/quic_host_rig.rs`, which is included directly by `#[path] mod rig;` in 10 files (`host_quic.rs:21-22` etc.); no existing `mod support;` exists to replace.
- Editing existing test files (status `M`) to remove duplicate helpers that contain `assert*` calls lowers the `assert` count and triggers the weakening check (`tools/agents/verify_task.py:644-646`).
- Unix-only tests `#[cfg(unix)]` at `server_binary.rs:1045` and `server_binary.rs:1074` mean any helper used only by them is dead code on Windows.

## Agent log

- 2026-12-22 (UTC) · opencode-go/deepseek-v4.1-flash + T179-facts · Recorded the F0d-3 duplicate-helper, header, constraint and fence facts with file:line citations so the T179 contract can be written from current base `92812f1`.
