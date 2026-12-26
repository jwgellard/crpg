"""Start rust-analyzer on a repo, wait until quiescent, report timing/status.

usage: python -I ra_load.py <repo> <target_dir> [--features a,b]
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from lsp_client import RustAnalyzer  # noqa: E402


def main():
    repo, target = sys.argv[1], sys.argv[2]
    opts = {}
    if "--features" in sys.argv:
        opts = {"cargo": {"features": sys.argv[sys.argv.index("--features") + 1].split(",")}}
    t0 = time.time()
    ra = RustAnalyzer(repo, target, opts)
    init = ra.initialize()
    print("initialize ok", json.dumps(init.get("serverInfo")), round(time.time() - t0, 1), "s")
    ra.wait_quiescent()
    print("quiescent after", round(time.time() - t0, 1), "s")
    for ts, s in ra.status_log[-3:]:
        print("status", s)
    print("stderr tail:", ra.stderr_lines[-5:])
    ra.shutdown()


if __name__ == "__main__":
    main()
