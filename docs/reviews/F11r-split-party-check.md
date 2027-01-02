# F11r split-party check (D120)

The check D120 requires before any part of `tasks/F11r.md` is built. The requirement: in the final
game **one player controls party members who are in different areas at the same time**, separately,
with a loading pause when switching. ADR-0039 F11 plans only for different players in different
areas. The question for each place the slice assumes one area per host or per seat: can F11 extend it
by adding (a new wire version or op kind, a new field, a new call) without giving anything the slice
puts on the wire, in a save or in a capture a new meaning, and without rewriting the slice's host
structure?

Read against: `tasks/F11r.md` at `b0275dba`; ADR-0039 row F11 (`:1836`), A2.1, A2.3, A2.4, GD2, GD10,
AT9c; the code on `mgr/session-175-batch` (`8d2ffe73`), and host v5 sessions on `task/T204r2-impl`.
Line numbers are at `8d2ffe73` unless a branch is named. Nothing was run.

## Verdict
The slice extends. Nothing it puts on the wire, in a save or in a capture needs a new meaning:
the wire gains no area field (identity is an epoch's `NetId`, and the host's view is already keyed
`(area, entity)`), the save gains nothing (A-7 refuses), and capture records keep today's schema
under a reading that holds only for a host that never saves them. Five places would have made F11
rewrite slice structure or guess a meaning (rows 1 and 3–6, verdict **S**). They are changed in
`tasks/F11r.md` by names, one step split out and one sentence. Rows 8–11 also get a rename or a
sentence that fixes a meaning. No change touches the five decisions or their cost. One F11 design question is for the user; it does not block the slice.

## Places
Verdicts: **E** extends as is; **S** slice must change (done in F11r, see "Changes"); **F** F11 must add.

