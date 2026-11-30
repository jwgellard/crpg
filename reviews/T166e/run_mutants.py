#!/usr/bin/env python3
"""Mutant driver for T166e (crates/crpg-server host.rs: approach_intents, turn_approach, admit E-3).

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
OUT = ROOT / "reviews/T166e/results.jsonl"
TIMEOUT = 900
DUMP = os.environ.get("MUTANT_DUMP")
BASE = ["cargo", "test", "-p", "crpg-server", "--locked", "-j", "2", "--no-fail-fast"]
FAST = BASE + ["--lib", "--test", "host_approach_tb"]
FULLCMD = BASE
FLAKE = "quic_admitted_schedule_matches_in_memory"

HS = "crates/crpg-server/src/host.rs"

M = {}
_n = [0]


def m(desc, item, edits):
    _n[0] += 1
    M["M%02d" % _n[0]] = (desc, item, edits)


AI_HEAD = "    pub fn approach_intents(&self, peer: PeerHandle) -> Result<Vec<LegalIntent>, HostError> {\n"
GATES = ("        if !v4 || self.nav.is_none() {\n            return Ok(Vec::new());\n        }\n"
         "        let world = self.history.world();\n        let Some(combat) = world.combat() else {\n"
         "            return Ok(Vec::new());\n        };\n        if combat.mode != EncounterMode::TurnBased {")
NETOF = ("        let net_of = |entity: EntityId| match &session.v3 {\n"
         "            Some(v3) => v3.view.net_id(key_of(world, entity)),\n"
         "            None => session.map.get(&entity).copied(),\n        };\n"
         "        let Some(actor_net) = net_of(head) else {\n            return Ok(Vec::new());\n        };\n"
         "        let eligible =\n            lookup")
ELIG = "lookup(&session.grants, head).is_some_and(|grant| grant.present && grant.action_actor);\n        if !eligible {"
LOOPS = ("        for &ability in &abilities {\n            for &target in &targets {\n"
         "                let action = CombatAction::UseAbility {\n                    actor: head,")
TA = "                if self.turn_approach(&action).is_none() {\n                    continue;\n                }\n"
ABIL = ("        abilities.sort_unstable();\n        abilities.dedup();\n"
        "        let mut targets: Vec<EntityId> = world.combatants().iter().map(|(id, _)| id).collect();\n"
        "        targets.sort_unstable();\n        let mut intents")
BOUND ="if intents.len() == crpg_sim::MAX_LEGAL_ACTIONS {\n"
TAIL = "            target,\n            self.nav.as_ref().map(|nav| &nav.mesh),\n        )\n    }\n\n    /// The approach `actor`"
WALK = "                let walk = if v4 && turn_based && self.nav.is_some() {"
REWRITE = "                resolved.intent = Intent::Move(destination);\n            }\n            turn_strike = Some(action);"
FOLLOW = "                    if validate_action(self.history.world(), &strike).is_ok() {\n                        let _ = self.host_action(&strike);\n                    }\n                    self.approaches.remove(&resolved.actor);\n                }"

# ---- E-1: approach_intents -----------------------------------------------------------
m("approach_intents: closed check removed", "E-1",
  [(HS, AI_HEAD + "        if self.closed {", AI_HEAD + "        if false {")])
m("approach_intents: unknown peer reports Closed", "E-1",
  [(HS, AI_HEAD + "        if self.closed {\n            return Err(HostError::Closed);\n        }\n        let session = self.sessions.get(&peer).ok_or(HostError::UnknownPeer)?;",
    AI_HEAD + "        if self.closed {\n            return Err(HostError::Closed);\n        }\n        let session = self.sessions.get(&peer).ok_or(HostError::Closed)?;")])
m("approach_intents: v4 gate dropped (nav test only)", "E-1",
  [(HS, GATES, GATES.replace("!v4 || self.nav.is_none()", "self.nav.is_none()", 1))])
m("approach_intents: nav gate dropped (v4 test only)", "E-1",
  [(HS, GATES, GATES.replace("!v4 || self.nav.is_none()", "!v4", 1))])
m("approach_intents: turn-based mode gate removed", "E-1",
  [(HS, "        if combat.mode != EncounterMode::TurnBased {\n            return Ok(Vec::new());\n        }\n        let Some(head)",
    "        if false {\n            return Ok(Vec::new());\n        }\n        let Some(head)")])
m("approach_intents: control gate removed", "E-1",
  [(HS, "        if session.control.binary_search(&head).is_err() {\n            return Ok(Vec::new());\n        }\n" + NETOF,
    "        if false {\n            return Ok(Vec::new());\n        }\n" + NETOF)])
m("approach_intents: replica id read from the v1/v2 map instead of the v3 view", "E-1",
  [(HS, NETOF, NETOF.replace("Some(v3) => v3.view.net_id(key_of(world, entity)),", "Some(_) => session.map.get(&entity).copied(),", 1))])
m("approach_intents: grant `present` test dropped", "E-1",
  [(HS, ELIG, ELIG.replace("grant.present && grant.action_actor", "grant.action_actor", 1))])
m("approach_intents: grant `action_actor` test dropped", "E-1",
  [(HS, ELIG, ELIG.replace("grant.present && grant.action_actor", "grant.present", 1))])
m("approach_intents: ability list not sorted", "E-1",
  [(HS, ABIL, ABIL.replace("        abilities.sort_unstable();\n", "", 1))])
m("approach_intents: ability list not deduplicated", "E-1",
  [(HS, ABIL, ABIL.replace("        abilities.dedup();\n", "", 1))])
m("approach_intents: target list not sorted", "E-1",
  [(HS, "        targets.sort_unstable();\n        let mut intents = Vec::new();",
    "        let mut intents = Vec::new();")])
m("approach_intents: abilities walked in descending order", "E-1",
  [(HS, LOOPS, LOOPS.replace("for &ability in &abilities {", "for &ability in abilities.iter().rev() {", 1))])
m("approach_intents: targets walked in descending order", "E-1",
  [(HS, LOOPS, LOOPS.replace("for &target in &targets {", "for &target in targets.iter().rev() {", 1))])
m("approach_intents: loops transposed (target outer, ability inner)", "E-1",
  [(HS, LOOPS, LOOPS.replace("for &ability in &abilities {\n            for &target in &targets {",
                             "for &target in &targets {\n            for &ability in &abilities {", 1))])
m("approach_intents: turn_approach test flipped (keeps the non-approachable)", "E-1/E-2",
  [(HS, TA, TA.replace(".is_none()", ".is_some()", 1))])
m("approach_intents: turn_approach test removed (every ability x target kept)", "E-1/E-2",
  [(HS, TA, "")])
m("approach_intents: legal_body miss ends the inner loop (`continue` -> `break`)", "E-1",
  [(HS, "legal_body(&session.grants, &net_of, &action) else {\n                    continue;\n                };\n                if intents.len()",
    "legal_body(&session.grants, &net_of, &action) else {\n                    break;\n                };\n                if intents.len()")])
m("approach_intents: bound check `==` -> `>` (off by one)", "E-1",
  [(HS, BOUND + "                    return Err(HostError::Invariant(\"approach options exceed their bound\"));",
    BOUND.replace("==", ">", 1) + "                    return Err(HostError::Invariant(\"approach options exceed their bound\"));")])

# ---- E-2: turn_approach ---------------------------------------------------------------
m("turn_approach: approachable test removed", "E-2",
  [(HS, "        if !approachable(self.history.world(), action) {\n            return None;\n        }\n        let CombatAction::UseAbility {",
    "        if false {\n            return None;\n        }\n        let CombatAction::UseAbility {")])
m("turn_approach: mesh passed as None to approach_destination", "E-2",
  [(HS, TAIL, TAIL.replace("self.nav.as_ref().map(|nav| &nav.mesh),", "None,", 1))])
m("turn_approach: destination replaced by the origin [0,0,0]", "E-2",
  [(HS, TAIL, TAIL.replace("        )\n    }", "        )\n        .map(|_| [Fx16_16::ZERO; 3])\n    }", 1))])
m("turn_approach: approach_destination called with actor and target swapped", "E-2",
  [(HS, "        crpg_ai::approach_destination(\n            self.history.world(),\n            actor,\n            ability,\n            target,\n            self.nav.as_ref().map(|nav| &nav.mesh),\n        )\n    }\n\n    /// The approach `actor`",
    "        crpg_ai::approach_destination(\n            self.history.world(),\n            target,\n            ability,\n            actor,\n            self.nav.as_ref().map(|nav| &nav.mesh),\n        )\n    }\n\n    /// The approach `actor`")])

# ---- E-3: the turn-based admission ----------------------------------------------------
m("admit: turn-based class ignores v4 (v3 peers walk)", "E-3",
  [(HS, WALK, WALK.replace("v4 && turn_based", "turn_based", 1))])
m("admit: turn-based class ignores the mode (real time too)", "E-3",
  [(HS, WALK, WALK.replace("v4 && turn_based && ", "v4 && ", 1))])
m("admit: turn-based class ignores the mesh test", "E-3",
  [(HS, WALK, WALK.replace(" && self.nav.is_some()", "", 1))])
m("admit: turn_based reads the mode flipped (RealTime)", "E-3",
  [(HS, ".is_some_and(|combat| combat.mode == EncounterMode::TurnBased);\n                let walk",
    ".is_some_and(|combat| combat.mode == EncounterMode::RealTime);\n                let walk")])
m("admit: intent not rewritten to the move", "E-3",
  [(HS, REWRITE, REWRITE.replace("resolved.intent = Intent::Move(destination);", "let _ = destination;", 1))])
m("admit: intent rewritten to a move to the origin, not the walk's point", "E-3",
  [(HS, REWRITE, REWRITE.replace("Intent::Move(destination)", "Intent::Move([Fx16_16::ZERO; 3])", 1)
                        .replace("            }\n            turn_strike", "                let _ = destination;\n            }\n            turn_strike", 1))])
m("admit: follow-through strike never recorded (`turn_strike` stays None)", "E-3",
  [(HS, REWRITE, REWRITE.replace("turn_strike = Some(action);", "turn_strike = None;", 1))])
m("admit: follow-through legality test dropped (strike attempted even if the walk fell short)", "E-3",
  [(HS, FOLLOW, FOLLOW.replace("if validate_action(self.history.world(), &strike).is_ok() {", "if true {", 1))])
m("admit: follow-through legality test flipped", "E-3",
  [(HS, FOLLOW, FOLLOW.replace(".is_ok() {", ".is_err() {", 1))])
m("admit: follow-through host_action call removed", "E-3",
  [(HS, FOLLOW, FOLLOW.replace("let _ = self.host_action(&strike);", "let _ = &strike;", 1))])
m("admit: follow-through entry removal removed", "E-3",
  [(HS, FOLLOW, FOLLOW.replace("                    self.approaches.remove(&resolved.actor);\n", "", 1))])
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
