# Decision D108: T171a2 approved; creation data extensible to campaigns; awards for GMs and owners only

Date: 2026-12-27 (UTC). The user's words: "It should be extensible to in-campaign, but ruleset only is good for now."

1. Creation options, choices, progressions and pre-made heroes (`tasks/T171a2.md`) live on the ruleset only, for now.
2. A campaign must be able to add its own later. F3 therefore finds them by id through one lookup on the compiled definition, and saved answers hold ids only, so a later optional member on the campaign document joins with no break.

3. **T171a2 is approved**, with its amendment to `tasks/T195.md` Reading 5. The user's words: "award XP etc should be server-only. Only players with server permissions should be able to do it, like server owner, GM, etc."
4. So `level.award` and `level.grant` are always refused on the ordinary player channel. A server owner or GM uses them through the separate privileged control protocol (T085), which checks the permission on the host and then acts with the server's authority. T085's contract must carry both operations.

## Agent log
- 2026-12-27 (UTC) · claude-code/opus-5.6 (manager) + D108 · Recorded the user's answer, so F3 keeps the door open for campaign additions.
- 2026-12-27 (UTC) · claude-code/opus-5.6 (manager) + D108 · Added the approval and the GM and owner rule.
