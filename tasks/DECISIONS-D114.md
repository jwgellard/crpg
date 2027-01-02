# D114 — resting and travel in the real client come first

Date: 2027-01-02. Decided by the user.

Resting and travel become playable in the Godot client before items in fights (T171b4), character
creation and levelling (T171b3) are built. The order: what T200 needs (T171b1, T191b, T191c), T200,
protocol v5 (T203b to T203e), the host's v5 sessions (T204), then a thin bridge in `crpg-godot` with
rest and travel controls in the demo scene.

- No single-player shortcut past the protocol: the client sends a request, the server decides.
- No new dependency; only `crpg-godot` depends on Godot. The bridge contract still goes to the user.
- T197 and T198 (the Godot client on the shared definition) may run beside this.

## Agent log
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + user answer · Recorded the order, so the next wave is planned from it.
