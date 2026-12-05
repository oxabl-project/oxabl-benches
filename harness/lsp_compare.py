#!/usr/bin/env python3
"""Time one language server on one ABL workspace: the `initialize` round trip,
the time until the first completion answers with items, the completion p50
over several contexts, and the peak and settled RSS of the server's processes.

Usage: lsp_compare.py oxabl <oxabl binary> <workspace> [--runs N]
       lsp_compare.py riverside <extension dir> <workspace> --dlc <dir> [--runs N]

Prints one JSON line. Every process of the server is counted: for oxabl the
`oxabl lsp` process and its daemon; for Riverside the JVM and any children.
"""

import argparse
import json
import os
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from measure import measure  # noqa: E402

FILE = "src/app/m17/p1792.p"
CONTEXTS = [
    ("statement", "FI"),
    ("find_first", "FIND FIRST tbl00"),
    ("qualified", "DISPLAY tbl0001."),
    ("define", "DEFINE "),
]
READY_TIMEOUT_S = int(os.environ.get("READY_TIMEOUT_S", "1800"))


def tree_pids(root_pids):
    """The given pids and every descendant."""
    children = {}
    for entry in Path("/proc").iterdir():
        if not entry.name.isdigit():
            continue
        try:
            fields = (entry / "stat").read_text().rsplit(")", 1)[1].split()
        except OSError:
            continue
        children.setdefault(int(fields[1]), []).append(int(entry.name))
    seen, stack = set(), [p for p in root_pids if p]
    while stack:
        pid = stack.pop()
        if pid not in seen:
            seen.add(pid)
            stack.extend(children.get(pid, []))
    return seen


class Sampler(threading.Thread):
    """Samples the summed RSS of a process tree every 50 ms, without the
    OpenEdge processes (`_progres` and their descendants), counted apart."""

    def __init__(self, roots):
        super().__init__(daemon=True)
        self.roots, self.stop = roots, False
        self.peak_kb = self.last_kb = self.oe_peak_kb = self.processes = 0

    def run(self):
        while not self.stop:
            tool, oe, count = measure(self.roots())
            self.last_kb, self.processes = tool, max(self.processes, count)
            self.peak_kb = max(self.peak_kb, tool)
            self.oe_peak_kb = max(self.oe_peak_kb, oe)
            time.sleep(0.05)


class Client:
    def __init__(self, argv, env, cwd, config):
        self.proc = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                     stderr=open(os.environ.get("LSP_STDERR", os.devnull), "w"), env=env, cwd=cwd)
        self.next_id, self.config, self.status = 1, config, None
        self.lock = threading.Lock()

    def send(self, message):
        body = json.dumps(message).encode()
        self.proc.stdin.write(b"Content-Length: %d\r\n\r\n" % len(body) + body)
        self.proc.stdin.flush()

    def read(self):
        length = None
        while True:
            line = self.proc.stdout.readline()
            if line == b"":
                raise EOFError("server closed its output")
            if line == b"\r\n":
                break
            if line.lower().startswith(b"content-length:"):
                length = int(line.split(b":")[1])
        return json.loads(self.proc.stdout.read(length))

    def handle(self, message):
        method = message.get("method")
        if method == "proparse/status":
            self.status = message["params"]
        if "id" in message and method:
            result = None
            if method == "workspace/configuration":
                result = [self.config.get(i.get("section", ""), None)
                          for i in message["params"]["items"]]
            self.send({"jsonrpc": "2.0", "id": message["id"], "result": result})

    def notify(self, method, params):
        self.send({"jsonrpc": "2.0", "method": method, "params": params})

    def request(self, method, params):
        ident = self.next_id
        self.next_id += 1
        self.send({"jsonrpc": "2.0", "id": ident, "method": method, "params": params})
        while True:
            message = self.read()
            if message.get("id") == ident and "method" not in message:
                return message
            self.handle(message)

    def pump(self, seconds):
        """Read server messages for about `seconds` (used to see status)."""
        end = time.monotonic() + seconds
        os.set_blocking(self.proc.stdout.fileno(), True)
        import select
        while time.monotonic() < end:
            ready, _, _ = select.select([self.proc.stdout], [], [], max(0, end - time.monotonic()))
            if not ready:
                return
            self.handle(self.read())