| # | Place | What the slice does (item; code) | How the final game extends it | Verdict | Cost later if left |
|---|---|---|---|---|---|
| 1 | The active area and `set_active` | One `active: Option<Ulid>` (Interface, A-3). Today `held_area` is `areas().next().expect(HELD)` (`host.rs:1067–1069`); `held`, `area_key`, `with_area` (`:1319–1337`) derive from it. T-4 inlined the switch; `set_active` was a separate seam. | `active` becomes the set of running areas. A view switch (no travel) runs the same switch: tick offset, mesh swap, approaches, AI turn. | **S**: one named `switch_active` (A-4a); T-4 and the seam both call it. | F11 extracts the switch from T-4 and re-proves it; two switch paths could drift (S). |
| 2 | The world every site reads | 89 call lines in 16 `src/host` files reach the world through `held()`/`with_area`/`area_key` (T200a). | With one running area at a time: no change. With several: each site takes the area of the session or area it is serving. | **E** (T200a's structure, not the slice's) | Only if F11 runs several areas: a mechanical pass over those sites (M). |
| 3 | The seat's `area` | Was `Session.area: Option<Ulid>`, set at bind, moved by T-6. | A seat's characters span areas; one area is the one it **sees and acts in**. The field is that, not "where the seat is". | **S**: renamed `view`; `away` documented as the seat's own entries per other area. | A name that says "one area per seat" invites F11 to read it as the characters' location; renaming later touches every A-4 site. |
| 4 | Parked seats | A-4: a seat not in the active area is frozen at about a dozen sites (`replication.rs:792–818`, `accept.rs:116`, `:324–334`, `lane1.rs:525`, `transfer.rs:99–114`, `reconnect.rs:164–181`, `pacing.rs:206`, the reads). Nothing is stored; unparking has no step. | The seat a player drives is never parked, since its view runs. Parking stays for areas nobody views; only the test changes (`view` not running). | **S**: one predicate `parked(view)`, the only test at every site. | F11 revisits each site's inline comparison (S), with an S-set review each. |
| 5 | Re-keying control and grants | T-6 (a) set aside all but the actor into `away[from]`, (b) re-key `actor` to `moved`, (c) merge `away[to]` back. Lists are bare `EntityId`s (`host.rs:769`; `DisclosureGrants` `:208–216`) that alias across areas. | A view switch is exactly T-6 without (b): set everything aside, bring the target area's entries back, one snapshot. | **S**: T-6 is `move_view(peer, to, carry, answer)`; `carry: None` is the switch. New test T10 switches back to the waiting hero and forward again with no travel. | F11 re-derives the set-aside and return and their order proofs (S–M, S-set). |
| 6 | Bare ids in host calls | `set_control` (`bindings.rs:495`), `set_grants` (`:396`), `set_fact_grants` (`:320`), `set_position_withheld` (`:264`), `controlled_rows` take bare `EntityId`s. | The embedding sets control in an area the seat is not viewing through a new, area-keyed call. | **S**: A-3a says bare ids name the seat's `view`. | Unstated, a later reader can't tell whether a call after a travel names the old area or the new one. |
| 7 | `NetId` maps and epochs | v3–v5 views key `(area, entity)` (`crpg-net/src/interest.rs:22–37`; `host_v3.rs:277–282`; `resolve.rs:56–63`; v5 `host/v5.rs:177–181` on `task/T204r2-impl`); ids never reused; same epoch across travel (T-6(f)). v1/v2 `Session.map` is bare (`host.rs:771`), but those seats only park. | Each switch mints fresh `NetId`s for the area re-entered; identity across switches is the placement id, the roster key (A2.1), which `controlled_rows` already returns. | **E** | None. F11 keeps view switches to v5+ seats. |
| 8 | The one snapshot | T-6(f): one same-epoch snapshot of the active world, the answer last; `ReplicaWorldV5::apply_snapshot` replaces the replica (`replica_v5.rs:93–95`). | A switch is one same-epoch snapshot of the new view: the "loading pause". | **E**; the cause is renamed `SnapshotCause::AreaChange` so a switch reuses it. | None. |
| 9 | What travel means on the wire | `Operation area.travel` in; stage then `OperationResult [0]` out; no area field. The client sets `area_id()` from its own applied travel (G-3). | A view can move without the seat's own travel (a switch, page travel, a traveller the camera does not follow). The wire then needs an area fact: a new op kind or version. "Same-epoch snapshot = the seat's whole view" and "`[0]` = applied" keep their meanings. | **F**; G-3 now says it is a slice client rule. | S in `crpg-net` and the bridge when F11 adds it. |
| 10 | Capture stream and journal | Records keep `history_start/end`, `processed_tick`, no area (`capture.rs:137–190`); T-8 derives each record's journal from travels. Journals are per area, with no cross-area sequence (A2.3). | Records from a switch or from several running areas can't be derived. F11 adds a tag that may be absent, absent meaning a one-area host. | **F**; T-8 now says its reading holds only for travel-only switching and unsaved captures (A-7; the embedding acknowledges each poll, `crpg-godot/src/core/authority.rs:595–597`). | S schema addition in F11 with an S-set review. No slice capture is ever reread. |
| 11 | Ticking | `server_tick()` = active tick + `tick_offset` (A-3; today `host.rs:1251–1253`); every wire and capture tick reads it. | With frozen or several running areas, the wire tick is the host's. F11 may swap the offset for its own counter with equal values. | **E**; A-3 now says it is the host's tick, never an area's. | None. Without the sentence, a reader could compare it with a journal's world tick. |
| 12 | Pause, clock, turn timer: who advances the area the player is not looking at | Only `active` runs; `paused`, `timer`, `timer_epoch`, `ai_turn`, `engaged`, `approaches` are host-wide (`host.rs:1115–1129`); A-4a empties `approaches` and `ai_turn`; T-1 keeps fights out of travel. | If only viewed areas run, the player's other half waits, as in the slice, and a turn-based fight there waits on its turn. If unviewed areas also run, or in co-op, each field is per area: area A turn-based beside B real-time needs per-area pause and timer, and `HostFacts`/`Clock` are the view's. | **F** (per-area keys once more than one area runs) | M in F11; nothing in the slice moves. See "For the user". |
| 13 | The campaign clock (GD10) | Untouched: rest and travel advance one campaign counter. | One half resting while the other is frozen: F11 (or F17) says whether frozen areas catch up on the campaign clock. | **F** (a rule, no structure) | None in the slice. |
| 14 | The save refusal | A-7: more than one area held → `SeveralAreas`; versions 1–3 untouched. | Checkpoint version 4 holds every area. Which area a seat views is session scope (A2.1), so it is chosen at load, e.g. the area of the party's first roster member. | **E** | None. The slice saves nothing new. |
| 15 | The client's single replica | One `ReplicaWorldV5` per session (`replica_v5.rs:28–42`), reset by the snapshot; `controlled()` rebuilt after travel (G-3). | One replica of the view is enough with a loading pause. The party panel for characters out of view needs a per-seat party fact (placement, area, a few values): a new op kind, the natural home T203/T205. | **F** | S–M in F11 or T205. |
| 16 | T204r4's fight release per area | `release_due` is one host-wide flag; `release_fight` acts on the held world (T204r R-2; not yet built). T-1 refuses travel while an ended fight is unreleased, so no switch happens while a release is due. | A switch while A's ended fight waits for release would release in the wrong area. F11 keys the flag by area, or refuses a switch while it is set. | **F**; the manager may let T204r4 store the area the release is due in (XS now). | S later. |
| 17 | The read-only hero lookup | `controlled_rows(peer)`: `(NetId, placement)` of the view's controlled entities (Decision 3). | Out-of-view characters come from the party fact (row 15); the temporary read is retired by T203/T205 as planned. | **E** | None beyond row 15. |
| 18 | AI, exits, adding areas, meshes | A-5 runs AI only in `entry`; A-1 refuses `add_area` after bind; `exits` is host state; `nav` plus `parked_nav` are swapped. | AI lists per area; areas added at run time (GD2) with A-1's after-bind refusal dropped, which only adds; one mesh map keyed by area. | **E** | S each in F11; all host state, never saved. |

