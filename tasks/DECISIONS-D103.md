# Decision D103: CRPG Atlas Phase 1c and 1d

Date: 2026-12-26. The user approved both open Atlas questions in session 153.

- **T222 (1c, browser): npm approved.** The browser may use npm packages (React Flow and ELK, the stack the T219 spike confirmed from the user's browser timings) under `tools/crpg-atlas/` only, bundled for offline use. They are build-time tooling for the Atlas browser; no engine crate, `Cargo.toml` or `Cargo.lock` changes. Any package beyond React Flow, ELK and what bundling them needs comes back to the user.
- **T223 (1d, measurement): approved at under $2 of Go quota.** The estimate: 3 finished tasks × 2 conditions (with and without the Atlas) × 2 repeats = 12 DeepSeek V4.1 Flash runs at about $0.08, plus about $0.40 if Muse Spark is the second model. Stop and ask if the batch would pass $2.

## Agent log
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + D103 · Recorded the user's approval of the Atlas browser's npm packages and the measurement budget, so T222 and T223 are unblocked.
