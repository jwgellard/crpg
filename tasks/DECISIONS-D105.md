# Decision D105: the next CRPG Atlas measurement

Date: 2026-12-26 (UTC). T223 (`docs/architecture-explorer/measurement.md`) found that no assisted worker called the Atlas, so it measured an unused brief line. The user took the recommended option.

1. **Pre-answered brief (A).** `brief.py` runs the Atlas queries (`where`, `deps`, `tests`) for the names a contract's Interface and Owns sections list and pastes the answers, at most about 40 lines, into the brief; then T223's three tasks rerun in two arms, two repeats each (12 Go DeepSeek V4.1 Flash runs, about $1, inside D103's $2). Row T229. The T185 brief's date line is fixed first.

## Agent log
- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + D105 · Recorded the user's choice of a pre-answered brief for the second Atlas measurement, so T229 can be contracted and run.
