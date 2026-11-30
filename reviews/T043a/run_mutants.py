#!/usr/bin/env python3
"""Mutant driver for T043a (crates/crpg-server rate/queue policy, MR1-MR7).

Applies one mutant at a time by exact text replacement (CRLF-aware), runs the
crate's tests with CARGO_INCREMENTAL=0, records one JSON line per mutant in
results.jsonl and restores the original bytes in a `finally`.

Each mutant runs the fast command first; a mutant the fast command does not
kill is re-run on the full command (a failure that is only the known T147
host_quic flake is re-run once) before it is called a survivor.

usage: run_mutants.py [--check] [--baseline] [ids...]
       --check     applies every anchor without cargo (no results written).
       --baseline  runs the unmutated tree on the fast and full commands.
       no ids:     all rows, in table order.
"""
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "reviews/T043a/results.jsonl"
TIMEOUT = 900
DUMP = os.environ.get("MUTANT_DUMP")
BASE = ["cargo", "test", "-p", "crpg-server", "--locked", "-j", "2", "--no-fail-fast"]
FAST = BASE + ["--test", "host_rate_policy", "--test", "host_quic_move"]
FULLCMD = BASE
FLAKE = "quic_admitted_schedule_matches_in_memory"

HS = "crates/crpg-server/src/host.rs"
QS = "crates/crpg-server/src/quic.rs"

M = {}
_n = [0]


def m(desc, item, named, edits):
    _n[0] += 1
    M["MR%01d" % _n[0]] = (desc, item, named, edits)


# ---- R1: the lane-0 frame bucket's refill -----------------------------------
FRAMES = ("            intent_frames: TokenBucket::new(\n"
          "                u64::from(self.rates.burst_frames),\n"
          "                u64::from(self.rates.frames_per_sec),\n"
          "            ),\n")
m("lane-0 frame bucket built with `burst_frames` as its refill", "RP1",
  "lane0_frames_refill_at_40_per_second",
  [(HS, FRAMES, FRAMES.replace(
      "                u64::from(self.rates.frames_per_sec),\n",
      "                u64::from(self.rates.burst_frames),\n", 1))])

# ---- R2: the lane-0 byte bucket's refill ------------------------------------
BYTES = ("            intent_bytes: TokenBucket::new(\n"
         "                u64::from(self.rates.burst_bytes),\n"
         "                u64::from(self.rates.bytes_per_sec),\n"
         "            ),\n")
m("lane-0 byte bucket built with `burst_bytes` as its refill", "RP2",
  "lane0_bytes_refill_at_64_kib_per_second",
  [(HS, BYTES, BYTES.replace(
      "                u64::from(self.rates.bytes_per_sec),\n",
      "                u64::from(self.rates.burst_bytes),\n", 1))])

# ---- R3/R4: the per-peer byte room clause in `ingest` -----------------------
ROOM = ("        if session.ingress_frames + 1 > caps.per_peer_frames\n"
        "            || session.ingress_bytes + bytes.len() > caps.per_peer_bytes\n"
        "            || self.ingress.len() + 1 > caps.host_frames\n"
        "            || self.ingress_bytes + bytes.len() > caps.host_bytes\n"
        "        {\n"
        "            return refuse(RejectionCode::QueueFull);\n"
        "        }\n")
m("`ingest`'s per-peer byte clause removed", "RP3",
  "lane0_byte_room_refuses_before_frame_room",
  [(HS, ROOM, ROOM.replace(
      "            || session.ingress_bytes + bytes.len() > caps.per_peer_bytes\n",
      "", 1))])
m("`ingest`'s per-peer byte clause `>` -> `>=`", "RP3",
  "lane0_byte_room_refuses_before_frame_room",
  [(HS, ROOM, ROOM.replace(
      "session.ingress_bytes + bytes.len() > caps.per_peer_bytes",
      "session.ingress_bytes + bytes.len() >= caps.per_peer_bytes", 1))])

