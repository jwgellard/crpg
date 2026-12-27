# Decision D108: creation data on the ruleset for now, extensible to campaigns

Date: 2026-12-27 (UTC). The user's words: "It should be extensible to in-campaign, but ruleset only is good for now."

1. Creation options, choices, progressions and pre-made heroes (`tasks/T171a2.md`) live on the ruleset only, for now.
2. A campaign must be able to add its own later. F3 therefore finds them by id through one lookup on the compiled definition, and saved answers hold ids only, so a later optional member on the campaign document joins with no break.

Not decided here: the approval of T171a2 as a whole and its amendment to `tasks/T195.md`.

## Agent log
- 2026-12-27 (UTC) · claude-code/opus-5.6 (manager) + D108 · Recorded the user's answer, so F3 keeps the door open for campaign additions.
