#!/usr/bin/env python3
"""Local read-only server for the CRPG Atlas browser (T222).

Serves the built web page from tools/crpg-atlas/web/dist/, the graph at
/graph.json, freshness at /status.json and cited source lines at /source.
Python standard library only; writes nothing anywhere.

Usage:
    python tools/crpg-atlas/serve.py [--graph PATH] [--repo PATH]
        [--port 8765] [--no-browser]
"""

from __future__ import annotations

import argparse
import http.server
import json
import os
import re
import sys
import urllib.parse
import webbrowser

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import atlas  # noqa: E402  (imported from this directory)

MAX_SOURCE_SPAN = 200
DIST_HINT = "cd tools/crpg-atlas/web && npm ci && npm run build"
CONTENT_TYPES = {
    ".html": "text/html; charset=utf-8",
    ".js": "text/javascript; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".json": "application/json; charset=utf-8",
    ".svg": "image/svg+xml",
    ".png": "image/png",
    ".ico": "image/x-icon",
}


class AtlasServer(http.server.ThreadingHTTPServer):
    daemon_threads = True
    allow_reuse_address = True

    def __init__(self, address, handler, graph, repo, dist_dir):
        super().__init__(address, handler)
        self.graph = graph
        self.repo = repo
        self.dist_dir = dist_dir


class AtlasHandler(http.server.BaseHTTPRequestHandler):
    server_version = "CRPGAtlas/0.1"

    def log_message(self, format, *args):  # keep test and console output quiet
        return

    def send_bytes(self, status, body, content_type):
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def send_json(self, status, payload):
        body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_bytes(status, body, "application/json; charset=utf-8")

    def send_text(self, status, text):
        self.send_bytes(status, (text + "\n").encode("utf-8"), "text/plain; charset=utf-8")

    def do_GET(self):
        parsed = urllib.parse.urlsplit(self.path)
        route = parsed.path
        query = urllib.parse.parse_qs(parsed.query, keep_blank_values=True)

        if route == "/graph.json":
            self.send_json(200, self.server.graph)
            return
        if route == "/status.json":
            self.handle_status()
            return
        if route == "/source":
            self.handle_source(query)
            return
        self.handle_static(route)

    def handle_status(self):
        graph = self.server.graph
        freshness = atlas.compute_freshness(graph, self.server.repo)
        snapshot = graph.get("snapshot", {})
        self.send_json(
            200,
            {
                "commit": snapshot.get("commit"),
                "head": freshness.head,
                "fresh": bool(freshness.fresh),
                "stale_reason": freshness.stale_reason,
                "indexed_at": snapshot.get("indexed_at"),
                "schema_version": graph.get("schema_version"),
            },
        )

    def handle_source(self, query):
        raw_path = query.get("path", [None])[0]
        raw_start = query.get("start", [None])[0]
        raw_end = query.get("end", [None])[0]
        if not raw_path or raw_start is None or raw_end is None:
            self.send_text(400, "path, start and end are required")
            return
        try:
            start = int(raw_start)
            end = int(raw_end)
        except ValueError:
            self.send_text(400, "start and end must be integers")
            return
        if start < 1 or end < 1 or end < start:
            self.send_text(400, "start and end must be positive with end >= start")
            return
        if end - start > MAX_SOURCE_SPAN:
            self.send_text(400, f"requested range exceeds {MAX_SOURCE_SPAN} lines")
            return

        path = raw_path
        if "\\" in path:
            self.send_text(400, "backslashes are not allowed")
            return
        if path.startswith("/") or re.match(r"^[A-Za-z]:", path):
            self.send_text(400, "absolute paths are not allowed")
            return
        segments = path.split("/")
        if any(segment == ".." for segment in segments):
            self.send_text(400, "parent segments are not allowed")
            return
        if not path:
            self.send_text(400, "empty path")
            return

        repo_real = os.path.realpath(self.server.repo)
        target = os.path.realpath(os.path.join(self.server.repo, *segments))
        try:
            inside = os.path.commonpath([repo_real, target]) == repo_real
        except ValueError:
            inside = False
        if not inside or target == repo_real:
            self.send_text(400, "path resolves outside the repository")
            return
        if not os.path.isfile(target):
            self.send_text(400, "file does not exist")
            return

        commit = str(self.server.graph.get("snapshot", {}).get("commit", ""))
        block, _ = atlas.read_source_block(
            self.server.repo, commit, {"path": path, "start_line": start, "end_line": end}
        )
        if block.get("error"):
            self.send_text(400, f"cannot read file: {block['error']}")
            return
        changed = block.get("changed")
        lines = [entry["text"] for entry in block.get("lines", [])]
        if block.get("truncated"):
            try:
                with open(target, encoding="utf-8", errors="replace") as handle:
                    file_lines = handle.read().splitlines()
            except OSError as error:
                self.send_text(400, f"cannot read file: {error}")
                return
            last = min(end, len(file_lines))
            lines = (
                [file_lines[number - 1] for number in range(start, last + 1)]
                if start <= len(file_lines)
                else []
            )
        self.send_json(
            200,
            {
                "path": path,
                "start": start,
                "end": end,
                "lines": lines,
                "changed_since_graph": changed,
            },
        )

    def handle_static(self, route):
        dist_real = os.path.realpath(self.server.dist_dir)
        decoded = urllib.parse.unquote(route)
        if decoded in ("", "/"):
            relative = "index.html"
        else:
            relative = decoded.lstrip("/")
        if "\\" in relative:
            self.send_text(404, "not found")
            return
        segments = relative.split("/")
        if any(segment == ".." for segment in segments):
            self.send_text(404, "not found")
            return
        target = os.path.realpath(os.path.join(self.server.dist_dir, *segments))
        try:
            inside = os.path.commonpath([dist_real, target]) == dist_real
        except ValueError:
            inside = False
        if not inside or not os.path.isfile(target):
            self.send_text(404, "not found")
            return
        try:
            with open(target, "rb") as handle:
                body = handle.read()
        except OSError:
            self.send_text(404, "not found")
            return
        extension = os.path.splitext(target)[1].lower()
        content_type = CONTENT_TYPES.get(extension, "application/octet-stream")
        self.send_bytes(200, body, content_type)


