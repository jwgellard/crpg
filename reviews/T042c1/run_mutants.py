#!/usr/bin/env python3
"""Mutant driver for T042c1 (crates/crpg-net-quic: welcome refusals, close codes,
certificate chain, reset, datagram envelope).

Applies one mutant at a time by exact text replacement (CRLF-aware), runs the
crate's tests with CARGO_INCREMENTAL=0, records one JSON line per mutant in
results.jsonl and restores the original bytes in a `finally`.

Each mutant runs the fast command first (the T042c1 suite); a mutant the fast
command does not kill is re-run on the full command (a failure that is only the
known T147 host_quic flake is re-run once) before it is called a survivor.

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
OUT = ROOT / "reviews/T042c1/results.jsonl"
TIMEOUT = 900
DUMP = os.environ.get("MUTANT_DUMP")
BASE = ["cargo", "test", "-p", "crpg-net-quic", "--locked", "-j", "2", "--no-fail-fast"]
FAST = BASE + ["--test", "hostile_welcome"]
FULLCMD = BASE
FLAKE = "quic_admitted_schedule_matches_in_memory"

CLIENT = "crates/crpg-net-quic/src/client.rs"
HANDSHAKE = "crates/crpg-net-quic/src/handshake.rs"
QUEUE = "crates/crpg-net-quic/src/queue.rs"
TLS = "crates/crpg-net-quic/src/tls.rs"

M = {}


def m(mid, desc, item, edits):
    M[mid] = (desc, item, edits)


HEADER_CHECK = (
    "            if usize::try_from(u32::from_be_bytes(header)).ok() != Some(WELCOME_BYTES) {\n"
)
VERSION_CHECK = "            if welcome.wire_version != wire_version {\n"
DECODE_CHECK = "        check_wire_version(movement, bytes[0])?;\n"
MOVEMENT_OK = "        version == MOVEMENT_WIRE_VERSION\n"
INVALID_CLOSE = (
    "fn invalid_welcome(connection: &Connection) -> ConnectError {\n"
    "    close_quinn(connection, CloseCode::ProtocolViolation);\n"
)
READ_PART_ERR = "        Err(_) => Err(invalid_welcome(connection)),\n"
LOST_APP = (
    "fn lost_error(error: &ConnectionError) -> ConnectError {\n"
    "    match error {\n"
    "        ConnectionError::ApplicationClosed(close) => ConnectError::Refused {\n"
    "            code: close.error_code.into_inner(),\n"
    "        },\n"
)
REASON_APP = (
    "        ConnectionError::ApplicationClosed(close) => CloseReason::Peer {\n"
    "            code: close.error_code.into_inner(),\n"
    "        },\n"
)
PINNED = "        if intermediates.is_empty() && pinned {\n"
RESET_ARM = (
    "        ReadExactError::FinishedEarly(_) | ReadExactError::ReadError(ReadError::Reset(_)) => {\n"
)
EMPTY_DGRAM = (
    "        if datagram.is_empty() {\n"
    "            local_close(&shared, id, &connection, CloseCode::ProtocolViolation);\n"
    "            break;\n"
    "        }\n"
)
CAP_CHECK = "        if datagram.len() > MAX_DATAGRAM_BYTES {\n"
TOO_LARGE = (
    "        if datagram.len() > MAX_DATAGRAM_BYTES {\n"
    "            local_close(&shared, id, &connection, CloseCode::FrameTooLarge);\n"
)
PUBLIC_DECODE = (
    "    pub fn decode(bytes: &[u8]) -> Result<Welcome, HandshakeError> {\n"
    "        Welcome::decode_for(bytes, false)\n"
)

# MW1..MW14, the T042c1 table in tasks/T042c.md.
m("MW1", "header check removed", "HW2", [(CLIENT, HEADER_CHECK, "            if false {\n")])
m("MW2", "version-equality check removed", "HW3", [(CLIENT, VERSION_CHECK, "            if false {\n")])
m("MW3", "check_wire_version removed from decode_for", "HW3, HW4",
  [(HANDSHAKE, DECODE_CHECK, "        let _ = movement;\n")])
m("MW4", "wire_version_ok movement branch also accepts 1 and 2", "HW4",
  [(HANDSHAKE, MOVEMENT_OK,
    "        version == MOVEMENT_WIRE_VERSION\n"
    "            || version == protocol::PROTOCOL_VERSION\n"
    "            || version == protocol_v2::PROTOCOL_VERSION\n")])
m("MW5", "invalid_welcome closes with Normal", "HW2, HW3",
  [(CLIENT, INVALID_CLOSE,
    "fn invalid_welcome(connection: &Connection) -> ConnectError {\n"
    "    close_quinn(connection, CloseCode::Normal);\n")])
m("MW6", "read_welcome_part's Err(_) arm returns Lost(Reset)", "HW3",
  [(CLIENT, READ_PART_ERR,
    "        Err(_) => Err(ConnectError::Lost(CloseReason::Reset)),\n")])
m("MW7", "lost_error maps an ApplicationClosed code outside 0..=9 to Lost(Transport)", "HW5",
  [(CLIENT, LOST_APP,
    "fn lost_error(error: &ConnectionError) -> ConnectError {\n"
    "    match error {\n"
    "        ConnectionError::ApplicationClosed(close)\n"
    "            if close.error_code.into_inner() <= 9 =>\n"
    "        {\n"
    "            ConnectError::Refused {\n"
    "                code: close.error_code.into_inner(),\n"
    "            }\n"
    "        }\n"
    "        ConnectionError::ApplicationClosed(_) => ConnectError::Lost(CloseReason::Transport),\n")])
m("MW8", "reason_from maps a peer code outside 0..=9 to Transport", "HW5",
  [(QUEUE, REASON_APP,
    "        ConnectionError::ApplicationClosed(close)\n"
    "            if close.error_code.into_inner() <= 9 =>\n"
    "        {\n"
    "            CloseReason::Peer {\n"
    "                code: close.error_code.into_inner(),\n"
    "            }\n"
    "        }\n"
    "        ConnectionError::ApplicationClosed(_) => CloseReason::Transport,\n")])
m("MW9", "intermediates.is_empty() && removed", "HW6",
  [(TLS, PINNED, "        if pinned {\n")])
m("MW10", "read_fail's Reset arm moved to Lost", "HW7",
  [(QUEUE, RESET_ARM, "        ReadExactError::FinishedEarly(_) => {\n")])
m("MW11", "empty-datagram check removed", "HW8", [(QUEUE, EMPTY_DGRAM, "")])
m("MW12", "datagram cap > -> >=", "HW8",
  [(QUEUE, CAP_CHECK, "        if datagram.len() >= MAX_DATAGRAM_BYTES {\n")])
m("MW13", "oversize datagram closes with ProtocolViolation", "HW8",
  [(QUEUE, TOO_LARGE,
    "        if datagram.len() > MAX_DATAGRAM_BYTES {\n"
    "            local_close(&shared, id, &connection, CloseCode::ProtocolViolation);\n")])
m("MW14", "Welcome::decode passes movement = true", "HW1",
  [(HANDSHAKE, PUBLIC_DECODE,
    "    pub fn decode(bytes: &[u8]) -> Result<Welcome, HandshakeError> {\n"
    "        Welcome::decode_for(bytes, true)\n")])
FILES = sorted({e[0] for _, _, edits in M.values() for e in edits})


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
        status, failed, out, rerun = run_full()
        tail = [ln for ln in out.splitlines() if "test result" in ln]
        print("baseline full", "pass" if status == "survived" else status, failed,
              "flake-rerun" if rerun else "", len(tail), "result lines", flush=True)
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
            desc, item, edits = M[mid]
            rec = {"id": mid, "desc": desc, "contract": item,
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
                       seconds=round(time.time() - t0, 1))
            if status == "compile-error":
                rec["detail"] = [ln for ln in out.splitlines() if ln.startswith("error")][:3]
            if status == "survived":
                rec["class"] = "UNCLASSIFIED"
            lines[mid] = json.dumps(rec)
            flush()
            print(mid, status, failed, flush=True)
    finally:
        for name, data in originals.items():
            (ROOT / name).write_bytes(data)


if __name__ == "__main__":
    main()
