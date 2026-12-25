# Decision D97: the T190 and T196 contracts

Date: 2026-12-25. The user answered each question directly.

1. **Save fingerprint (T196 Decision 1): A.** A save made by a server that runs a campaign records the content digest; loading it against edited content is refused. Old saves still load. This is a save format change (S-set, T196e).
2. **`demo/adventure`'s opening (T196 Decision 2): B, today's opening stays.** An encounter with an `engage` rule and no other opening starts in real time at `start`; ADR-0039 A3.4 gets a dated note.
3. **Empty seats (T196 Decision 4): A.** A seat nobody has joined stands idle; the AI plays only creatures no seat names.
4. **T190 and T196 are approved as written.** That includes the dedicated server's new config and invitation format (T196 Decision 3 A) and the `crpg-server` to `crpg-game` edge (T196 Decision 5 A).

## Agent log
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + D97 · Recorded the user's answers of session 148, so the T190 and T196 parts can be built and later contracts can cite them.
