# Decision D83: the H-proto walkthrough of the editor prototype (T102)

Status: **answered** (the user, 2026-12-01). ADR-0038 §R records the
design changes. The user then **accepted ADR-0038** (H-accept), with T101's
Q1–Q5 as recommended.

## What the user found (walkthrough of F1–F17)
- "Mostly looks good."
- **Flow 2, Properties:** placements shown as a text list ("Tree, Hero") are
  not good enough. They need a custom panel, taking inspiration from other
  editors.
- **Conversations:** maybe some form of visual scripting.
- **Quests:** the "Completed when" row seems odd. Authors should define
  event hooks that move quests forward and complete them. One author may want
  WoW-like accept and hand-in, while another wants quests that just show up.
- **Principle:** the underlying functionality must be strong and must not
  depend on the UI. The UI and UX must be able to change over a lifetime of
  potentially years.

## Answers
- **D83a, UI-independence:** adopted as ADR-0038 R1 (it strengthens P4), and
  editor-only data goes in sidecar files the game never reads (R7).
- **D83b, placements panel:** a custom panel (outliner), with custom panels
  allowed in general when a contract records the reason (R2).
- **D83c, dialogue:** **a node-graph view in M6** on Godot's `GraphEdit`,
  with no data change; event pages stay pages until M8 (R3).
- **D83d, quests:** **events drive quests.** The user asked: "Why would
  conditions be useful? Can't anything done by a condition be done by an
  event hook?" Yes, given three things: checks on hooks, an
  "enters state" hook, and an event for every authorable change (R4(c)–(e)).
  Quest moves therefore lose their conditions, quest styles are templates,
  and the engine knows only states and moves (R4).
- **D83e, objectives and counters:** not in M6; a later task adds them
  (R4(h)).
- **D83f, per-placement overrides:** **typed, any field**, with "differs
  from" and Revert in the panel (R5).
- **D83g, hook subjects:** **all three in M6**: a placement, any of a kind,
  or a tag (R6).
- **D83h, Play from here:** **yes, in M6.** Test setups go through the
  authoritative server path and are refused by a dedicated server unless its
  host enables them (R9).
- Also included without a question: hooks are shown on each object's and
  quest's tab (R8), and a Variables explorer group is added (R10).

## Agent log
- 2026-12-01 (UTC) · claude-code/opus-5.5 + D83 H-proto walkthrough · Recorded the user's walkthrough findings and answers so ADR-0038 §R and the M6 contracts can cite them.
- 2026-12-01 (UTC) · claude-code/opus-5.5 + D83 H-accept · Recorded the user's acceptance of the revised ADR-0038.