def build_parser():
    parser = argparse.ArgumentParser(
        prog="serve.py",
        description="Serve the CRPG Atlas browser locally (read-only, 127.0.0.1 only).",
    )
    parser.add_argument("--graph", default=None, help="graph JSON (default: <repo>/.atlas/graph.json)")
    parser.add_argument("--repo", default=None, help="repository root (default: git top level)")
    parser.add_argument("--port", type=int, default=8765, help="port on 127.0.0.1 (default: 8765)")
    parser.add_argument("--no-browser", action="store_true", help="do not open a browser")
    return parser


def main(argv=None):
    args = build_parser().parse_args(argv)
    try:
        if args.repo:
            if not os.path.isdir(args.repo):
                raise atlas.UsageError(f"repository path is not a directory: {args.repo}")
            repo = os.path.abspath(args.repo)
        else:
            repo = atlas.find_repo_root(os.getcwd())
        graph_path = args.graph or os.path.join(repo, ".atlas", "graph.json")
        graph = atlas.load_graph(graph_path)
    except atlas.UsageError as error:
        print(f"error: {error}", file=sys.stderr)
        return 2
    except atlas.GraphError as error:
        print(f"error: {error}; {atlas.ANALYZER_HINT}", file=sys.stderr)
        return 2

    dist_dir = os.path.join(repo, "tools", "crpg-atlas", "web", "dist")
    if not os.path.isfile(os.path.join(dist_dir, "index.html")):
        print(DIST_HINT, file=sys.stderr)
        return 2

    server = AtlasServer(("127.0.0.1", args.port), AtlasHandler, graph, repo, dist_dir)
    port = server.server_address[1]
    url = f"http://127.0.0.1:{port}/"
    print(url, flush=True)
    if not args.no_browser:
        webbrowser.open(url)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    sys.exit(main())
