"""Stdlib-only validator for the CRPG Atlas graph (CRPG Atlas analyzer, T220).

Adapted from tools/crpg-atlas/spike/validate_graph.py (Phase 0, T218); the
spike file is the Phase 0 record and is not edited. Implements the JSON Schema
subset graph.schema.json uses ($ref, $defs, type, enum, const, required,
properties, additionalProperties, items, minItems, minLength, minimum, pattern,
oneOf, allOf, if/then/else, not), plus the referential checks a schema cannot
express (unique ids, endpoint existence, id prefix matches kind). No jsonschema
package.

usage: python -I validate_graph.py <graph.schema.json> <graph.json>
"""
import json
import re
import sys


class Invalid(Exception):
    pass


def _type_ok(value, t):
    if t == "object":
        return isinstance(value, dict)
    if t == "array":
        return isinstance(value, list)
    if t == "string":
        return isinstance(value, str)
    if t == "integer":
        return isinstance(value, int) and not isinstance(value, bool)
    if t == "number":
        return isinstance(value, (int, float)) and not isinstance(value, bool)
    if t == "boolean":
        return isinstance(value, bool)
    if t == "null":
        return value is None
    raise ValueError("unsupported type " + t)


def errors(value, schema, root, path="$"):
    """Return a list of error strings (empty = valid)."""
    errs = []
    if "$ref" in schema:
        ref = schema["$ref"]
        assert ref.startswith("#/"), ref
        target = root
        for part in ref[2:].split("/"):
            target = target[part]
        errs += errors(value, target, root, path)
        rest = {k: v for k, v in schema.items() if k not in ("$ref", "description")}
        if rest:
            errs += errors(value, rest, root, path)
        return errs
    if "type" in schema:
        types = schema["type"] if isinstance(schema["type"], list) else [schema["type"]]
        if not any(_type_ok(value, t) for t in types):
            return [f"{path}: expected {types}, got {type(value).__name__}"]
    if "const" in schema and value != schema["const"]:
        errs.append(f"{path}: expected const {schema['const']!r}, got {value!r}")
    if "enum" in schema and value not in schema["enum"]:
        errs.append(f"{path}: {value!r} not in {schema['enum']}")
    if isinstance(value, str):
        if "minLength" in schema and len(value) < schema["minLength"]:
            errs.append(f"{path}: string shorter than {schema['minLength']}")
        if "pattern" in schema and not _regex(schema["pattern"]).search(value):
            errs.append(f"{path}: {value!r} does not match {schema['pattern']}")
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        if "minimum" in schema and value < schema["minimum"]:
            errs.append(f"{path}: {value} < minimum {schema['minimum']}")
    if isinstance(value, list):
        if "minItems" in schema and len(value) < schema["minItems"]:
            errs.append(f"{path}: fewer than {schema['minItems']} items")
        if "items" in schema:
            for i, item in enumerate(value):
                errs += errors(item, schema["items"], root, f"{path}[{i}]")
    if isinstance(value, dict):
        for key in schema.get("required", []):
            if key not in value:
                errs.append(f"{path}: missing required '{key}'")
        props = schema.get("properties", {})
        addl = schema.get("additionalProperties", True)
        for key, val in value.items():
            if key in props:
                errs += errors(val, props[key], root, f"{path}.{key}")
            elif addl is False:
                errs.append(f"{path}: unexpected property '{key}'")
            elif isinstance(addl, dict):
                errs += errors(val, addl, root, f"{path}.{key}")
    if "oneOf" in schema:
        ok = [not errors(value, s, root, path) for s in schema["oneOf"]]
        if sum(ok) != 1:
            errs.append(f"{path}: matches {sum(ok)} of oneOf (need exactly 1)")
    if "anyOf" in schema:
        if not any(not errors(value, s, root, path) for s in schema["anyOf"]):
            errs.append(f"{path}: matches none of anyOf")
    for sub in schema.get("allOf", []):
        errs += errors(value, sub, root, path)
    if "not" in schema and not errors(value, schema["not"], root, path):
        errs.append(f"{path}: must not match {schema['not']}")
    if "if" in schema:
        cond = not errors(value, schema["if"], root, path)
        if cond and "then" in schema:
            errs += errors(value, schema["then"], root, path)
        if not cond and "else" in schema:
            errs += errors(value, schema["else"], root, path)
    return errs


_rx = {}


def _regex(p):
    if p not in _rx:
        _rx[p] = re.compile(p)
    return _rx[p]


def referential_errors(graph):
    errs = []
    ids = {}
    for n in graph["nodes"]:
        if n["id"] in ids:
            errs.append(f"duplicate node id {n['id']}")
        ids[n["id"]] = n
        prefix = n["id"].split(":", 1)[0]
        if prefix != n["kind"]:
            errs.append(f"node {n['id']}: id prefix '{prefix}' != kind '{n['kind']}'")
    seen = set()
    for e in graph["edges"]:
        if e["id"] in seen:
            errs.append(f"duplicate edge id {e['id']}")
        seen.add(e["id"])
        if e["from"] not in ids:
            errs.append(f"edge {e['id']}: from {e['from']} is not a node")
        if e["to"] is not None and e["to"] not in ids:
            errs.append(f"edge {e['id']}: to {e['to']} is not a node")
        if e["graph_revision"] != graph["graph_revision"]:
            errs.append(f"edge {e['id']}: graph_revision differs from the snapshot")
        for c in e.get("unresolved", {}).get("candidates", []):
            if c.get("node_id") and c["node_id"] not in ids:
                errs.append(f"edge {e['id']}: candidate {c['node_id']} is not a node")
    return errs


def validate_files(schema_path, graph_path):
    with open(schema_path, encoding="utf-8") as f:
        schema = json.load(f)
    with open(graph_path, encoding="utf-8") as f:
        graph = json.load(f)
    errs = errors(graph, schema, schema)
    if not errs:
        errs += referential_errors(graph)
    return errs


def main():
    errs = validate_files(sys.argv[1], sys.argv[2])
    for e in errs[:50]:
        print("INVALID:", e)
    if errs:
        print(f"{len(errs)} error(s)")
        return 1
    print("graph valid against schema")
    return 0


if __name__ == "__main__":
    sys.exit(main())