def items_of(answer):
    result = answer.get("result")
    if isinstance(result, dict):
        return len(result.get("items") or [])
    return len(result or [])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("tool", choices=["oxabl", "riverside"])
    ap.add_argument("server")
    ap.add_argument("workspace")
    ap.add_argument("--dlc")
    ap.add_argument("--file", default=FILE)
    ap.add_argument("--runs", type=int, default=30)
    ap.add_argument("--settle", type=float, default=30.0)
    args = ap.parse_args()
    root = Path(args.workspace).resolve()
    runtime = tempfile.mkdtemp(prefix="lspb-", dir="/tmp")
    env = dict(os.environ)
    abl = {}
    if args.tool == "oxabl":
        env.update(XDG_RUNTIME_DIR=runtime, XDG_CACHE_HOME=runtime, HOME=runtime)
        argv = [args.server, "lsp"]
        options = {"referenceLenses": {"enable": False}}
    else:
        ext = Path(args.server)
        abl = {"configuration": {"runtimes": [{"name": "12.8", "path": args.dlc, "default": True}],
                                 "defaultRuntime": "12.8", "maxThreads": -1},
               "buildMode": 4, "completion": {}, "formatter": {}, "inlayHints": {}}
        env.update(DLC=args.dlc, HOME=runtime, TERM="xterm",
                   PROTERMCAP=str(Path(args.dlc) / "protermcap"))
        argv = [str(ext / "jre/bin/java"), "-jar", str(ext / "resources/abl-lsda.jar")]
        options = {"abl": abl, "machineId": "bench", "user": "bench"}

    client = Client(argv, env, str(root), {"abl": abl})

    def daemon_pids():
        pids = []
        for path in Path(runtime).rglob("*.json"):
            try:
                pids.append(int(json.loads(path.read_text())["pid"]))
            except (ValueError, KeyError, OSError, TypeError):
                pass
        return pids

    sampler = Sampler(lambda: [client.proc.pid] + daemon_pids())
    sampler.start()
    t0 = time.monotonic()
    client.request("initialize", {
        "processId": os.getpid(), "clientInfo": {"name": "Visual Studio Code", "version": "1.107.0"}, "rootUri": root.as_uri(),
        "workspaceFolders": [{"uri": root.as_uri(), "name": root.name}],
        "capabilities": {"workspace": {"configuration": True, "workspaceFolders": True},
                         "textDocument": {"completion": {"completionItem": {
                             "snippetSupport": True, "labelDetailsSupport": True}}}},
        "initializationOptions": options,
    })
    init_ms = (time.monotonic() - t0) * 1000
    client.notify("initialized", {})
    client.notify("workspace/didChangeConfiguration", {"settings": {"abl": abl}})

    path = root / args.file
    original = path.read_text()
    lines = original.count("\n") + 1
    uri = path.as_uri()
    name, snippet = CONTEXTS[0]
    client.notify("textDocument/didOpen", {"textDocument": {
        "uri": uri, "languageId": "abl", "version": 1, "text": original + "\n" + snippet}})
    # Ready: the first completion that answers with items.
    ready_ms = None
    while time.monotonic() - t0 < READY_TIMEOUT_S:
        answer = client.request("textDocument/completion", {
            "textDocument": {"uri": uri}, "position": {"line": lines, "character": len(snippet)}})
        if items_of(answer) > 0:
            ready_ms = (time.monotonic() - t0) * 1000
            break
        client.pump(0.25)
    # Riverside: also wait until its project is loaded and no task is left.
    if args.tool == "riverside":
        while time.monotonic() - t0 < READY_TIMEOUT_S:
            s = client.status or {}
            if s.get("projects") and s.get("numInitializedProjects") == len(s["projects"]) \
                    and s.get("pendingTasks") == 0:
                break
            client.pump(1.0)
    project_ms = (time.monotonic() - t0) * 1000

    per_context = {}
    version = 1
    for name, snippet in CONTEXTS:
        version += 1
        client.notify("textDocument/didChange", {
            "textDocument": {"uri": uri, "version": version},
            "contentChanges": [{"text": original + "\n" + snippet}]})
        params = {"textDocument": {"uri": uri},
                  "position": {"line": lines, "character": len(snippet)},
                  "context": {"triggerKind": 1}}
        client.request("textDocument/completion", params)  # warm, not counted
        times, items = [], 0
        for _ in range(args.runs):
            started = time.monotonic()
            answer = client.request("textDocument/completion", params)
            times.append((time.monotonic() - started) * 1000)
            items = items_of(answer)
        per_context[name] = {"p50_ms": round(statistics.median(times), 2), "items": items}

    client.pump(args.settle)
    settled_kb = sampler.last_kb
    processes = sampler.processes
    sampler.stop = True
    sampler.join()
    pids = [client.proc.pid] + daemon_pids()
    try:
        client.request("shutdown", None)
        client.notify("exit", None)
        client.proc.wait(timeout=10)
    except Exception:
        pass
    for pid in tree_pids(pids):
        try:
            os.kill(pid, 15)
        except OSError:
            pass
    print(json.dumps({
        "tool": args.tool, "file": args.file, "initialize_ms": round(init_ms, 1),
        "first_completion_ms": round(ready_ms, 1) if ready_ms else None,
        "project_ready_ms": round(project_ms, 1),
        "completion_p50_ms": round(statistics.median(c["p50_ms"] for c in per_context.values()), 2),
        "contexts": per_context,
        "processes": processes, "peak_rss_mb": round(sampler.peak_kb / 1024), "settled_rss_mb": round(settled_kb / 1024),
        "openedge_peak_rss_mb": round(sampler.oe_peak_kb / 1024),
        "riverside_status": client.status if args.tool == "riverside" else None,
    }), flush=True)


if __name__ == "__main__":
    main()
