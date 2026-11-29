#!/usr/bin/env python3
"""Mutant driver for T166b (crates/crpg-server host.rs, the real-time approach).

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
OUT = ROOT / "reviews/T166b/results.jsonl"
TIMEOUT = 900
DUMP = os.environ.get("MUTANT_DUMP")
BASE = ["cargo", "test", "-p", "crpg-server", "--locked", "-j", "2", "--no-fail-fast"]
FAST = BASE + ["--lib", "--test", "host_approach_rt"]
FULLCMD = BASE
FLAKE = "quic_admitted_schedule_matches_in_memory"

HS = "crates/crpg-server/src/host.rs"

M = {}
_n = [0]


def m(desc, item, edits):
    # an edit is (file, old, new) or (file, old, new, (scope_start, scope_end)):
    # a scoped anchor must occur exactly once between the two markers.
    _n[0] += 1
    M["M%02d" % _n[0]] = (desc, item, edits)


HS = "crates/crpg-server/src/host.rs"
AO = ("    pub fn approach_orders(&self, peer: PeerHandle)", "    /// The approach `actor` is carrying out")
APPR = ("fn approachable(world: &World, action: &CombatAction) -> bool {", "/// `resolve_action`'s mapping/ownership/disclosure test")
CLASS = ("// B-3 (T166b): a v4 real-time strike whose only failure", "// C-2 (Reading 19)")
ADM = ("// B-3 (T166b): an approach clears the actor's standing order", "// B-4 (a): any other accepted action")
B4A = ("// B-4 (a): any other accepted action", '(None, None) => Err(HostError::Invariant("admission without')
B4M = ("// B-4 (b): an accepted lane-1 move", "MoveVerdict::Accepted {")
B4H = ("// B-4 (b): an accepted lane-1 halt", "MoveVerdict::Accepted {")
STEP = ("    fn approach_step(&mut self) {", "    /// Remaining turn-timer milliseconds")
ADV = ("        self.decide_move_window();\n        // B-5 (T166b)", "        let timer_ended_turn")

# ---- B-1: approach_orders -----------------------------------------------------------
m("approach_orders: v4 gate dropped", "B-1",
  [(HS, "if !v4 || self.nav.is_none() {", "if self.nav.is_none() {", AO)])
m("approach_orders: mesh gate dropped", "B-1",
  [(HS, "if !v4 || self.nav.is_none() {", "if !v4 {", AO)])
m("approach_orders: real-time mode gate dropped", "B-1",
  [(HS, "if combat.mode != EncounterMode::RealTime\n            || clock.elapsed >= crpg_sim::RT_CLOCK_MAX",
    "if clock.elapsed >= crpg_sim::RT_CLOCK_MAX", AO)])
m("approach_orders: clock cap `>=` -> `>`", "B-1",
  [(HS, "|| clock.elapsed >= crpg_sim::RT_CLOCK_MAX", "|| clock.elapsed > crpg_sim::RT_CLOCK_MAX", AO)])
m("approach_orders: fight_is_live gate dropped", "B-1",
  [(HS, "\n            || !crpg_sim::fight_is_live(world)\n        {", "\n        {", AO)])
m("approach_orders: grant `present` test dropped", "B-1",
  [(HS, ".is_some_and(|grant| grant.present && grant.action_actor);", ".is_some_and(|grant| grant.action_actor);", AO)])
m("approach_orders: grant `action_actor` test dropped", "B-1",
  [(HS, ".is_some_and(|grant| grant.present && grant.action_actor);", ".is_some_and(|grant| grant.present);", AO)])
m("approach_orders: approachable() candidate test dropped", "B-1 / B-2",
  [(HS, "if !approachable(world, &action) {", "if false {", AO)])
m("approach_orders: bound check `==` -> `>`", "B-1",
  [(HS, "if orders.len() == crpg_sim::MAX_LEGAL_ACTIONS {", "if orders.len() > crpg_sim::MAX_LEGAL_ACTIONS {", AO)])

# ---- B-2: approachable --------------------------------------------------------------
m("approachable: only-OutOfRange test weakened to any validate error", "B-2",
  [(HS, "validate_action(world, action) == Err(CombatError::OutOfRange)", "validate_action(world, action).is_err()", APPR)])
m("approachable: opposed() test dropped", "B-2",
  [(HS, "&& crpg_sim::opposed(world, actor, target)", "&& true", APPR)])
m("approachable: target mover test dropped", "B-2",
  [(HS, "&& world.movers().contains(target)", "&& true", APPR)])

# ---- B-3: admission -----------------------------------------------------------------
m("admit: approach class no longer requires v4", "B-3",
  [(HS, "if v4 && window && self.nav.is_some()", "if window && self.nav.is_some()", CLASS)])
m("admit: approach class no longer requires real-time mode", "B-3",
  [(HS, "combat.mode == EncounterMode::RealTime\n                        && combat\n                            .clock\n                            .is_some_and(",
    "combat\n                            .clock\n                            .is_some_and(", CLASS)])
m("admit: approach window clock `<` -> `<=`", "B-3",
  [(HS, "clock.elapsed < crpg_sim::RT_CLOCK_MAX)", "clock.elapsed <= crpg_sim::RT_CLOCK_MAX)", CLASS)])
m("admit: approach class no longer requires a mesh", "B-3",
  [(HS, "if v4 && window && self.nav.is_some()", "if v4 && window", CLASS)])
m("admit: approach class no longer calls approachable()", "B-3 / B-2",
  [(HS, "&& approachable(self.history.world(), action)", "&& true", CLASS)])
m("admit: approach never clears a standing order (Stop skipped)", "B-3",
  [(HS, "if standing {", "if false {", ADM)])
m("admit: approach entry stored as already ordered", "B-3",
  [(HS, "ordered: false,", "ordered: true,", ADM)])
m("admit: approach entry never inserted", "B-3",
  [(HS, "self.approaches.insert(", "let _ = (", ADM)])

# ---- B-4 (a): after another accepted action -----------------------------------------
m("B-4(a): same-entry test drops the target", "B-4 (a)",
  [(HS, "if entry.ability == ability && entry.target == target)", "if entry.ability == ability)", B4A)])
m("B-4(a): same-entry test drops the ability", "B-4 (a)",
  [(HS, "if entry.ability == ability && entry.target == target)", "if entry.target == target)", B4A)])
m("B-4(a): another accepted action no longer removes the entry", "B-4 (a)",
  [(HS, "self.approaches.remove(&resolved.actor);", "let _ = ();", B4A)])
m("B-4(a): the entry's own re-click removes it instead of marking ordered", "B-4 (a)",
  [(HS, "if same {", "if false {", B4A)])
m("B-4(a): the entry's own re-click never marks ordered", "B-4 (a)",
  [(HS, "entry.ordered = true;", "entry.ordered = false;", B4A)])

# ---- B-4 (b): lane-1 move / halt ----------------------------------------------------
m("B-4(b): an accepted lane-1 move no longer removes the entry", "B-4 (b)",
  [(HS, "self.approaches.remove(&actor);", "let _ = ();", B4M)])
m("B-4(b): an accepted lane-1 halt no longer removes the entry", "B-4 (b)",
  [(HS, "self.approaches.remove(&actor);", "let _ = ();", B4H)])

# ---- advance ------------------------------------------------------------------------
m("advance: approach_step call removed", "B-5",
  [(HS, "        self.approach_step();\n", "", ADV)])
m("advance: approach_step moved after the pause check (only unpaused)", "B-5",
  [(HS, "        self.approach_step();\n        let timer_ended_turn = if self.paused.is_none() {\n",
    "        let timer_ended_turn = if self.paused.is_none() {\n            self.approach_step();\n")])
m("advance: approach_step runs before the lane-1 window", "B-5",
  [(HS, "        self.decide_move_window();\n        // B-5 (T166b): the approach step runs after the window (so a floor\n        // click decided in it wins) and before the timer, paused or not.\n        self.approach_step();\n",
    "        self.approach_step();\n        self.decide_move_window();\n")])

# ---- approach_step ------------------------------------------------------------------
m("step S1(i): real-time mode test dropped", "B-5 S1",
  [(HS, "combat.mode == EncounterMode::RealTime\n                        && combat\n                            .clock\n                            .is_some_and(|clock| clock.elapsed < crpg_sim::RT_CLOCK_MAX)\n                        && crpg_sim::fight_is_live(world)",
    "combat\n                            .clock\n                            .is_some_and(|clock| clock.elapsed < crpg_sim::RT_CLOCK_MAX)\n                        && crpg_sim::fight_is_live(world)", STEP)])
m("step S1(ii): fight_is_live test dropped", "B-5 S1",
  [(HS, "\n                        && crpg_sim::fight_is_live(world)\n                });", "\n                });", STEP)])
m("step S1(iii): dead-actor test dropped", "B-5 S1",
  [(HS, ".get(actor)\n                    .is_some_and(|state| !state.dead())\n                    && world", ".get(actor)\n                    .is_some()\n                    && world", STEP)])
m("step S1(iii): dead-target test dropped", "B-5 S1",
  [(HS, ".get(entry.target)\n                        .is_some_and(|state| !state.dead());", ".get(entry.target)\n                        .is_some();", STEP)])
m("step S1(iv): control test dropped", "B-5 S1",
  [(HS, "!running || !parties || !controlled || !kept", "!running || !parties || !kept", STEP)])
m("step S1(v): an unordered entry is checked against the standing order too", "B-5 S1",
  [(HS, "let kept = !entry.ordered\n                    || world", "let kept = world", STEP)])
m("step S2: any other validate error drops the entry", "B-5 S2",
  [(HS, "                Err(_) => {}\n            }\n        }\n    }", "                Err(_) => {\n                    self.approaches.remove(&actor);\n                }\n            }\n        }\n    }", STEP)])
m("step S2: routed mover is no longer halted in reach", "B-5 S2",
  [(HS, "if routed {", "if false {", STEP)])
m("step S2: order re-given every step once in reach", "B-5 S2",
  [(HS, "if !entry.ordered && self.host_action(&action).is_ok() {", "if self.host_action(&action).is_ok() {", STEP)])
m("step S2: entry never marked ordered after the order", "B-5 S2",
  [(HS, "stored.ordered = true;", "stored.ordered = false;", STEP)])

FILES = sorted({e[0] for _, _, edits in M.values() for e in edits})


def read_originals():
    return {name: (ROOT / name).read_bytes() for name in FILES}


def apply(originals, edits):
    out = {}
    for edit in edits:
        name, old, new = edit[:3]
        scope = edit[3] if len(edit) > 3 else None
        src = out.get(name, originals[name])
        crlf = b"\r\n" in src
        text = src.decode("utf-8")
        if crlf:
            old = old.replace("\n", "\r\n")
            new = new.replace("\n", "\r\n")
        lo, hi = 0, len(text)
        if scope:
            s = scope[0].replace("\n", "\r\n") if crlf else scope[0]
            e = scope[1].replace("\n", "\r\n") if crlf else scope[1]
            if text.count(s) != 1:
                raise ValueError(f"{name}: scope start matched {text.count(s)} times: {s[:60]!r}")
            lo = text.index(s)
            hi = text.index(e, lo + len(s))
        region = text[lo:hi]
        count = region.count(old)
        if count != 1:
            raise ValueError(f"{name}: anchor matched {count} times: {old[:70]!r}")
        text = text[:lo] + region.replace(old, new, 1) + text[hi:]
        out[name] = text.encode("utf-8")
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
                   "edits": [{"file": e[0], "old": e[1], "new": e[2]} for e in edits]}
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
