# Decision D120: the first travel slice, and a split party in the final game

Date: 2027-01-02. The user's answers on `tasks/F11r.md` (`b0275dba`): option A for all five decisions.

1. One hero travels; the other waits in the first area. **Condition, in the user's words:** "the final game should actually allow party members to be split between maps and seperately controllable, obviously with some load between. For now, the recommended option is good but it MUST be extensible."
2. The second area goes into the rest demo.
3. A host with a second area loaded refuses to save.
4. Other seats in the first area are frozen while the player is away.
5. The client finds its hero through the temporary read-only call into the host.

## What the condition requires
- **The final game:** one player controls party members who are in different areas at the same time. A loading pause when switching between them is acceptable. ADR-0039's F11 plans only for different players in different areas ("co-op players in different areas"), so this is a new requirement on F11: one seat whose controlled characters span areas.
- **The first slice:** no part of F11r is built until its contract has been checked against this. The check names each place where the slice assumes one area per host or per seat (the active area, the seat's `area`, parked seats, re-keying control, the one snapshot, the save refusal, the client's single replica), and says how F11 extends it without a new wire format or a rewrite. Where it cannot, the slice changes. If a change alters a decision or its cost, it comes back to the user.

## Agent log
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + D120 · Recorded the user's answers and the split-party requirement, because the travel plan had no place for one player in two areas.
