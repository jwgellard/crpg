# Decision D98: the T199 contract

Date: 2026-12-25. The user answered each question directly.

1. **`crpgc validate` runs the full check (T199 Decision 1): A.** It runs the same compile the game runs, so campaigns the game cannot start now get errors. Shipped campaigns without a `players` list get one warning and still pass.
2. **`crpg-cli` may depend on `crpg-game` and `crpg-persist` (T199 Decision 2): A.** Workspace libraries only; no outside code.

With both answered, T199 (reviewed and fixed in session 148) is approved as written.

## Agent log
- 2026-12-25 (UTC) · claude-code/opus-5.6 (manager) + D98 · Recorded the user's answers of session 149, so T199a to T199d can be built.
