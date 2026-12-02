# T103 contract review 2 (revision 9f717b5)

Reviewer: opencode/deepseek-v4.1-flash-free (ask, attempt 79, 60 steps, step-capped before the final JSON; 14m39s, 2026-12-02). Question: `crpg-slots/manager/T103-review2-q.txt`. Earlier attempts: Go DeepSeek V4 Pro `no-text`, Go MiMo-V2.6-Pro `hang` (infrastructure).

Effective verdict (manager): **fix**: four findings (T103.md :724 medium, :1017 medium, :1425 medium, :1243 low), as listed below. 12 of 13 review-1 findings are confirmed resolved.

---

Maximum steps for this agent have been reached, so I could not complete the final few verifications (notably the `id(n)` helper body at `crates/crpg-edit/tests/support/mod.rs:95`). Below is the state of the review.

## Work completed

I reviewed `tasks/T103.md` against `docs/adr/0038-authoring-ux.md`, `tasks/DECISIONS-D83.md`, `reviews/T103/contract-review-1.md`, and the cited code (`canonical.rs`, `fixed.rs`, `validation.rs`, `document.rs`, `pointer_edit.rs`, `package.rs`, `combat.rs`, `introspection.rs`, the fixtures, and the schemas). I traced all thirteen review-1 findings and confirmed that twelve are genuinely resolved in the revision at `9f717b5`:

- T053a's second code (`invalid_action_call`) now appears in B-H2 and the `diagnostic_hints` test, with the total of 45 (14 `None`, 31 `Some`) correct.
- `Subject::Any` / `any: true` is now allowed by B-E1 and tested.
- `type: ["string","null"]` nullability is now in B-S1 and exercised by the `Area.ambience` detach test.
- Whole-map overrides are refused in B-O4 and pinned by the `/stats` test.
- The scanner bound is now 127 with matching 128-`[` and 127-`[` cases.
- The previously untested refusals (nested value pointer, create `set` pointer, pool leaf, bad handle, `Ref::parse`/`Display`) now have tests.
- Offered-quest, effect and ruleset-copy id orders are now pinned.
- The tag-picker commitment is moved to T061.
- The supersession list now includes C5's stat subset, C5's diagnostic exception and C3's `set`-writes-words.
- The T103a/T053a doc collision is recorded in the order section.
- The `.gitattributes` obligation is in B-G1 and `templates_are_clean`.
- The 17-digit trailing-zero case is handled in B-U1 and tested.

I also recomputed the new exact values: fixed-point encodings (`12`→786432, `12.5`→819200, `6`→393216, `4`→262144, `20`→1310720, `1.5`→98304, `2.5`→163840, `-0.25`→-16384, `10.0`→655360, `0.0`→0, `16/4`→1048576/262144, `3`→196608), hint pairs for `0.1`/`-0.1`/`0.12345678901234567`, byte offsets (`PRE`=102, `PRE2`=75, exponent at 77, 128th `[` at 127), the B-ID orders (dialogue, offered quest, effect, ruleset copy, U-T103-5 handles 1000–1011), the 45-code arithmetic, and the fixture facts (10 files, empty `assets.lock`, digest prefix `957bc137`/suffix `44fb`, creature stats `guile/health/might/resolve` at 65536, area bounds `[1048576,262144,1048576]`).

## Defects identified (not yet written as the final JSON)

1. **B-F2 vs `pool_references` test, `tasks/T103.md:724` (and 1239)** — B-F2 says a 25-character text at a `["pool"]` leaf is `wrong_ref_kind`; the test expects `bad_value` (B-F1). Direct Behaviour/Tests contradiction; `Ref::parse` refuses a 25-character text, so `bad_value` is the correct value and B-F2's parenthetical is wrong.
2. **B-P3 replacement law, `tasks/T103.md:1017`** — the law says an op holding `Decimal(t)` reads back with `Text(t)`, but B-P3 itself writes a decimal as a bare JSON integer when `t` is canonical `i64` text (`Decimal("3")` → `3`), which `parse_plan` reads back as `Integer(3)`, not `Text("3")`. The `round_trip` test's "`"3"` written as `3`" (`:1368`) contradicts the law.
3. **Import digest pointer, `tasks/T103.md:1425`** — `digest` absent reports `bad_value` at `/ops/0/file`; the failing member is `digest`, so the pointer should be `/ops/0/digest` (B-P2's member convention, and B-I1 says the error is about the digest). The test pins the wrong member.
4. **`ref_text` id mislabel, `tasks/T103.md:1243–1244`** — `0000000000000000000000000a` is called "its lowercase spelling" of `<id(4)>` while the same sentence says it equals `id(10)`; the lowercase spelling of `id(4)` would end `04`. The case therefore tests `id(10)`'s round trip, not `id(4)`'s.

## Remaining tasks

- Confirm `support/mod.rs:95` (`id(n)`) to be certain `id(4)` ends in `04` and `id(10)` in `0a` (needed only to finalise defect 4's severity).
- Decide final severities: defect 1 medium (Behaviour/Tests disagree), defect 2 medium (round-trip law wrong for integral decimals), defect 3 medium (wrong pointer in a test), defect 4 low (wrong fact).
- Emit the required verdict line and JSON array **only**, with no preamble, per the request format. Given four defects, the verdict should be `VERDICT: fix` (or `reject` if the owner treats the internal contradictions as blocking); the array entries should use the shape `{"file":"tasks/T103.md","line":N,"contract":"§... item","severity":"...","summary":"one sentence"}` at lines 724, 1017, 1425, and 1243.

## Recommendation

Finish the one remaining read of the test-support `id()` helper, then output the verdict and the four-entry JSON array. Do not edit any file.
