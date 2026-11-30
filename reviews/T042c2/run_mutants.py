#!/usr/bin/env python3
"""Mutant driver for T042c2 (crates/crpg-godot: the 53 fence, the v4 0x82 route, BR-8).

Applies one mutant at a time by exact text replacement (CRLF-aware), runs the
crate's hostile tests with CARGO_INCREMENTAL=0, records one JSON line per
mutant in results.jsonl and restores the original bytes in a `finally`.

Each mutant runs the fast command first; a mutant the fast command does not
kill is re-run on the full command before it is called a survivor.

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
OUT = ROOT / "reviews/T042c2/results.jsonl"
TIMEOUT = 900
DUMP = os.environ.get("MUTANT_DUMP")
BASE = ["cargo", "test", "-p", "crpg-godot", "--locked", "-j", "2", "--no-fail-fast"]
FAST = BASE + ["--lib", "hostile"]
FULLCMD = BASE

CLIENT = "crates/crpg-godot/src/core/client.rs"
MOD = "crates/crpg-godot/src/core/mod.rs"
ERRORS = "crates/crpg-godot/src/core/errors.rs"
V4 = "crates/crpg-godot/src/core/client_v4.rs"
AUTH = "crates/crpg-godot/src/core/authority.rs"

M = {}
_n = [0]


def m(killer, desc, item, edits):
    _n[0] += 1
    M["MG%d" % _n[0]] = (killer, desc, item, edits)


APPLY = ("            self.replica.apply_delta(&frame).map_err(|error| Fault {\n"
         "                code: BridgeCode::ReplicaRejected,\n"
         "                detail: error.to_string(),\n"
         "            })?;\n")
FAIL = ("            self.last_error = if fault.detail.is_empty() {\n"
        "                fault.code.name().to_string()\n"
        "            } else {\n"
        "                format!(\"{}: {}\", fault.code.name(), fault.detail)\n"
        "            };\n")
FATAL = "        (50..=55).contains(&self.as_i64())\n"
ROUTE = "            if bytes.first() == Some(&TRANSFER_VERSION_V3) {\n"
TFAULT = ("        other => Fault {\n"
          "            code: BridgeCode::ReplicaRejected,\n"
          "            detail: other.to_string(),\n"
          "        },\n")
DETAIL = "                    detail: format!(\"transfer entry {}\", entry.ordinal),\n"
DETAIL_OFF = "                    detail: format!(\"transfer entry {}\", entry.ordinal + 1),\n"
TRANSFER = ("            DeliveryKind::Transfer => {\n"
            "                return Err(Fault {\n")
TRANSFER_SENDS = ("            DeliveryKind::Transfer => {\n"
                  "                let _ = link.send(&entry.bytes);\n"
                  "                return Err(Fault {\n")

# ---- MG1-MG3: the 53 fence (HG1, B10) ------------------------------------------------
m("replica_refusal_fences_like_br13", "v2 replica fault mapped to 52", "B10",
  [(CLIENT, APPLY, APPLY.replace("BridgeCode::ReplicaRejected,", "BridgeCode::FrameUndecodable,", 1))])
m("replica_refusal_fences_like_br13",
  "fail_fault records only the code's name, dropping the detail", "B10",
  [(MOD, FAIL, "            self.last_error = fault.code.name().to_string();\n")])
m("replica_refusal_fences_like_br13",
  "fail_fault treats 53 as non-fatal (is_fatal -> 50..=52 || 54..=55)", "B10",
  [(ERRORS, FATAL,
    "        (50..=52).contains(&self.as_i64()) || (54..=55).contains(&self.as_i64())\n")])

# ---- MG4-MG5: the v4 0x82 route (HG2, B11) -------------------------------------------
m("v4_transfer_frames_route_to_the_pool",
  "the 0x82 route removed (compares to 0x00)", "B11",
  [(V4, ROUTE, ROUTE.replace("Some(&TRANSFER_VERSION_V3)", "Some(&0x00)", 1))])
m("v4_transfer_frames_route_to_the_pool",
  "transfer_fault's non-codec arm mapped to 52", "B11",
  [(V4, TFAULT, TFAULT.replace("BridgeCode::ReplicaRejected,", "BridgeCode::FrameUndecodable,", 1))])

# ---- MG6-MG7: BR-8 exactly (HG3, B12) ------------------------------------------------
m("transfer_entry_stops_the_hand_off_exactly",
  "hand_off's detail uses entry.ordinal + 1", "B12",
  [(AUTH, DETAIL, DETAIL_OFF)])
m("transfer_entry_stops_the_hand_off_exactly",
  "hand_off sends the Transfer entry's bytes before returning", "B12",
  [(AUTH, TRANSFER, TRANSFER_SENDS)])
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
        if old == new:
            raise ValueError(f"{name}: edit is a no-op: {old[:70]!r}")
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
    rc, out, to = run_cargo(FULLCMD)
    status, failed = classify(rc, out, to)
    return status, failed, out


def named_failed(killer, failed):
    return any(f == killer or f.endswith("::" + killer) for f in failed)


def main():
    args = sys.argv[1:]
    check = "--check" in args
    baseline = "--baseline" in args
    ids = [a for a in args if not a.startswith("--")] or list(M)
    originals = read_originals()
    if baseline:
        rc, out, to = run_cargo(FAST)
        status, failed = classify(rc, out, to)
        print("baseline fast", "pass" if status == "survived" else status, "rc", rc, failed,
              flush=True)
        status, failed, out = run_full()
        print("baseline full", "pass" if status == "survived" else status, failed, flush=True)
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
            killer, desc, item, edits = M[mid]
            rec = {"id": mid, "desc": desc, "contract": item, "killer": killer,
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
                    fstatus, ffailed, fout = run_full()
                    rec["full"] = fstatus
                    out += "\n=== FULL ===\n" + fout
                    status, failed = fstatus, ffailed
            finally:
                for name in mutated:
                    (ROOT / name).write_bytes(originals[name])
            if DUMP:
                Path(DUMP).mkdir(parents=True, exist_ok=True)
                (Path(DUMP) / f"{mid}.cargo.log").write_text(out, encoding="utf-8")
            rec.update(status=status, failed_tests=failed,
                       named_killer=named_failed(killer, failed),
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
