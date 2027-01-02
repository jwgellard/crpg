# Decision D118: saves may hold campaign state (T200b)

Date: 2027-01-02. The user approved merging T200b (`b3a98e3a`).

A save is written as checkpoint version 3, with a `campaign` section, only while campaign state is not empty. A host with no campaign state writes version 1 or 2 byte for byte as before, and versions 1 and 2 still load. The merge waits for a green CI run of the batch with T200b in it.

## Agent log
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + D118 · Recorded the user's approval of the save format, so T200b can merge and travel can build on it.
