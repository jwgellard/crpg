#!/usr/bin/env python3
"""Tests for tools/crpg-atlas/serve.py (T222)."""

from __future__ import annotations

import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import unittest
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SERVE = ROOT / "tools" / "crpg-atlas" / "serve.py"


def git(repo: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )


def must_git(repo: Path, *args: str) -> str:
    result = git(repo, *args)
    if result.returncode != 0:
        raise AssertionError(f"git {' '.join(args)} failed: {result.stderr}")
    return result.stdout.strip()


def init_repo(repo: Path) -> None:
    must_git(repo, "init", "-q")
    must_git(repo, "config", "user.email", "test@example.com")
    must_git(repo, "config", "user.name", "Test User")
    must_git(repo, "config", "commit.gpgsign", "false")


def commit_all(repo: Path, message: str) -> str:
    must_git(repo, "add", "-A")
    must_git(repo, "commit", "-q", "-m", message)
    return must_git(repo, "rev-parse", "HEAD")


def make_graph(commit: str) -> dict:
    return {
        "schema_version": "crpg-atlas-graph/0.2",
        "graph_revision": "sha256:" + "0" * 64,
        "snapshot": {
            "commit": commit,
            "ref": "HEAD",
            "indexed_at": "2026-12-26T00:00:00Z",
            "tools": [{"name": "fixture", "version": "1"}],
            "cfg_context": {"target": "fixture", "features": "none", "cfg_test": "on", "notes": []},
            "files": {"parsed": 1, "skipped": [], "failed": []},
            "unresolved_counts": {"by_edge_kind": {}, "broken_doc_links": 0, "unmapped_reference_sites": 0},
            "checks": [],
            "known_gaps": [],
        },
        "nodes": [
            {
                "id": "crate:crates/alpha/Cargo.toml#alpha",
                "kind": "crate",
                "name": "alpha",
                "path": "crates/alpha/Cargo.toml",
                "provenance": {"extractor": {"name": "fixture", "version": "1"}},
            }
        ],
        "edges": [],
    }


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def http_get(url: str) -> tuple[int, str, bytes]:
    try:
        with urllib.request.urlopen(url, timeout=5) as response:
            return response.status, response.headers.get("Content-Type", ""), response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.headers.get("Content-Type", ""), error.read()


