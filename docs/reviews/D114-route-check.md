# D114 route check: what resting and travel in the real client need

Date: 2027-01-02. Read from the code and contracts at `13f13d48`; nothing was run. The approved
contracts keep their text; a slice that changes one needs the user's approval first.

## Result
Resting needs far less than the D114 list. Travel needs something the list leaves out: row F11.

| Item | Rest | Travel | Why |
|---|---|---|---|
| T171b1a | no | no | checks passed; lands because it is done |
| T171b1b to k | after | after | `rest.take` already refreshes `on_rest` pools with no catalog (`operation/builtins.rs`, `rest_run`); b to k add healing, costs, the clock, equipment |
| T191b, T191c | after | after | page-called operations; T200a and b do not need them |
| T200a, T200b | no | **yes** | the host must hold a `Campaign` and save its state. T200's "after T171b1" is an order about shared files, not a need |
| T200c to f | after | check in F11's contract | page pass, quests, the attach gate |
| T203a | **yes** | **yes** | done: the intent, the result, the v4 wrap |
| T203b to d | after | after | odds preview, offers, labels, declared facts |
| T203e | **slice** | **slice** | client gate and replica, over T203a's ops only |
| T204 | **slice** | **slice** | bind a v5 session, admit `Operation`, answer with a result; no offers, previews or tables |
| F11 | no | **slice** | second loaded area, the seat re-keyed to the traveller's new id, captures across a travel, the client changing area. Its listed needs (F4, T068, F0c-2d) are to be checked by its contract |
| Close an ended fight | **yes** | **yes** | added after the first check: the host never releases an encounter, so `rest.take` always answers `rest.in_encounter` (`tasks/T204r.md`, D115) |
| Bridge | **yes** | **yes** | `crpg-godot` opens v5; a rest and a travel control |
| Demo data | **yes** | **yes** | no committed campaign has an `on_rest` pool or a second area |

## Order
1. Rest: T203e slice, T204 slice, bridge, an `on_rest` pool in the demo.
2. Travel: T200a and T200b (may start at once), the F11 slice, a second demo area.
3. Then the rest of T171b1 (b to k), so that resting also heals and costs time, and what the table marks "after".

## Limits of the first playable rest
It refills pools marked for that rest. It does not heal, cost anything or move time; that is T171b1i.

## Agent log
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + D114 · Recorded which parts the playable step needs, because D114 asked for this check before the next wave.
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + correction · Added the fight-release row, because the first check missed it.
