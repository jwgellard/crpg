"""Minimal stdlib LSP client for rust-analyzer (CRPG Atlas analyzer, T220).

Adapted from tools/crpg-atlas/spike/lsp_client.py (Phase 0, T218). That file is
the Phase 0 record and is never edited; this copy is the Phase 1a analyzer's
client. Spawns `rust-analyzer` as a child process, speaks LSP over stdio, waits
for the server to report it is quiescent, and offers blocking request helpers.
No third-party packages.
"""

import json
import os
import subprocess
import sys
import threading
import time
import queue
from pathlib import Path


def path_to_uri(path):
    p = Path(path).resolve().as_posix()
    if len(p) > 1 and p[1] == ":":
        p = "/" + p[0].lower() + "%3A" + p[2:]
    return "file://" + p.replace(" ", "%20")


def uri_to_path(uri):
    from urllib.parse import unquote
    p = unquote(uri[len("file://"):])
    if len(p) > 2 and p[0] == "/" and p[2] == ":":
        p = p[1:]
    return p


class RustAnalyzer:
    def __init__(self, root, target_dir, init_options=None, binary="rust-analyzer", env=None):
        self.root = Path(root).resolve()
        self.target_dir = str(target_dir)
        self.next_id = 1
        self.pending = {}
        self.lock = threading.Lock()
        self.events = queue.Queue()
        self.quiescent = threading.Event()
        self.progress_log = []
        self.status_log = []
        self.diagnostics = {}
        self.stderr_lines = []
        e = dict(os.environ)
        e["CARGO_TARGET_DIR"] = self.target_dir
        e.setdefault("CARGO_BUILD_JOBS", "6")
        if env:
            e.update(env)
        self.proc = subprocess.Popen(
            [binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, cwd=str(self.root), env=e)
        self.options = {
            "cargo": {"targetDir": self.target_dir},
            "checkOnSave": False,
            "files": {"watcher": "client"},
            "lens": {"enable": False},
            "numThreads": 4,
        }
        if init_options:
            self._merge(self.options, init_options)
        threading.Thread(target=self._read_loop, daemon=True).start()
        threading.Thread(target=self._err_loop, daemon=True).start()

    @staticmethod
    def _merge(a, b):
        for k, v in b.items():
            if isinstance(v, dict) and isinstance(a.get(k), dict):
                RustAnalyzer._merge(a[k], v)
            else:
                a[k] = v

    # ---- transport -------------------------------------------------------
    def _send(self, obj):
        data = json.dumps(obj).encode("utf-8")
        self.proc.stdin.write(b"Content-Length: %d\r\n\r\n" % len(data) + data)
        self.proc.stdin.flush()

    def _err_loop(self):
        for line in self.proc.stderr:
            self.stderr_lines.append(line.decode("utf-8", "replace").rstrip())

    def _read_loop(self):
        out = self.proc.stdout
        while True:
            length = None
            while True:
                line = out.readline()
                if not line:
                    return
                line = line.strip()
                if not line:
                    break
                if line.lower().startswith(b"content-length:"):
                    length = int(line.split(b":")[1])
            body = out.read(length)
            msg = json.loads(body)
            self._dispatch(msg)

    def _dispatch(self, msg):
        if "method" in msg and "id" in msg:  # server -> client request
            m = msg["method"]
            if m == "workspace/configuration":
                items = msg["params"]["items"]
                res = [self.options if it.get("section") in ("rust-analyzer", None) else None
                       for it in items]
                self._send({"jsonrpc": "2.0", "id": msg["id"], "result": res})
            else:
                self._send({"jsonrpc": "2.0", "id": msg["id"], "result": None})
        elif "method" in msg:  # notification
            m = msg["method"]
            if m == "experimental/serverStatus":
                self.status_log.append((time.time(), msg["params"]))
                if msg["params"].get("quiescent") and msg["params"].get("health") in ("ok", "warning"):
                    self.quiescent.set()
            elif m == "$/progress":
                self.progress_log.append(msg["params"])
            elif m == "textDocument/publishDiagnostics":
                self.diagnostics[msg["params"]["uri"]] = msg["params"]["diagnostics"]
        elif "id" in msg:
            with self.lock:
                q = self.pending.pop(msg["id"], None)
            if q is not None:
                q.put(msg)

    # ---- API -------------------------------------------------------------
    def request(self, method, params, timeout=600):
        """Blocking request. A server error or a reply that does not arrive
        within `timeout` seconds comes back as {"__error__": ...} so callers can
        record an unknown_or_unresolved edge instead of hanging the run."""
        with self.lock:
            rid = self.next_id
            self.next_id += 1
            q = queue.Queue()
            self.pending[rid] = q
        self._send({"jsonrpc": "2.0", "id": rid, "method": method, "params": params})
        try:
            msg = q.get(timeout=timeout)
        except queue.Empty:
            with self.lock:
                self.pending.pop(rid, None)
            return {"__error__": f"timeout: no reply to {method} within {timeout}s"}
        if "error" in msg:
            return {"__error__": msg["error"]}
        return msg.get("result")

    def notify(self, method, params):
        self._send({"jsonrpc": "2.0", "method": method, "params": params})

    def initialize(self):
        caps = {
            "workspace": {"configuration": True, "workspaceFolders": True,
                          "symbol": {"dynamicRegistration": False}},
            "textDocument": {
                "documentSymbol": {"hierarchicalDocumentSymbolSupport": True},
                "definition": {"linkSupport": False},
                "implementation": {"linkSupport": False},
                "callHierarchy": {"dynamicRegistration": False},
                "publishDiagnostics": {},
                "hover": {"contentFormat": ["markdown", "plaintext"]},
            },
            "window": {"workDoneProgress": True},
            "experimental": {"serverStatusNotification": True},
        }
        res = self.request("initialize", {
            "processId": os.getpid(),
            "rootUri": path_to_uri(self.root),
            "workspaceFolders": [{"uri": path_to_uri(self.root), "name": "ws"}],
            "capabilities": caps,
            "initializationOptions": self.options,
            "clientInfo": {"name": "crpg-atlas-analyzer", "version": "1.0.0"},
        })
        self.notify("initialized", {})
        return res

    def wait_quiescent(self, timeout=1800):
        if not self.quiescent.wait(timeout):
            raise TimeoutError("rust-analyzer did not become quiescent")

    def open_file(self, path):
        text = Path(path).read_text(encoding="utf-8")
        self.notify("textDocument/didOpen", {"textDocument": {
            "uri": path_to_uri(path), "languageId": "rust", "version": 1, "text": text}})

    def at(self, path, line, col):
        return {"textDocument": {"uri": path_to_uri(path)},
                "position": {"line": line, "character": col}}

    def shutdown(self):
        try:
            self.request("shutdown", None, timeout=30)
            self.notify("exit", None)
            self.proc.wait(timeout=30)
        except Exception:
            try:
                self.proc.kill()
                self.proc.wait(timeout=30)
            except Exception:
                pass  # nothing left to do; the OS reaps an exited child