class ServeFixture:
    def __init__(self, tmp: str, with_dist: bool = True, with_graph: bool = True) -> None:
        self.tmp = Path(tmp)
        self.repo = self.tmp / "repo"
        self.repo.mkdir()
        init_repo(self.repo)
        (self.repo / "src").mkdir()
        (self.repo / "src" / "a.rs").write_text(
            "".join(f"line {index}\n" for index in range(1, 31)), encoding="utf-8"
        )
        (self.repo / "src" / "b.rs").write_text("fn b() {}\n", encoding="utf-8")
        self.commit = commit_all(self.repo, "initial")
        self.graph_path = self.tmp / "graph.json"
        if with_graph:
            self.graph_path.write_text(json.dumps(make_graph(self.commit)), encoding="utf-8")
        self.dist = self.repo / "tools" / "crpg-atlas" / "web" / "dist"
        if with_dist:
            self.dist.mkdir(parents=True)
            (self.dist / "index.html").write_text("<!doctype html><title>atlas</title>\n", encoding="utf-8")
            (self.dist / "atlas.js").write_text("console.log('atlas');\n", encoding="utf-8")
            (self.dist / "atlas.css").write_text("body { margin: 0; }\n", encoding="utf-8")
        self.proc: subprocess.Popen[str] | None = None
        self.port = free_port()

    def start(self) -> str:
        args = [
            sys.executable,
            str(SERVE),
            "--graph",
            str(self.graph_path),
            "--repo",
            str(self.repo),
            "--port",
            str(self.port),
            "--no-browser",
        ]
        self.proc = subprocess.Popen(
            args,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        base = f"http://127.0.0.1:{self.port}"
        deadline = time.time() + 10
        while time.time() < deadline:
            if self.proc.poll() is not None:
                out, err = self.proc.communicate()
                raise AssertionError(f"server exited early: {out}\n{err}")
            try:
                status, _, _ = http_get(base + "/status.json")
                if status == 200:
                    return base
            except OSError:
                pass
            time.sleep(0.05)
        raise AssertionError("server did not start in time")

    def stop(self) -> None:
        if self.proc is not None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(timeout=5)
            for stream in (self.proc.stdout, self.proc.stderr):
                if stream is not None:
                    stream.close()
            self.proc = None


class TestServeRoutes(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.fixture = ServeFixture(self._tmp.name)
        self.base = self.fixture.start()

    def tearDown(self) -> None:
        self.fixture.stop()
        self._tmp.cleanup()

    def test_static_and_graph_and_status_routes(self) -> None:
        status, content_type, body = http_get(self.base + "/")
        self.assertEqual(status, 200)
        self.assertIn("text/html", content_type)
        self.assertIn(b"atlas", body)

        status, content_type, body = http_get(self.base + "/atlas.js")
        self.assertEqual(status, 200)
        self.assertIn("javascript", content_type)
        self.assertIn(b"console.log", body)

        status, content_type, body = http_get(self.base + "/atlas.css")
        self.assertEqual(status, 200)
        self.assertIn("text/css", content_type)

        status, content_type, body = http_get(self.base + "/graph.json")
        self.assertEqual(status, 200)
        self.assertIn("application/json", content_type)
        graph = json.loads(body)
        self.assertEqual(graph["schema_version"], "crpg-atlas-graph/0.2")
        self.assertEqual(graph["snapshot"]["commit"], self.fixture.commit)

        status, content_type, body = http_get(self.base + "/status.json")
        self.assertEqual(status, 200)
        self.assertIn("application/json", content_type)
        status_doc = json.loads(body)
        self.assertEqual(
            set(status_doc.keys()),
            {"commit", "head", "fresh", "stale_reason", "indexed_at", "schema_version"},
        )
        self.assertEqual(status_doc["commit"], self.fixture.commit)
        self.assertEqual(status_doc["head"], self.fixture.commit)
        self.assertTrue(status_doc["fresh"])
        self.assertIsNone(status_doc["stale_reason"])
        self.assertEqual(status_doc["indexed_at"], "2026-12-26T00:00:00Z")
        self.assertEqual(status_doc["schema_version"], "crpg-atlas-graph/0.2")

    def test_unknown_routes_and_traversal_are_404(self) -> None:
        for route in ("/nope", "/serve.py", "/../serve.py", "/%2e%2e/serve.py", "/graph.json/extra"):
            status, _, _ = http_get(self.base + route)
            self.assertEqual(status, 404, route)

    def test_source_route_reads_lines_and_change_status(self) -> None:
        status, content_type, body = http_get(
            self.base + "/source?path=src/a.rs&start=1&end=3"
        )
        self.assertEqual(status, 200)
        self.assertIn("application/json", content_type)
        doc = json.loads(body)
        self.assertEqual(set(doc.keys()), {"path", "start", "end", "lines", "changed_since_graph"})
        self.assertEqual(doc["path"], "src/a.rs")
        self.assertEqual(doc["start"], 1)
        self.assertEqual(doc["end"], 3)
        self.assertEqual(doc["lines"], ["line 1", "line 2", "line 3"])
        self.assertFalse(doc["changed_since_graph"])

        # More than atlas.py's 12-line display cap is still served in full.
        status, _, body = http_get(self.base + "/source?path=src/a.rs&start=1&end=30")
        self.assertEqual(status, 200)
        doc = json.loads(body)
        self.assertEqual(len(doc["lines"]), 30)
        self.assertEqual(doc["lines"][-1], "line 30")

        # Exactly 200 lines of difference is allowed.
        status, _, body = http_get(self.base + "/source?path=src/a.rs&start=1&end=201")
        self.assertEqual(status, 200)
        self.assertEqual(len(json.loads(body)["lines"]), 30)

        (self.fixture.repo / "src" / "a.rs").write_text("changed\n", encoding="utf-8")
        status, _, body = http_get(self.base + "/source?path=src/a.rs&start=1&end=1")
        self.assertEqual(status, 200)
        doc = json.loads(body)
        self.assertEqual(doc["lines"], ["changed"])
        self.assertTrue(doc["changed_since_graph"])

    def test_source_refusals(self) -> None:
        cases = [
            "/source?path=/etc/passwd&start=1&end=1",
            "/source?path=C:/Windows/win.ini&start=1&end=1",
            "/source?path=src/../src/a.rs&start=1&end=1",
            "/source?path=src%5Ca.rs&start=1&end=1",
            "/source?path=src/missing.rs&start=1&end=1",
            "/source?path=src/a.rs&start=1&end=202",
            "/source?path=src/a.rs&start=0&end=1",
            "/source?path=src/a.rs&start=3&end=1",
            "/source?path=src/a.rs&start=x&end=1",
            "/source?path=src/a.rs&start=1",
        ]
        for route in cases:
            status, _, _ = http_get(self.base + route)
            self.assertEqual(status, 400, route)

    def test_source_outside_repo_via_link_is_400(self) -> None:
        outside = self.fixture.tmp / "outside"
        outside.mkdir()
        (outside / "secret.txt").write_text("secret\n", encoding="utf-8")
        link = self.fixture.repo / "linked"
        created = False
        try:
            try:
                os.symlink(outside, link, target_is_directory=True)
                created = True
            except (OSError, NotImplementedError):
                if os.name == "nt":
                    result = subprocess.run(
                        ["cmd", "/c", "mklink", "/J", str(link), str(outside)],
                        capture_output=True,
                        text=True,
                    )
                    created = result.returncode == 0
        finally:
            pass
        if not created:
            self.skipTest("cannot create a link to test outside-repo resolution")
        try:
            status, _, _ = http_get(self.base + "/source?path=linked/secret.txt&start=1&end=1")
            self.assertEqual(status, 400)
        finally:
            try:
                os.rmdir(link)
            except OSError:
                pass

    def test_status_becomes_stale_after_a_new_commit(self) -> None:
        (self.fixture.repo / "src" / "a.rs").write_text("changed\n", encoding="utf-8")
        commit_all(self.fixture.repo, "second")
        status, _, body = http_get(self.base + "/status.json")
        self.assertEqual(status, 200)
        doc = json.loads(body)
        self.assertFalse(doc["fresh"])
        self.assertIsNotNone(doc["stale_reason"])
        self.assertIn("differs from graph commit", doc["stale_reason"])


class TestServeStartupFailures(unittest.TestCase):
    def test_missing_dist_exits_2_with_hint(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            fixture = ServeFixture(tmp, with_dist=False)
            proc = subprocess.run(
                [
                    sys.executable,
                    str(SERVE),
                    "--graph",
                    str(fixture.graph_path),
                    "--repo",
                    str(fixture.repo),
                    "--port",
                    str(fixture.port),
                    "--no-browser",
                ],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=20,
            )
            self.assertEqual(proc.returncode, 2)
            self.assertIn("cd tools/crpg-atlas/web && npm ci && npm run build", proc.stderr)
            self.assertEqual(len(proc.stderr.strip().splitlines()), 1)

    def test_missing_graph_exits_2_with_atlas_index_hint(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            fixture = ServeFixture(tmp, with_graph=False)
            proc = subprocess.run(
                [
                    sys.executable,
                    str(SERVE),
                    "--repo",
                    str(fixture.repo),
                    "--port",
                    str(fixture.port),
                    "--no-browser",
                ],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=20,
            )
            self.assertEqual(proc.returncode, 2)
            self.assertIn("atlas_index.py", proc.stderr)


if __name__ == "__main__":
    unittest.main()
