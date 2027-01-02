# D111 — `Document` stores its ruleset in a `Box` (T230)

Date: 2026-12-29. Decided by the user.

T171a3 part b made clippy's `large_enum_variant` fire on `crpg_data::Document`: `Ruleset` is
592 bytes and the next largest variant, `Ability`, 384. The options were an `#[allow]` on the enum
(with or without a size test) and boxing the variant. The manager recommended the `#[allow]` with a
size test; **the user chose the `Box`**, because silencing a warning is a poor long-term habit.

- **T230**, before the rest of T171a3: `Document::Ruleset(Box<Ruleset>)`. It crosses crates by
  nature (a public variant's type), so one task edits them all; behaviour, file format, schemas and
  goldens stay the same.
- T171a3 Reading 12's "no `Box` is authorised" is superseded for the `Ruleset` variant only. If the
  lint fires on another variant or enum, a worker still stops and reports.

## Agent log
- 2026-12-29 (UTC) · claude-code/opus-5.6 (manager) + user decision · Recorded the user's choice and what it changes in T171a3.
