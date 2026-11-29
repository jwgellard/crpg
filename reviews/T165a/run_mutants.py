#!/usr/bin/env python3
"""Mutant driver for T165a (crates/crpg-server host.rs, host/ai.rs).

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
OUT = ROOT / "reviews/T165a/results.jsonl"
TIMEOUT = 900
DUMP = os.environ.get("MUTANT_DUMP")
BASE = ["cargo", "test", "-p", "crpg-server", "--locked", "-j", "2", "--no-fail-fast"]
FAST = BASE + ["--test", "host_rt_fight", "--test", "host_engage", "--lib"]
FULLCMD = BASE
FLAKE = "quic_admitted_schedule_matches_in_memory"

HS = "crates/crpg-server/src/host.rs"
AI = "crates/crpg-server/src/host/ai.rs"

M = {}
_n = [0]


def m(desc, item, edits):
    _n[0] += 1
    M["M%02d" % _n[0]] = (desc, item, edits)


# ---- S-1: the setting and the turn-based branch -------------------------------------
m("single_player() fight_mode TurnBased -> RealTime", "S-1",
  [(HS, '.expect("the single-player bits are defined toggles"),\n            turn_timer_ms: None,\n            fight_mode: EncounterMode::TurnBased,',
    '.expect("the single-player bits are defined toggles"),\n            turn_timer_ms: None,\n            fight_mode: EncounterMode::RealTime,')])
m("multiplayer() fight_mode TurnBased -> RealTime", "S-1",
  [(HS, "auto_pause: AutoPauseToggles::default(),\n            turn_timer_ms: None,\n            fight_mode: EncounterMode::TurnBased,",
    "auto_pause: AutoPauseToggles::default(),\n            turn_timer_ms: None,\n            fight_mode: EncounterMode::RealTime,")])
m("advance: TurnBased arm makes no request", "S-1 / S-2",
  [(HS, "EncounterMode::TurnBased => self.request_mode_op(EncounterMode::TurnBased)?,",
    "EncounterMode::TurnBased => {}")])
m("advance: TurnBased and RealTime arms swapped", "S-1 / S-2",
  [(HS, "EncounterMode::TurnBased => self.request_mode_op(EncounterMode::TurnBased)?,\n                EncounterMode::RealTime => self.engaged = true,",
    "EncounterMode::TurnBased => self.engaged = true,\n                EncounterMode::RealTime => self.request_mode_op(EncounterMode::TurnBased)?,")])

# ---- S-2: the engaged latch ---------------------------------------------------------
m("advance: RealTime arm no longer latches", "S-2",
  [(HS, "EncounterMode::RealTime => self.engaged = true,", "EncounterMode::RealTime => {}")])
m("advance: TurnBased arm also latches engaged", "S-2",
  [(HS, "EncounterMode::TurnBased => self.request_mode_op(EncounterMode::TurnBased)?,",
    "EncounterMode::TurnBased => {\n                    self.request_mode_op(EncounterMode::TurnBased)?;\n                    self.engaged = true;\n                }")])
m("advance: RealTime arm also requests turn-based", "S-2",
  [(HS, "EncounterMode::RealTime => self.engaged = true,",
    "EncounterMode::RealTime => {\n                    self.request_mode_op(EncounterMode::TurnBased)?;\n                    self.engaged = true;\n                }")])
m("advance: real-time latch also set on every tick (engagement_due `|| fight_mode == RealTime`)", "S-2",
  [(HS, "        if crpg_sim::engagement_due(self.history.world()) {\n            match self.settings.fight_mode {",
    "        if crpg_sim::engagement_due(self.history.world())\n            || self.settings.fight_mode == EncounterMode::RealTime\n        {\n            match self.settings.fight_mode {")])
m("tick() latches engaged when engagement_due after the history tick", "S-2",
  [(HS, '            .map_err(|_| HostError::Invariant("tick refused by the history caps"))?;\n        // C-5:',
    '            .map_err(|_| HostError::Invariant("tick refused by the history caps"))?;\n        if crpg_sim::engagement_due(self.history.world())\n            && self.settings.fight_mode == EncounterMode::RealTime\n        {\n            self.engaged = true;\n        }\n        // C-5:')])
m("advance: paused branch latches engaged when engagement_due (real-time fight_mode)", "S-2",
  [(HS, "        if self.paused.is_some() {\n            return Ok(AdvanceReport {\n                ticked: false,",
    "        if self.paused.is_some() {\n            if crpg_sim::engagement_due(self.history.world())\n                && self.settings.fight_mode == EncounterMode::RealTime\n            {\n                self.engaged = true;\n            }\n            return Ok(AdvanceReport {\n                ticked: false,")])
m("constructor: engaged initial false -> true", "S-2",
  [(HS, "            ai_turn: None,\n            engaged: false,", "            ai_turn: None,\n            engaged: true,")])
m("advance: latch is cleared when engagement is no longer due", "S-2",
  [(HS, "                EncounterMode::RealTime => self.engaged = true,\n            }\n        }\n",
    "                EncounterMode::RealTime => self.engaged = true,\n            }\n        } else {\n            self.engaged = false;\n        }\n")])

# ---- S-3: drive_ai real-time gate -----------------------------------------------------
GATE = "if !combat.definition.engage.is_empty() && !self.engaged {"
m("drive_ai: S-3 gate removed", "S-3", [(AI, GATE, "if false {")])
m("drive_ai: S-3 gate ignores `no trigger` (is_empty not negated)", "S-3",
  [(AI, GATE, "if combat.definition.engage.is_empty() && !self.engaged {")])
m("drive_ai: S-3 gate condition flipped (`engaged` not negated)", "S-3",
  [(AI, GATE, "if !combat.definition.engage.is_empty() && self.engaged {")])

# ---- S-4: ai_due ----------------------------------------------------------------------
m("ai_due: closed check removed", "S-4",
  [(HS, "    pub fn ai_due(&self, actors: &[EntityId]) -> bool {\n        if self.closed {\n            return false;\n        }",
    "    pub fn ai_due(&self, actors: &[EntityId]) -> bool {\n        if false {\n            return false;\n        }")])
m("ai_due: turn-based ignores `actors` (head only needs to exist)", "S-4",
  [(HS, "EncounterMode::TurnBased => combat.active.is_some_and(|head| actors.contains(&head)),",
    "EncounterMode::TurnBased => combat.active.is_some(),")])
m("ai_due: elapsed cap `>=` -> `>`", "S-4",
  [(HS, "                if clock.elapsed >= crpg_sim::RT_CLOCK_MAX\n                    || !crpg_sim::fight_is_live(world)",
    "                if clock.elapsed > crpg_sim::RT_CLOCK_MAX\n                    || !crpg_sim::fight_is_live(world)")])
m("ai_due: elapsed cap check removed", "S-4",
  [(HS, "                if clock.elapsed >= crpg_sim::RT_CLOCK_MAX\n                    || !crpg_sim::fight_is_live(world)",
    "                if false\n                    || !crpg_sim::fight_is_live(world)")])
m("ai_due: fight_is_live check removed", "S-4",
  [(HS, "                    || !crpg_sim::fight_is_live(world)\n                    || (!combat.definition.engage.is_empty() && !self.engaged)",
    "                    || (!combat.definition.engage.is_empty() && !self.engaged)")])
m("ai_due: engage/engaged gate removed", "S-4",
  [(HS, "\n                    || (!combat.definition.engage.is_empty() && !self.engaged)\n                {", "\n                {")])
m("ai_due: engage gate ignores `no trigger` (`!self.engaged` alone)", "S-4",
  [(HS, "|| (!combat.definition.engage.is_empty() && !self.engaged)", "|| !self.engaged")])
m("ai_due: timeline key `<=` -> `<`", "S-4",
  [(HS, "i64::from(key.0) <= clock.elapsed as i64\n                        && actors.contains(&entity)",
    "i64::from(key.0) < clock.elapsed as i64\n                        && actors.contains(&entity)")])
m("ai_due: timeline key test removed", "S-4",
  [(HS, "i64::from(key.0) <= clock.elapsed as i64\n                        && actors.contains(&entity)",
    "true\n                        && actors.contains(&entity)")])
m("ai_due: actors filter removed", "S-4",
  [(HS, "                        && actors.contains(&entity)\n                        && world\n                            .combatants()",
    "                        && world\n                            .combatants()")])
m("ai_due: dead-combatant filter removed", "S-4",
  [(HS, "                        && world\n                            .combatants()\n                            .get(entity)\n                            .is_some_and(|state| !state.dead())",
    "                        && world.combatants().get(entity).is_some()")])

# ---- S-5: legal_orders ----------------------------------------------------------------
LO = "    pub fn legal_orders(&self, peer: PeerHandle) -> Result<Vec<LegalIntent>, HostError> {\n"
m("legal_orders: closed check removed", "S-5",
  [(HS, LO + "        if self.closed {\n            return Err(HostError::Closed);\n        }",
    LO + "        if false {\n            return Err(HostError::Closed);\n        }")])
m("legal_orders: real-time mode check removed", "S-5",
  [(HS, "        if combat.mode != EncounterMode::RealTime\n            || clock.elapsed >= crpg_sim::RT_CLOCK_MAX",
    "        if clock.elapsed >= crpg_sim::RT_CLOCK_MAX")])
m("legal_orders: elapsed cap `>=` -> `>`", "S-5",
  [(HS, "            || clock.elapsed >= crpg_sim::RT_CLOCK_MAX\n            || !crpg_sim::fight_is_live(world)\n        {\n            return Ok(Vec::new());",
    "            || clock.elapsed > crpg_sim::RT_CLOCK_MAX\n            || !crpg_sim::fight_is_live(world)\n        {\n            return Ok(Vec::new());")])
m("legal_orders: fight_is_live check removed", "S-5",
  [(HS, "            || clock.elapsed >= crpg_sim::RT_CLOCK_MAX\n            || !crpg_sim::fight_is_live(world)\n        {",
    "            || clock.elapsed >= crpg_sim::RT_CLOCK_MAX\n        {")])
m("legal_orders: v1/v2 replica map yields no id (`None => None`)", "S-5",
  [(HS, "            None => session.map.get(&entity).copied(),\n        };\n        let mut orders",
    "            None => None,\n        };\n        let mut orders")])
m("legal_orders: v3 session reads the v1/v2 map instead of the view", "S-5",
  [(HS, "            Some(v3) => v3.view.net_id(key_of(world, entity)),\n            None => session.map.get(&entity).copied(),\n        };\n        let mut orders",
    "            Some(_) => session.map.get(&entity).copied(),\n            None => session.map.get(&entity).copied(),\n        };\n        let mut orders")])
m("legal_orders: dead-combatant filter removed", "S-5",
  [(HS, "                .is_some_and(|state| !state.dead());\n            if !live {\n                continue;\n            }\n            let Some(actor_net)",
    "                .is_some();\n            if !live {\n                continue;\n            }\n            let Some(actor_net)")])
m("legal_orders: grant `present` test dropped", "S-5",
  [(HS, ".is_some_and(|grant| grant.present && grant.action_actor);\n            if !eligible {\n                continue;\n            }\n            match legal_actions",
    ".is_some_and(|grant| grant.action_actor);\n            if !eligible {\n                continue;\n            }\n            match legal_actions")])
m("legal_orders: grant `action_actor` test dropped", "S-5",
  [(HS, ".is_some_and(|grant| grant.present && grant.action_actor);\n            if !eligible {\n                continue;\n            }\n            match legal_actions",
    ".is_some_and(|grant| grant.present);\n            if !eligible {\n                continue;\n            }\n            match legal_actions")])
m("legal_orders: ineligible actor ends the loop (`continue` -> `break`)", "S-5",
  [(HS, "            if !eligible {\n                continue;\n            }\n            match legal_actions",
    "            if !eligible {\n                break;\n            }\n            match legal_actions")])
m("legal_orders: actor without a replica id ends the loop (`continue` -> `break`)", "S-5",
  [(HS, "            let Some(actor_net) = net_of(entity) else {\n                continue;\n            };\n            let eligible",
    "            let Some(actor_net) = net_of(entity) else {\n                break;\n            };\n            let eligible")])
m("legal_orders: LegalActionsError::Actor ends the call with an empty list", "S-5",
  [(HS, "                Err(LegalActionsError::Actor(_)) => {}\n                Err(LegalActionsError::TooManyOptions { .. }) => {\n                    return Err(HostError::Invariant(\"legal options exceed their bound\"));",
    "                Err(LegalActionsError::Actor(_)) => return Ok(Vec::new()),\n                Err(LegalActionsError::TooManyOptions { .. }) => {\n                    return Err(HostError::Invariant(\"legal options exceed their bound\"));")])
m("legal_orders: TooManyOptions swallowed instead of Invariant", "S-5",
  [(HS, "                Err(LegalActionsError::TooManyOptions { .. }) => {\n                    return Err(HostError::Invariant(\"legal options exceed their bound\"));\n                }",
    "                Err(LegalActionsError::TooManyOptions { .. }) => {}")])
m("legal_orders: control set walked in descending order", "S-5",
  [(HS, "        for &entity in &session.control {\n            let live = world\n                .combatants()\n                .get(entity)\n                .is_some_and(|state| !state.dead());\n            if !live {",
    "        for &entity in session.control.iter().rev() {\n            let live = world\n                .combatants()\n                .get(entity)\n                .is_some_and(|state| !state.dead());\n            if !live {")])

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
