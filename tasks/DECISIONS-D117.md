# D117 — GitHub's build machines also check task branches

Date: 2027-01-02. Decided by the user.

`.github/workflows/ci.yml` also runs on a push to a branch named `ci/**`. The manager pushes a task
branch's head there (`git push origin task/X:refs/heads/ci/X`) to get the whole-workspace gates on Windows and
Linux without a pull request, and deletes the `ci/` copy afterwards. Small edit-and-test builds stay
local. Hosted runners only; no self-hosted runner, no secret, no new action.

Offered for later: the user's desktop as a second build machine over SSH. Nothing is set up.

## Agent log
- 2027-01-02 (UTC) · claude-code/opus-5.6 (manager) + user answer · Recorded the approval, because workflow files are protected and only one local build fits at a time.