## Changes made to `tasks/F11r.md`
- Reading 6: the split-party door and its four names.
- Interface: `Session.view` (was `area`), `away` as per-area entries; `parked`, `switch_active`,
  `set_active` (= `switch_active`); `SnapshotCause::AreaChange` (was `Travel`); `move_view` in
  `host/travel.rs`.
- A-3: `server_tick()` is the host's tick, not an area's. A-3a: bare ids name the view.
- A-4: every site asks `parked`. A-4a: `switch_active`, with no session, record or frame.
- T-4 is `switch_active` plus the placement; T-5 uses `view`; T-6 is `move_view(.., Some((actor,
  moved)), Some(seq))`, where `carry: None` sets every entry aside and `answer: None` moves no
  `next_new_seq`.
- T-8: the untagged reading is limited, and the tag F11 adds may be absent. G-3: a slice client rule.
- Tests: A4 also checks `approaches`; new **T10 `view_switch_seam`**. Parts table, status, Out of
  scope and the agent log are updated. Owns do not move: `host.rs`/`host/areas.rs` belong to F11r1
  and `host/travel.rs` to F11r2.

## For the user
**While you play one half of a split party, what happens in the area of the other half?**
- **A** (recommended): it waits, frozen, until you switch back (with the loading pause). A fight
  there waits on its turn. In co-op, each player's area runs because that player is looking at it.
  The rule is "an area runs while a player is looking at it". It is the slice's behaviour and the
  least work for F11.
- **B**: it keeps running while you are away. Time passes there and a fight could start without
  you, so the game needs a rule for that (pause everything, or pull you there). Each area needs its
  own pause, turn timer and AI state, about M more in F11.

This does not block F11r. F11 is built to whichever you choose.

## Draft for ADR-0039 (applied 2027-01-02, D121: option A)
**A2.4, new paragraph, "One seat across areas (D120)":** A seat's controlled characters may be in
different areas at once. A seat has one *view*: the area it sees and acts in. Its control,
disclosure and fact grants are kept per area, and only its view's are live. Bare `EntityId`s in a
seat's lists and host calls name its view's entities; a call for another area is keyed by area.
A *view switch* is a host-decided request, answered like travel: the target area's entries become
live, and the seat gets one snapshot of that area under the same epoch. The loading pause is the
switch. A travel moves the view with the traveller unless the request says otherwise. An area
runs while a seat views it [or: while any character is in it, per the user's answer]. The host
tick on the wire and in capture is the host's, not an area's. A seat's view is session scope
(A2.1): it is not saved, and on load a seat views the area of its first roster member. Once an area
can change other than by a seat's own travel, capture records carry their journal's area (absent
meaning a one-area host), and the wire carries the view's area when it changes. Identity across
areas is the placement id (the roster key), never a `NetId` or an `EntityId`. Test (AT9d): one
seat controls two characters in two areas; it switches its view to the other and back; each time
it controls exactly its view's characters under new `NetId`s, in the same epoch, and no journal
changes through the switch.

**Row F11, appended to its scope:** "; one seat whose characters span areas (D120): per-area seat
lists, the view switch, per-area pause, turn-timer, AI, approach and fight-release state for every
running area, the capture area tag, the area fact on the wire, and a party fact for characters out
of view (with T205). AT9d". Add AT9d to the test table (A2.4, F11).

## Agent log
- 2027-01-02 (UTC) · claude-code/opus-5.5 (architect) + D120 · Checked each one-area assumption of F11r against the code and ADR-0039 for one player controlling characters in several areas, because the user approved travel only on that condition; recorded the verdicts, the contract changes, one question for the user and an ADR draft.
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + D121 · Marked the ADR draft as applied, because the user chose option A.
