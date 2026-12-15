# ADR-0039 revision 2: narrow re-review (2026-12-15)

Subject: `docs/adr/0039-crpg-range-and-scope.md` on `task/T170` at `87f7781`.
Reviewers: two independent read-only `oc.py ask --role review` runs:
- Go DeepSeek V4 Pro: 35 steps, 18m49s.
- Go MiMo V2.6 Pro: 27 steps, 22m18s.

The two raw answers are kept in
`.agents/runs/ask/99-opencode-go_deepseek-v4-pro.jsonl` and
`99-opencode-go_mimo-v2.6-pro.jsonl`. The manager collated them below and
checked the cited lines.

Questions:
1. Is each of F-01–F-28 resolved by the text the revision-2 map points to?
2. Did revision 2 add a contradiction?
3. Does any item cover R4 F1 and F6?

**Verdict: fix (narrow).** Both reviewers find all 28 findings resolved. Five
new contradictions were found, each by one reviewer. Both reviewers found the
two R4 gaps.

| Id | Sev | Found by | Where | Problem | Fix |
|---|---|---|---|---|---|
| R4-F1 | high | both | A3.3 (~913), F0k, A3.1 digest (~845), AT22 | No per-file byte cap, file-count cap or depth cap on authored campaign content; no test with an oversize document or tree. | Caps in A3.3/F0k, applied to the read length as `read_capped` does (`crpg-persist/src/file.rs:148`), each a typed `WalkError` naming the path. A total-size cap in A3.1. A `crpg-data` row for the same caps in `load_campaign`. AT22 cases at cap+1 files, cap+1 bytes, depth 129. |
| R4-F6 | medium | both | A1.3 step 5 (~514), A1.2 (~492), X1 (~244), F0b, F15 | Operation handlers run on staged clones with no unit budget and no proof row. A1.2 does not say X3 Rust handlers are trusted and not time-bounded. X1's D17 budgets have no test. | A1.3 proof row (an over-budget handler is refused with the step's code and the authority hash unchanged), owned by F0b. A1.2 states that X3 handlers are trusted and not time-bounded. X1/F15 carry ADR-0005's escape-list tests. |
| NEW-1 | medium | DeepSeek | Order rules exception (~1565) | The exception lets S0b run beside S1, but S1 depends on S0b. | Drop S0b from the exception, or limit it to rows whose next row does not depend on them. |
| NEW-2 | medium | MiMo | A3.6 (~1024–1033), AT14 (~1864), F0l (~1607) | "Opposed when either side regards the other as hostile" is untested in the one-direction case. F0l claims an "AT14 (host half)" that AT14 does not describe. | Add an AT14 case with hostility in one direction only. Describe the host half, or drop it from F0l. |
| NEW-3 | medium | MiMo | A3.5 (~991) vs A3.4 (~946–952) | The default seat plan assumes a start encounter. A campaign whose entry area has only `engage` encounters, or none, has no default. | Define the default for that case, or require `players` there. Add an AT23 case. |
| NEW-4 | low | MiMo | A1.5 (~544) vs A3.6/F0r | "`crpg-ai` … do not move" reads as forbidding F0r's `crpg-ai` step. | Scope the sentence to "do not move onto `Operation`" and cite A3.6. |
| NEW-5 | low | MiMo | A2.2 (~696–702) vs A1.3 | The declared-type check is placed in the handler (step 5), but AT21 says it is refused at step 4. | Pick one step and align AT21. |

MiMo's line map of F-01–F-28 to the revision-2 text is in its raw answer.
DeepSeek's answer agrees on every finding.

## Agent log
- 2026-12-15 (UTC) · claude-code (Opus 5.5, manager) + ADR-0039 revision 2 re-review · Collated two Go reviews into one finding list, so revision 3 fixes a single agreed set alongside the D86 answers.