# ---- R4: the size check before the room check -------------------------------
ORDER = ("        if bytes.len() > MAX_INTENT_FRAME_BYTES {\n"
         "            return refuse(RejectionCode::FrameTooLarge);\n"
         "        }\n"
         "        let caps = self.ingress_caps;\n"
         "        if session.ingress_frames + 1 > caps.per_peer_frames\n"
         "            || session.ingress_bytes + bytes.len() > caps.per_peer_bytes\n"
         "            || self.ingress.len() + 1 > caps.host_frames\n"
         "            || self.ingress_bytes + bytes.len() > caps.host_bytes\n"
         "        {\n"
         "            return refuse(RejectionCode::QueueFull);\n"
         "        }\n")
SIZE_BLOCK = ("        if bytes.len() > MAX_INTENT_FRAME_BYTES {\n"
              "            return refuse(RejectionCode::FrameTooLarge);\n"
              "        }\n")
ROOM_BLOCK = ("        let caps = self.ingress_caps;\n"
              "        if session.ingress_frames + 1 > caps.per_peer_frames\n"
              "            || session.ingress_bytes + bytes.len() > caps.per_peer_bytes\n"
              "            || self.ingress.len() + 1 > caps.host_frames\n"
              "            || self.ingress_bytes + bytes.len() > caps.host_bytes\n"
              "        {\n"
              "            return refuse(RejectionCode::QueueFull);\n"
              "        }\n")
m("`ingest`'s size check moved after the room check", "RP4",
  "lane0_size_cap_precedes_queue_room",
  [(HS, ORDER, ROOM_BLOCK + SIZE_BLOCK)])

# ---- R5: the QUIC lane-1 hold and drop arms ---------------------------------
HOLD = ("            MoveAdmission::Refused {\n"
        "                code: CodeV3::QueueFull,\n"
        "                ..\n"
        "            } => Disposition::Hold,\n")
m("QUIC lane-1 hold arm also matches `RateLimited`", "q12",
  "q12_rate_limited_moves_are_dropped_not_held",
  [(QS, HOLD, HOLD.replace(
      "            } => Disposition::Hold,\n",
      "            }\n"
      "            | MoveAdmission::Refused {\n"
      "                code: CodeV3::RateLimited,\n"
      "                ..\n"
      "            } => Disposition::Hold,\n", 1))])
DROP = ("            MoveAdmission::Refused { .. } => {\n"
        "                report.lane1_refused += 1;\n"
        "                Disposition::Continue\n"
        "            }\n")
m("QUIC lane-1 `RateLimited` counted but the frame fenced", "q12",
  "q12_rate_limited_moves_are_dropped_not_held",
  [(QS, DROP, DROP.replace(
      "                Disposition::Continue\n",
      "                self.fence(conn, FenceCause::EpochClosed, Some(report));\n"
      "                Disposition::Stop\n", 1))])
FILES = sorted({e[0] for _, _, _, edits in M.values() for e in edits})


def read_originals():
    return {name: (ROOT / name).read_bytes() for name in FILES}


def apply(originals, edits):
    out = {}
    for name, old, new in edits:
        src = out.get(name, originals[name])
        crlf = b"\r\n" in src
        text = src.decode("utf-8")
        if crlf:
            old = old.replace("\n", "\r\n")
            new = new.replace("\n", "\r\n")
        count = text.count(old)
        if count != 1:
            raise ValueError(f"{name}: anchor matched {count} times: {old[:70]!r}")
        out[name] = text.replace(old, new, 1).encode("utf-8")
    return out


def run_cargo(cmd):
    env = dict(os.environ, CARGO_INCREMENTAL="0")
    p = subprocess.Popen(cmd, cwd=ROOT, env=env, stdout=subprocess.PIPE,
                         stderr=subprocess.STDOUT, text=True, encoding="utf-8",
                         errors="replace")
    try:
        out, _ = p.communicate(timeout=TIMEOUT)
        return p.returncode, out, False
    except subprocess.TimeoutExpired:
        p.kill()
        try:
            out, _ = p.communicate(timeout=30)
        except Exception:
            out = ""
        return -1, out, True


def classify(rc, out, timed_out):
    if timed_out:
        return "killed", ["<timeout>"]
    if "could not compile" in out or any(ln.startswith("error[") for ln in out.splitlines()):
        return "compile-error", []
    if "test result:" not in out:
        return "compile-error", []
    failed = [ln.split()[1] for ln in out.splitlines()
              if ln.startswith("test ") and ln.rstrip().endswith("FAILED")]
    if rc == 0 and not failed:
        return "survived", []
    return "killed", failed


