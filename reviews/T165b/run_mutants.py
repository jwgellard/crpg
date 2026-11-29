#!/usr/bin/env python3
"""Mutant driver for T165b (crates/crpg-godot core: mod.rs, authority/v4.rs, client.rs, client_v4.rs).

Applies one mutant at a time by exact text replacement (CRLF-aware), runs the
crate's tests with CARGO_INCREMENTAL=0, records one JSON line per mutant in
results.jsonl and restores the original bytes in a `finally`.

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
OUT = ROOT / "reviews/T165b/results.jsonl"
TIMEOUT = 900
DUMP = os.environ.get("MUTANT_DUMP")
BASE = ["cargo", "test", "-p", "crpg-godot", "--locked", "-j", "2", "--no-fail-fast"]
FAST = BASE + ["--lib"]
FULLCMD = BASE
FLAKE = "quic_admitted_schedule_matches_in_memory"

MOD = "crates/crpg-godot/src/core/mod.rs"
V4 = "crates/crpg-godot/src/core/authority/v4.rs"
CL = "crates/crpg-godot/src/core/client.rs"
CV = "crates/crpg-godot/src/core/client_v4.rs"

M = {}
_n = [0]


def m(desc, item, edits):
    _n[0] += 1
    M["M%02d" % _n[0]] = (desc, item, edits)


OPEN_TAIL = "EncounterMode::RealTime,\n            NpcDriver::ServerAiAnyMode,\n            WALK_RIGHTS,\n            true,\n        )"

# ---- K-1: the open -----------------------------------------------------------------
m("open_v4_walk_rt_with: opens in TurnBased instead of RealTime", "K-1",
  [(MOD, OPEN_TAIL, OPEN_TAIL.replace("EncounterMode::RealTime", "EncounterMode::TurnBased", 1))])
m("open_v4_walk_rt_with: driver ServerAiAnyMode -> ServerAi", "K-1",
  [(MOD, OPEN_TAIL, OPEN_TAIL.replace("NpcDriver::ServerAiAnyMode", "NpcDriver::ServerAi", 1))])
m("open_v4_walk_rt_with: own_pools true -> false", "K-1",
  [(MOD, OPEN_TAIL, OPEN_TAIL.replace("true,", "false,", 1))])
m("open_v4_walk_rt_with: WALK_RIGHTS -> PauseRights::default()", "K-1",
  [(MOD, OPEN_TAIL, OPEN_TAIL.replace("WALK_RIGHTS", "PauseRights::default()", 1))])
m("open_v4_walk_rt (public) delegates to open_v4_walk_with", "K-1",
  [(MOD, "self.open_v4_walk_rt_with(\n            campaign_dir,\n            encounter_id,\n            player_side,\n            seed,\n            SystemClock::new(),",
    "self.open_v4_walk_with(\n            campaign_dir,\n            encounter_id,\n            player_side,\n            seed,\n            SystemClock::new(),")])
m("open_v4_guarded: settings step skipped (`if driver == ServerAiAnyMode` -> `if false`)", "K-1 settings step",
  [(MOD, "if driver == NpcDriver::ServerAiAnyMode {\n            let settings", "if false {\n            let settings")])
m("open_v4_guarded: settings step sets fight_mode TurnBased", "K-1 settings step",
  [(MOD, "fight_mode: EncounterMode::RealTime,\n                ..host.settings()", "fight_mode: EncounterMode::TurnBased,\n                ..host.settings()")])
m("open_v4_guarded: settings step also runs for ServerAi (`driver != Peer`)", "K-1 settings step",
  [(MOD, "if driver == NpcDriver::ServerAiAnyMode {\n            let settings", "if driver != NpcDriver::Peer {\n            let settings")])
m("open_v4_guarded: settings step rest-of-settings from single_player() not host.settings()", "K-1 settings step",
  [(MOD, "fight_mode: EncounterMode::RealTime,\n                ..host.settings()", "fight_mode: EncounterMode::RealTime,\n                ..HostSettings::single_player()")])
m("open_v4_guarded: settings step error code StartFailed -> NotOpen", "K-1 settings step error",
  [(MOD, "if let Err(error) = host.set_settings(settings, 0) {\n                return self.fail(BridgeCode::StartFailed,",
    "if let Err(error) = host.set_settings(settings, 0) {\n                return self.fail(BridgeCode::NotOpen,")])
m("open_v4_guarded: npc_actors None for ServerAiAnyMode", "K-1 npc_actors",
  [(MOD, "NpcDriver::ServerAi | NpcDriver::ServerAiAnyMode => Some(prefix.npc_actors.clone()),\n            NpcDriver::Peer => None,",
    "NpcDriver::ServerAi => Some(prefix.npc_actors.clone()),\n            NpcDriver::ServerAiAnyMode | NpcDriver::Peer => None,")])
m("open_v4_guarded: any-mode arm builds ServerAiHook::new (TurnOnly) instead of any_mode", "K-1 / K-2 hook",
  [(MOD, "Ok(sides) => ServerAiHook::any_mode(npc, sides, npc_actors).into_hook(),",
    "Ok(sides) => ServerAiHook::new(npc, sides, npc_actors).into_hook(),")])
m("open_v4_guarded: any-mode arm only matches `Peer` (any-mode falls to the peer NpcHook `(_, _)`)", "K-1 / K-6 hook arm",
  [(MOD, "(NpcDriver::ServerAiAnyMode, Some(npc_actors)) => {", "(NpcDriver::Peer, Some(npc_actors)) => {")])
m("open_v4_guarded: ServerAi arm builds any_mode hook", "K-6",
  [(MOD, "Ok(sides) => ServerAiHook::new(npc, sides, npc_actors).into_hook(),",
    "Ok(sides) => ServerAiHook::any_mode(npc, sides, npc_actors).into_hook(),")])
m("LiveV4.orders: `driver != Peer` (also true for ServerAi)", "K-1 orders / K-6",
  [(MOD, "orders: driver == NpcDriver::ServerAiAnyMode,", "orders: driver != NpcDriver::Peer,")])
m("LiveV4.orders: constant false", "K-1 orders",
  [(MOD, "orders: driver == NpcDriver::ServerAiAnyMode,", "orders: false,")])
m("poll: orders branch swapped (`if !orders`)", "K-3",
  [(MOD, "live.reply = Some(if orders {", "live.reply = Some(if !orders {")])

# ---- K-2: the hook's gate ----------------------------------------------------------
m("ServerAiHook::run: TurnOnly arm gated by ai_due", "K-2",
  [(V4, "AiGate::TurnOnly => !host.legal_intents(self.npc)?.is_empty(),", "AiGate::TurnOnly => host.ai_due(&self.actors),")])
m("ServerAiHook::run: AnyMode arm gate negated", "K-2",
  [(V4, "AiGate::AnyMode => host.ai_due(&self.actors),", "AiGate::AnyMode => !host.ai_due(&self.actors),")])
m("ServerAiHook::new: gate AnyMode instead of TurnOnly", "K-2 / K-6",
  [(V4, "pacer: AiPacer::default(),\n            gate: AiGate::TurnOnly,", "pacer: AiPacer::default(),\n            gate: AiGate::AnyMode,")])
m("ServerAiHook::any_mode: gate TurnOnly instead of AnyMode", "K-2",
  [(V4, "pacer: AiPacer::default(),\n            gate: AiGate::AnyMode,", "pacer: AiPacer::default(),\n            gate: AiGate::TurnOnly,")])

# ---- K-3: read_orders ----------------------------------------------------------------
m("read_orders: the intents are dropped (only orders offered)", "K-3",
  [(V4, "let mut reply = read_options(host_loop, player)?;\n    reply.options.extend(",
    "let mut reply = read_options(host_loop, player)?;\n    reply.options.clear();\n    reply.options.extend(")])
m("read_orders: orders appended in reverse host order", "K-3",
  [(V4, "            .legal_orders(player)?\n            .into_iter()\n            .map(|order| Offered {",
    "            .legal_orders(player)?\n            .into_iter()\n            .rev()\n            .map(|order| Offered {")])

# ---- K-4: the column -------------------------------------------------------------------
COLUMN = "let option_actors: Vec<i64> = options.iter().map(|o| wide(o.actor.get())).collect();"
m("client_v4 rebuild: option_actors all 0", "K-4",
  [(CV, COLUMN, "let option_actors: Vec<i64> = options.iter().map(|_| 0).collect();")])
m("client_v4 unchanged: option_actors comparison removed", "K-4 unchanged",
  [(CV, "            && option_actors == current.option_actors()\n", "")])
m("client_v4 unchanged: option_actors comparison flipped (`!=`)", "K-4 unchanged",
  [(CV, "&& option_actors == current.option_actors()", "&& option_actors != current.option_actors()")])
m("client_v4 rebuild: assemble receives an empty column", "K-4 assemble",
  [(CV, "            option_targets,\n            option_actors,\n            events,", "            option_targets,\n            Vec::new(),\n            events,")])
m("client v2 literal: option_actors all 0", "K-4 v2 literal",
  [(CL, COLUMN, "let option_actors: Vec<i64> = options.iter().map(|_| 0).collect();")])
m("SessionView::option_actors returns option_targets", "K-4 getter",
  [(CL, "pub fn option_actors(&self) -> &[i64] {\n        &self.option_actors", "pub fn option_actors(&self) -> &[i64] {\n        &self.option_targets")])
m("SessionView::assemble stores targets and actors swapped", "K-4 assemble",
  [(CL, "            option_targets,\n            option_actors,\n            events,\n            receipts,\n            positions,\n",
    "            option_targets: option_actors,\n            option_actors: option_targets,\n            events,\n            receipts,\n            positions,\n")])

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
