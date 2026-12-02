#!/usr/bin/env python3
"""Mutant driver for T053b (crates/crpg-script: interpreter.rs, pages.rs).

Applies one mutant at a time by exact text replacement (CRLF-aware), runs the
crate's tests with CARGO_INCREMENTAL=0, records one JSON line per mutant in
results.jsonl and restores the original bytes in a `finally`.

Each mutant runs the fast command first (the two T053b test binaries); a mutant
the fast command does not kill is re-run on the full command (every test of the
crate) before it is called a survivor.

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
OUT = ROOT / "reviews/T053b/results.jsonl"
TIMEOUT = 900
DUMP = os.environ.get("MUTANT_DUMP")
BASE = ["cargo", "test", "-p", "crpg-script", "--locked", "-j", "2", "--no-fail-fast"]
FAST = BASE + ["--test", "interpreter", "--test", "interpreter_contract"]
FULLCMD = BASE

IP = "crates/crpg-script/src/interpreter.rs"
PG = "crates/crpg-script/src/pages.rs"

M = {}
_n = [0]


def m(desc, item, edits):
    _n[0] += 1
    M["M%02d" % _n[0]] = (desc, item, edits)


def sub(whole, old, new):
    """`whole` with its one `old` replaced by `new` (asserts old is in whole)."""
    assert whole.count(old) == 1, (old, whole.count(old))
    return whole.replace(old, new, 1)


# ---- anchors -------------------------------------------------------------------------
LOWERED = ("        if dispatches == 0 || dispatches > MAX_NODE_DISPATCHES {\n            return None;\n        }\n"
           "        if units == 0 || units > MAX_EXECUTION_UNITS {\n            return None;\n        }\n"
           "        if slices == 0 || slices > MAX_SLICES_PER_ADVANCE {\n            return None;\n        }\n")
MATCHES = ("            (Self::Quest { quest, state }, ScriptEvent::QuestEntered { quest: q, state: s }) => {\n"
           "                quest == q && state == s\n            }\n")
FROM_SIM = ("                let placement = world\n                    .combatants()\n                    .get(*entity)\n"
            "                    .map(|combatant| combatant.placement())\n                    .or_else(|| {\n"
            "                        world\n                            .creatures()\n                            .get(*entity)\n"
            "                            .map(|record| record.placement())\n                    })?;\n")
HEAD = ("        let mut fifo: VecDeque<(usize, ScriptEvent)> = events\n")
POP = "            if let Some((index, event)) = fifo.pop_front() {\n"
SKIP = "                        report.skipped_firings += matches.len() - position;\n"
REMAIN = ("                        for (_, remaining) in &fifo {\n"
          "                            report.skipped_firings += self.matching(remaining).len();\n"
          "                        }\n")
FRESHCAP = "                    if report.slices.len() >= slice_limit {\n                        report.skipped_firings"
RESCAP = "                if report.slices.len() >= slice_limit {\n                    report.deferred_resumes"
RESPUSH = ("                    cause: SliceCause::Resume { holder },\n                    outcome,\n                    dispatches,\n"
           "                    units,\n                });\n                for event in held {\n"
           "                    report.raised.push(event);\n                    fifo.push_back((next_index, event));\n")
DUEPOS = "            } else if due_pos < due.len() {\n"
HOLDER = "                let holder = due[due_pos];\n"
FAULT_FRESH = ("            ExecutionEnd::Faulted(fault) => {\n"
               "                (SliceOutcome::Faulted(fault), dispatches, units, Vec::new())\n")
FAULT_RES = ("            ExecutionEnd::Faulted(fault) => {\n                world.despawn(holder);\n                (\n"
             "                    graph,\n                    SliceOutcome::Faulted(fault),\n"
             "                    dispatches,\n                    units,\n                    Vec::new(),\n")
SUSP_FRESH = ("            ExecutionEnd::Suspended { holder, remaining } => {\n                *world = staged;\n")
SUSP_RES = ("                holder: h,\n                remaining,\n            } => {\n                *world = staged;\n")
COMP_RES = ("            ExecutionEnd::Completed => {\n                staged.despawn(holder);\n                *world = staged;\n")
NOEDGE = ("            let mut staged = world.clone();\n            staged.despawn(holder);\n            *world = staged;\n")
STALE = ("        if stale {\n            world.despawn(holder);\n")
STALE_EXPR = ("            Some(index) => !self.pages[index].is_wait(record.node),\n            None => true,\n")
CHKRES = "                    match result {\n                        Err(error) => {\n"
ACTRES = "                    match effects {\n                        Err(error) => {\n"
EFFLIM = "                            if effects.len() > MAX_PAGE_EFFECTS {\n"
EFFUNIT = ("                            for effect in effects {\n                                units += 1;\n"
           "                                if units > limits.units() {\n")
DISPCHK = "            if dispatches > limits.dispatches() {\n"
UNITCHK = "            units += 1;\n            if units > limits.units() {\n"
PORTSEL = "                            let port = if passed { Port::True } else { Port::False };\n"
WAITREM = ("                        ExecutionEnd::Suspended {\n                            holder,\n                            remaining: *ticks,\n")
ARM2 = "                if !rule.states.iter().any(|entry| entry.id == state) {\n                    return Err(Fault::QuestMoveRefused {"
ARM3 = ("                if !rule.allows_move(from, state) {\n                    return Err(Fault::QuestMoveRefused {\n"
        "                        node,\n                        quest,\n                        from,\n")
ARM1 = ("                let Some(rule) = self.quests.get(&quest) else {\n                    return Err(Fault::QuestMoveRefused {\n"
        "                        node,\n                        quest,\n                        from,\n")
NOOP = "                if from == Some(state) {\n                    return Ok(None);\n                }\n"
SETQ = "                staged.set_quest_state(quest, state);\n"
TRIG = ("    if let Some(problem) = check_trigger(graph, subjects, quest_rules) {\n"
        "        return Some(problem);\n    }\n\n")
SEENPORTS = "    let mut seen_ports: Vec<(Ulid, Port)> = Vec::new();\n"
QBLOCK = ("            let Some(quest) = quest else {\n                return Some(PageProblem {\n"
          "                    object: gid,\n                    pointer: \"/entry/quest\".to_owned(),\n"
          "                    code: ProblemCode::MissingSubject,\n                });\n            };\n")
SBLOCK = ("            let Some(state) = state else {\n                return Some(PageProblem {\n"
          "                    object: gid,\n                    pointer: \"/entry/state\".to_owned(),\n"
          "                    code: ProblemCode::MissingSubject,\n                });\n            };\n")
NEVER = ("        let never = !rule.allows_move(None, state)\n            && rule\n")
NEVERGUARD = "    if call.action_id == QUEST_SET {\n        let never"
SETIDGUARD = "    if call.action_id != QUEST_SET && call.action_id != QUEST_IS {\n"
DANGLE = "        if !node_ids.contains(&edge.from) || !node_ids.contains(&edge.to) {\n"
PORTCHK = "        NodeBody::Check { .. } => matches!(port, Port::True | Port::False),\n"
DUPPORT = "        if seen_ports.contains(&(edge.from, edge.port.clone())) {\n"

# ---- B-1 vocabulary (pages.rs) -----------------------------------------------------------
m("PageVocabulary::new: the action store's error reported as Checks", "B-1",
  [(PG, "ActionSignatureStore::new(Ulid::NIL, action_signatures)\n            .map_err(VocabularyError::Actions)?;",
    "ActionSignatureStore::new(Ulid::NIL, action_signatures)\n            .map_err(VocabularyError::Checks)?;")])
m("quest.is: compares the quest's state with `!=`", "B-1",
  [(PG, "Ok(context.world().quest_state(quest) == Some(state))",
    "Ok(context.world().quest_state(quest) != Some(state))")])
m("quest.is: ignores the state argument (true for any set state)", "B-1",
  [(PG, "Ok(context.world().quest_state(quest) == Some(state))",
    "{ let _ = state; Ok(context.world().quest_state(quest).is_some()) }")])
m("quest.set: effect carries the state in both fields", "B-1",
  [(PG, "        state: object_ref(call, \"state\")?,\n    }])",
    "        state: object_ref(call, \"quest\")?,\n    }])")])
m("MAX_PAGE_EFFECTS 32 -> 33", "D17/B-6",
  [(PG, "pub const MAX_PAGE_EFFECTS: usize = 32;", "pub const MAX_PAGE_EFFECTS: usize = 33;")])

# ---- Limits (D17) ---------------------------------------------------------------------
m("Limits::lowered: units == 0 accepted", "D17",
  [(IP, LOWERED, sub(LOWERED, "units == 0 || units > MAX_EXECUTION_UNITS", "units > MAX_EXECUTION_UNITS"))])
m("Limits::lowered: slices == 0 accepted", "D17",
  [(IP, LOWERED, sub(LOWERED, "slices == 0 || slices > MAX_SLICES_PER_ADVANCE", "slices > MAX_SLICES_PER_ADVANCE"))])
m("Limits::lowered: dispatches == DEFAULT refused (`>` -> `>=`)", "D17",
  [(IP, LOWERED, sub(LOWERED, "dispatches > MAX_NODE_DISPATCHES", "dispatches >= MAX_NODE_DISPATCHES"))])
m("Limits::lowered: units above DEFAULT accepted (check removed)", "D17",
  [(IP, LOWERED, sub(LOWERED, "units == 0 || units > MAX_EXECUTION_UNITS", "units == 0"))])

# ---- B-2 startup problems -----------------------------------------------------------------
m("new: duplicate-graph pages still checked and compiled (`continue` removed)", "B-2",
  [(IP, "            if duplicate_graphs.contains(&graph.id) {\n                continue;\n            }\n", "")])
m("new: duplicated quests stay in the quest rules", "B-2",
  [(IP, "            if !duplicate_quests.contains(&quest.id) {\n", "            if true {\n")])
m("new: problems not sorted by object then pointer", "B-2",
  [(IP, "            problems.sort_by(|left, right| {\n                (left.object, left.pointer.as_str()).cmp(&(right.object, right.pointer.as_str()))\n            });\n", "")])
m("new: problems sorted by pointer first, then object", "B-2",
  [(IP, "(left.object, left.pointer.as_str()).cmp(&(right.object, right.pointer.as_str()))",
    "(left.pointer.as_str(), left.object).cmp(&(right.pointer.as_str(), right.object))")])
m("check_page: duplicate-node check dropped", "B-2.1",
  [(IP, "        if !seen_nodes.insert(node.id) {\n", "        if false && !seen_nodes.insert(node.id) {\n")])
m("check_page: missing-start check dropped", "B-2.2",
  [(IP, "    if !node_ids.contains(&graph.start) {\n", "    if false {\n")])
m("check_page: trigger judged after the nodes, not before", "B-2.3/4",
  [(IP, TRIG, ""),
   (IP, SEENPORTS, TRIG + SEENPORTS)])
m("check_trigger: state checked before quest (QuestStateChange{None,None})", "B-2.3",
  [(IP, QBLOCK + SBLOCK, SBLOCK + QBLOCK)])
m("check_call: `quest.is` skips the quest/state argument rules", "B-2.4",
  [(IP, SETIDGUARD, "    if call.action_id != QUEST_SET {\n")])
m("check_call: QuestMoveNeverAllowed also judges `quest.is`", "B-2.4",
  [(IP, NEVERGUARD, "    if true {\n        let never")])
m("check_call: never-allowed needs only one of the two tests (`&&` -> `||`)", "B-2.4",
  [(IP, NEVER, "        let never = !rule.allows_move(None, state)\n            || rule\n")])
m("check_page: dangling edge judged on its source only", "B-2.5",
  [(IP, DANGLE, "        if !node_ids.contains(&edge.from) {\n")])
m("check_page: dangling edge judged on its target only", "B-2.5",
  [(IP, DANGLE, "        if !node_ids.contains(&edge.to) {\n")])
m("port_allowed: a check takes the `next` port too", "B-2.5",
  [(IP, PORTCHK, "        NodeBody::Check { .. } => matches!(port, Port::True | Port::False | Port::Next),\n")])
m("check_page: duplicate port judged on the source node only", "B-2.5",
  [(IP, DUPPORT, "        if seen_ports.iter().any(|(from, _)| *from == edge.from) {\n")])

# ---- B-3 matching -----------------------------------------------------------------------
m("matches: Tag compared case-insensitively", "B-3",
  [(IP, "DeathSubject::Tag(tag) => index.tags_of(*placement).contains(tag),",
    "DeathSubject::Tag(tag) => index.tags_of(*placement).iter().any(|t| t.eq_ignore_ascii_case(tag)),")])
m("matches: an unindexed placement matches every Prefab page", "B-3",
  [(IP, "DeathSubject::Prefab(target) => index.prefab_of(*placement) == Some(*target),",
    "DeathSubject::Prefab(target) => index.prefab_of(*placement).map_or(true, |p| p == *target),")])
m("matches: Any matches only indexed placements", "B-3/R18",
  [(IP, "DeathSubject::Any => true,", "DeathSubject::Any => index.contains_placement(*placement),")])
m("matches: quest event needs the quest or the state (`&&` -> `||`)", "B-3",
  [(IP, MATCHES, MATCHES.replace("quest == q && state == s", "quest == q || state == s"))])
m("matches: quest event compares the quest only", "B-3",
  [(IP, MATCHES, MATCHES.replace("quest == q && state == s", "quest == q"))])
m("matches: quest event compares the state only", "B-3",
  [(IP, MATCHES, MATCHES.replace("quest == q && state == s", "state == s"))])
m("new: compiled pages not sorted by id (matching and resume lookup)", "B-3",
  [(IP, "        compiled.sort_by_key(|page| page.graph);\n", "")])
m("SubjectIndex::new: facts not sorted before the duplicate scan", "B-3",
  [(IP, "        facts.sort_by_key(|fact| fact.placement);\n", "")])
m("SubjectIndex::new: tags not de-duplicated (observable by PartialEq only)", "B-3",
  [(IP, "            tags.dedup();\n", "")])

# ---- B-4 intake ----------------------------------------------------------------------------
m("from_sim: creature record read before the combatant", "B-4",
  [(IP, FROM_SIM, sub(sub(FROM_SIM, ".combatants()", ".creatures_X()"), ".creatures()", ".combatants()").replace(".creatures_X()", ".creatures()").replace(".map(|combatant| combatant.placement())", ".map(|record| record.placement_X())").replace(".map(|record| record.placement())", ".map(|combatant| combatant.placement())").replace(".placement_X()", ".placement()"))])
m("from_sim: a Died with no placement yields a NIL placement instead of None", "B-4",
  [(IP, FROM_SIM, FROM_SIM.replace("})?;", "}).unwrap_or(Ulid::NIL);", 1))])
m("advance: drains the world's event queue", "B-4",
  [(IP, HEAD, "        world.events_mut().drain();\n" + HEAD)])

# ---- B-5 scheduling ------------------------------------------------------------------------
m("advance: resumes run before the event FIFO", "B-5",
  [(IP, POP, "            if let Some((index, event)) = if due_pos < due.len() { None } else { fifo.pop_front() } {\n")])
m("advance: FIFO taken from the back (LIFO)", "B-5",
  [(IP, POP, POP.replace("pop_front", "pop_back"))])
m("advance: raised events keep the same index (next_index not advanced)", "B-5",
  [(IP, "                        fifo.push_back((next_index, event));\n                        next_index += 1;\n",
    "                        fifo.push_back((next_index, event));\n")])
m("advance: a resumed slice's raised events are not queued", "B-5",
  [(IP, RESPUSH, RESPUSH.replace("                    fifo.push_back((next_index, event));\n", "", 1))])
m("advance: skip count leaves out the current event's own page", "B-5",
  [(IP, SKIP, "                        report.skipped_firings += matches.len() - position - 1;\n")])
m("advance: skip count ignores the events still queued", "B-5",
  [(IP, REMAIN, "                        let _ = &fifo;\n")])
m("advance: cap tested with `>` on a firing (one slice too many)", "B-5",
  [(IP, FRESHCAP, FRESHCAP.replace(">=", ">", 1))])
m("advance: cap tested with `>` on a resume (one slice too many)", "B-5",
  [(IP, RESCAP, RESCAP.replace(">=", ">", 1))])
m("advance: due holders resumed in descending EntityId order", "B-5",
  [(IP, HOLDER, "                let holder = due[due.len() - 1 - due_pos];\n")])
m("advance: due list refreshed per resume (a holder made due in the call is resumed)", "B-5",
  [(IP, "        let due = world.due_continuations();\n", "        let mut due = world.due_continuations();\n"),
   (IP, DUEPOS, "            } else if { due = world.due_continuations(); due_pos < due.len() } {\n")])

# ---- B-6 slice ----------------------------------------------------------------------------
m("execute: dispatch limit tested with `>=`", "B-6",
  [(IP, DISPCHK, DISPCHK.replace(">", ">=", 1))])
m("execute: node-entry unit limit tested with `>=`", "B-6",
  [(IP, UNITCHK, UNITCHK.replace("> limits", ">= limits", 1))])
m("execute: per-effect unit not charged", "B-6",
  [(IP, EFFUNIT, EFFUNIT.replace("                                units += 1;\n", "", 1))])
m("execute: per-effect unit limit tested with `>=`", "B-6",
  [(IP, EFFUNIT, EFFUNIT.replace("units > limits", "units >= limits", 1))])
m("execute: effect limit tested with `>=`", "B-6",
  [(IP, EFFLIM, EFFLIM.replace(">", ">=", 1))])
m("execute: check ports swapped (true selects the false edge)", "B-6",
  [(IP, PORTSEL, "                            let port = if passed { Port::False } else { Port::True };\n")])
m("execute: a failing check handler selects `false` instead of faulting", "B-6",
  [(IP, CHKRES, CHKRES.replace("match result {", "match result.or_else(|_| Ok::<bool, HandlerError>(false)) {", 1))])
m("execute: a failing action handler is an empty effect list", "B-6",
  [(IP, ACTRES, ACTRES.replace("match effects {", "match effects.or_else(|_| Ok::<Vec<PageEffect>, HandlerError>(Vec::new())) {", 1))])
m("execute: effects applied in reverse order", "B-6",
  [(IP, EFFUNIT, EFFUNIT.replace("for effect in effects {", "for effect in effects.into_iter().rev() {", 1))])
m("execute: wait reports one remaining tick more than authored", "B-8",
  [(IP, WAITREM, WAITREM.replace("remaining: *ticks,", "remaining: *ticks + 1,", 1))])

# ---- B-7 quest moves -----------------------------------------------------------------------
m("apply_effect: state-not-in-states arm removed", "B-7",
  [(IP, ARM2, ARM2.replace("if !rule.states", "if false && !rule.states", 1))])
m("apply_effect: no-op rule (from == to) removed", "B-7",
  [(IP, NOOP, NOOP.replace("if from == Some(state) {", "if false && from == Some(state) {", 1))])
m("apply_effect: no-op rule raises the event again", "B-7",
  [(IP, NOOP, NOOP.replace("return Ok(None);", "return Ok(Some(ScriptEvent::QuestEntered { quest, state }));", 1))])
m("apply_effect: allows_move refusal removed", "B-7",
  [(IP, ARM3, ARM3.replace("if !rule.allows_move(from, state) {", "if false && !rule.allows_move(from, state) {", 1))])
m("apply_effect: refusal from allows_move reports `from: None`", "B-7",
  [(IP, ARM3, ARM3.replace("                        from,\n", "                        from: None,\n", 1))])
m("apply_effect: unknown-quest refusal reports `from: None`", "B-7",
  [(IP, ARM1, ARM1.replace("                        from,\n", "                        from: None,\n", 1))])
m("apply_effect: world write removed (event raised, state unchanged)", "B-7",
  [(IP, SETQ, "")])

# ---- B-8 commit / suspend / resume / fault -------------------------------------------------------
m("run_fresh_slice: a faulted slice publishes its staged world", "B-8",
  [(IP, FAULT_FRESH, FAULT_FRESH + "                *world = staged;\n")])
m("run_fresh_slice: a faulted slice keeps its held events", "B-8",
  [(IP, FAULT_FRESH, FAULT_FRESH.replace("Vec::new()", "held", 1))])
m("run_resume: a faulted slice keeps its held events", "B-8",
  [(IP, FAULT_RES, FAULT_RES.replace("Vec::new(),", "held,", 1))])
m("run_resume: a faulted resume does not end its holder", "B-8",
  [(IP, FAULT_RES, FAULT_RES.replace("                world.despawn(holder);\n", "", 1))])
m("run_resume: a completed resume does not despawn its holder", "B-8",
  [(IP, COMP_RES, COMP_RES.replace("                staged.despawn(holder);\n", "", 1))])
m("run_resume: a wait with no next edge leaves its holder alive", "B-8",
  [(IP, NOEDGE, NOEDGE.replace("            staged.despawn(holder);\n", "", 1))])
m("run_fresh_slice: a suspended slice does not publish its staged world", "B-8",
  [(IP, SUSP_FRESH, SUSP_FRESH.replace("                *world = staged;\n", "", 1))])
m("run_resume: a re-suspended slice does not publish its staged world", "B-8",
  [(IP, SUSP_RES, SUSP_RES.replace("                *world = staged;\n", "", 1))])
m("run_resume: a stale holder is reported but not removed", "B-8",
  [(IP, STALE, "        if stale {\n")])
m("run_resume: staleness tests the graph only, not that the node is a wait", "B-8",
  [(IP, STALE_EXPR, "            Some(_) => false,\n            None => true,\n")])

KEEP = {"M%02d" % n for n in (1, 2, 3, 5, 6, 7, 10, 11, 13, 14, 16, 17, 19, 20, 21, 23, 25, 26, 28, 30,
                              31, 34, 36, 37, 40, 42, 43, 45, 46, 51, 53, 55, 58, 60, 61, 63, 66, 69, 72, 73)}
for _k in list(M):
    if _k not in KEEP:
        del M[_k]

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
        if old == new:
            raise ValueError(f"{name}: edit changes nothing: {old[:70]!r}")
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
        rc, out, to = run_cargo(FULLCMD)
        status, failed = classify(rc, out, to)
        tail = [ln for ln in out.splitlines() if "test result" in ln]
        print("baseline full", "pass" if status == "survived" else status, "rc", rc, failed,
              len(tail), "result lines", flush=True)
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
                    frc, fout, fto = run_cargo(FULLCMD)
                    fstatus, ffailed = classify(frc, fout, fto)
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