def run_full():
    """Full command; a failure that is only the T147 flake is re-run once."""
    rc, out, to = run_cargo(FULLCMD)
    status, failed = classify(rc, out, to)
    if status == "killed" and failed and all(FLAKE in f for f in failed):
        rc, out, to = run_cargo(FULLCMD)
        status, failed = classify(rc, out, to)
        return status, failed, out, True
    return status, failed, out, False


def main():
    args = sys.argv[1:]
    check = "--check" in args
    baseline = "--baseline" in args
    ids = [a for a in args if not a.startswith("--")] or list(M)
    originals = read_originals()
    if baseline:
        rc, out, to = run_cargo(FAST)
        status, failed = classify(rc, out, to)
        tail = [ln for ln in out.splitlines() if "test result" in ln]
        print("baseline fast", "pass" if status == "survived" else status, "rc", rc, failed,
              len(tail), "result lines", flush=True)
        if status != "survived":
            print("BASELINE FAST FAILED; stopping", flush=True)
            for ln in out.splitlines():
                if "FAILED" in ln or "test result" in ln or ln.startswith("error"):
                    print(ln, flush=True)
            return
        status, failed, out, rerun = run_full()
        tail = [ln for ln in out.splitlines() if "test result" in ln]
        print("baseline full", "pass" if status == "survived" else status, failed,
              "flake-rerun" if rerun else "", len(tail), "result lines", flush=True)
        if status != "survived":
            print("BASELINE FULL FAILED; stopping", flush=True)
            for ln in out.splitlines():
                if "FAILED" in ln or "test result" in ln or ln.startswith("error"):
                    print(ln, flush=True)
        return
    lines = {}
    if not check:
        OUT.parent.mkdir(parents=True, exist_ok=True)
        if OUT.exists():
            for line in OUT.read_text(encoding="utf-8").splitlines():
                if line.strip():
                    lines[json.loads(line)["id"]] = line
        for mid in ids:
            lines.pop(mid, None)

    def flush():
        OUT.write_text("".join(lines[mid] + "\n" for mid in M if mid in lines),
                       encoding="utf-8")

    try:
        for mid in ids:
            desc, item, named, edits = M[mid]
            rec = {"id": mid, "desc": desc, "contract": item, "named": named,
                   "edits": [{"file": f, "old": o, "new": n} for f, o, n in edits]}
            t0 = time.time()
            try:
                mutated = apply(originals, edits)
            except ValueError as e:
                rec.update(status="anchor-error", detail=str(e))
                print(mid, "anchor-error", e, flush=True)
                if not check:
                    lines[mid] = json.dumps(rec)
                    flush()
                continue
            if check:
                print(mid, "anchor-ok", desc, flush=True)
                continue
            out = ""
            try:
                for name, data in mutated.items():
                    (ROOT / name).write_bytes(data)
                rc, out, to = run_cargo(FAST)
                status, failed = classify(rc, out, to)
                rec["fast"] = status
                if status == "survived":
                    fstatus, ffailed, fout, rerun = run_full()
                    rec["full"] = fstatus
                    rec["flake_rerun"] = rerun
                    out += "\n=== FULL ===\n" + fout
                    status, failed = fstatus, ffailed
            finally:
                for name in mutated:
                    (ROOT / name).write_bytes(originals[name])
            if DUMP:
                Path(DUMP).mkdir(parents=True, exist_ok=True)
                (Path(DUMP) / f"{mid}.cargo.log").write_text(out, encoding="utf-8")
            rec.update(status=status, failed_tests=failed,
                       named_killer=any(named in f for f in failed),
                       seconds=round(time.time() - t0, 1))
            if status == "compile-error":
                rec["detail"] = [ln for ln in out.splitlines() if ln.startswith("error")][:3]
            if status == "survived":
                rec["class"] = "UNCLASSIFIED"
            lines[mid] = json.dumps(rec)
            flush()
            print(mid, status, failed, "named" if rec["named_killer"] else "", flush=True)
    finally:
        for name, data in originals.items():
            (ROOT / name).write_bytes(data)


if __name__ == "__main__":
    main()
