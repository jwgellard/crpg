# Decision D87: the first eight ADR-0039 contracts

Status: **answered 2026-12-18** (session 130): Q1 and Q2 approved as
recommended; Q3 T187 (b) and T192 (a) as recommended; **T186 Q1 (b): a seat
may control no creature** (against the recommendation; T186 B-3 rule (5) withdrawn).

ADR-0039 was accepted on 2026-12-17. Its first runnable follow-on contracts
are written and reviewed; each review's findings are fixed. They wait on the
user's approval (H-approval) before any code starts. Contracts are on
`mgr/session-126-batch`.

| Task | ADR row | Crate(s) | What it does, plainly | Review |
|---|---|---|---|---|
| T174 | S0a | `crpg-server` tests | The server's "forbidden words" test reads every source file, not a fixed list of eleven, so new files after the host split are checked too. | Go DeepSeek Flash: fix → fixed |
| T175 | S0b | `crpg-sim` tests | Three sim tests that scan one file read a directory instead, so the combat split (S1) cannot silently shrink what they check. | Go DeepSeek Flash: fix → fixed |
| T176 | F0x | `crpg-server` | Until the one-bootstrap work (F0l) lands, the dedicated server says `pages=unbound` at start and refuses a save with quest progress unless `--unbound-pages` is passed, so pages are never dropped silently. | Go DeepSeek Flash: fix → fixed |
| T192 | F0k | `crpg-persist` | One campaign-folder reader, with size, count and depth limits, to replace the two private copies in the Godot client and the CLI. | free DeepSeek: fix → fixed |
| T186 | F0p | `crpg-data` (+ `crpg-edit`), schema change | Campaigns can list player seats (who controls which creatures), and a variable can be marked for replication; seat-plan warnings. | Claude Sonnet: fix → fixed |
| T187 | F0q | `crpg-data`, `crpg-script` (+ `crpg-edit`) | The editor knows which page actions the engine can actually run, and warns about content that is valid but never runs (`not_executed`). | Go DeepSeek Flash: fix → fixed |
| T188 | F0s | `crpg-data` (+ `crpg-edit`) | The loader refuses campaigns past fixed size limits before parsing them. | Go DeepSeek Flash: fix → fixed |
| T189 | F13a | `crpg-data` (+ `crpg-edit`, `crpg-cli`), new schema | A new document type, `crpg.actions/1`, where a game declares its own actions, checks and operations, for the later Rust extension API and Lua. | Claude Sonnet: fix → fixed |

## Q1. Approve the eight contracts?

Recommendation: **yes, all eight**, with the answers below. T186 and T189
change schemas (S-set): on approval they are implemented by a Claude
implementer and reviewed by Claude.

## Q2. ADR corrections the contracts need (approve with Q1)

Each contract lists these under "Manager edits this contract implies". If
approved, the manager adds dated notes to ADR-0039; no earlier text changes.

1. **New warnings go in a new pass, `validate_runnable`, not `validate`**
   (T186, T187; A3.5, A3.8, AT12a, AT23). Why: the Godot client, `crpgc play`,
   `demo` and the testkit refuse a campaign on *any* finding, warnings included,
   and the seat warning would fire on every shipped campaign. F0j-1 and F0n call
   the new pass. Recommendation: approve.
2. **The walker's entry limit names the over-full folder, not the file past
   the limit** (T192; A3.3). Why: a listing cut short to keep memory bounded has
   no sorted order to pick that file from. Recommendation: approve.
3. **The walker's error carries a little more detail** (T192; A3.3): the
   I/O error's kind and the path of a classifier failure, because the CLI and
   client messages it replaces are pinned and need them. Recommendation: approve.
4. **A creature placed in two player seats fails to load** rather than being
   a `validate` finding (T186; A3.5). Recommendation: approve.
5. **Ten more "never runs" warning rows than A3.8 lists, and no row for
   "tags as rule input"** (T187; A3.8). Each extra row is deleted when its
   owning task wires the feature up. Recommendation: approve.
6. **The operation-id grammar moves from F0b to F0q** (T187), because T189's
   checks need it first. Recommendation: approve.
7. **Who adds the "custom trigger is declared" check** (T189; X5, F14, F15).
   Recommendation: approve as the contract words it.

## Q3. Product questions

| # | Question | Options | Recommendation |
|---|---|---|---|
| T186 Q1 | May a player seat control no creature at first (a game-master or spectator seat)? | (a) No for now: every seat controls at least one creature; (b) yes | **(a)**: the party-roster work (F10) can allow it later without breaking content. |
| T187 Q1 | Where does an event page go when the author writes it with `on` and no area? Today it is saved where it never runs (T172 audit finding 3); T187 now warns about it. | (a) Only warn; (b) put it in the entry area's triggers, as a later `crpg-edit` task; (c) refuse | **(b)**: the page runs where the author expects, and the warning covers old content. |
| T192 Q1 | The CLI's `migrate` and `fmt` need the list of files the walker saw, to refuse rewriting onto a hard-linked ignored file. Add a second entry point, `walk_campaign_with_paths`? | (a) Yes; (b) no, and F0n finds another way | **(a)**: without it the CLI's private walker cannot be deleted. |

## Order notes (no decision needed)

- T176 (F0x) adds one method to `host.rs`, so it runs before the host split
  F0d-1 (T177) starts or after it merges, not beside it.
- Each `crpg-edit` part merges in the same batch as its `crpg-data` part
  (`diagnostic_hint` is an exhaustive match).

## Agent log

- 2026-12-17 (UTC) · claude-code/opus-5.5 (manager) + S129 · Drafted the approval batch for the first eight ADR-0039 contracts, with their ADR corrections and three product questions, each with a recommendation, so the user can approve them in one pass.
- 2026-12-18 (UTC) · claude-code/opus-5.5 (manager) + D87 · Recorded the user's answers: all eight contracts and the seven ADR notes approved, and T186 Q1 answered (b) against the recommendation.
