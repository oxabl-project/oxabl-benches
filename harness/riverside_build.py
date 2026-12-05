#!/usr/bin/env python3
"""Start Riverside's language server in "Build everything" mode and time it
until the project is initialized and has no pending task for 10 s. The peak
RSS leaves out the OpenEdge processes (`_progres`), counted apart.

Usage: riverside_build.py <extension dir> <workspace> --dlc <dir> --label <text>
"""

import argparse
import json
import os
import sys
import tempfile
import threading
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from lsp_compare import Client  # noqa: E402
from measure import measure  # noqa: E402

TIMEOUT_S = 4 * 3600


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("server")
    ap.add_argument("workspace")
    ap.add_argument("--dlc", required=True)
    ap.add_argument("--label", required=True)
    args = ap.parse_args()
    root = Path(args.workspace).resolve()
    ext = Path(args.server)
    runtime = tempfile.mkdtemp(prefix="rsb-", dir="/tmp")
    abl = {"configuration": {"runtimes": [{"name": "12.8", "path": args.dlc, "default": True}],
                             "defaultRuntime": "12.8", "maxThreads": -1},
           "buildMode": 1, "completion": {}, "formatter": {}, "inlayHints": {}}
    env = dict(os.environ, DLC=args.dlc, HOME=runtime, TERM="xterm",
               PROTERMCAP=str(Path(args.dlc) / "protermcap"))
    argv = [str(ext / "jre/bin/java"), "-jar", str(ext / "resources/abl-lsda.jar")]
    peak = {"tool": 0, "oe": 0, "procs": 0}
    cpu = {}
    t0 = time.monotonic()
    client = Client(argv, env, str(root), {"abl": abl})
    done = threading.Event()

    def sample():
        while not done.is_set():
            tool, oe, count = measure(client.proc.pid, cpu)
            peak["tool"] = max(peak["tool"], tool)
            peak["oe"] = max(peak["oe"], oe)
            peak["procs"] = max(peak["procs"], count)
            time.sleep(0.05)

    threading.Thread(target=sample, daemon=True).start()
    errors = {}
    plain_handle = client.handle

    def handle(message):
        if message.get("method") == "textDocument/publishDiagnostics":
            params = message["params"]
            bad = [d for d in params.get("diagnostics", []) if d.get("severity", 1) == 1]
            if bad:
                errors[params["uri"]] = bad[0].get("message", "")[:200]
            else:
                errors.pop(params["uri"], None)
        plain_handle(message)

    client.handle = handle
    client.request("initialize", {
        "processId": os.getpid(),
        "clientInfo": {"name": "Visual Studio Code", "version": "1.107.0"},
        "rootUri": root.as_uri(),
        "workspaceFolders": [{"uri": root.as_uri(), "name": root.name}],
        "capabilities": {
            "workspace": {"configuration": True, "workspaceFolders": True,
                          "didChangeConfiguration": {"dynamicRegistration": True}},
            "window": {"workDoneProgress": True},
            "textDocument": {
                "synchronization": {"didSave": True},
                "completion": {"completionItem": {"snippetSupport": True}},
                "hover": {"contentFormat": ["markdown", "plaintext"]},
                "signatureHelp": {}, "definition": {}, "references": {},
                "documentHighlight": {}, "codeAction": {}, "formatting": {},
                "rangeFormatting": {}, "rename": {}, "foldingRange": {},
                "documentSymbol": {"hierarchicalDocumentSymbolSupport": True},
                "publishDiagnostics": {"relatedInformation": True},
                "semanticTokens": {"requests": {"full": True}, "tokenTypes": [],
                                   "tokenModifiers": [], "formats": ["relative"]},
                "inlayHint": {}}},
        "initializationOptions": {"abl": abl, "machineId": "bench", "user": "bench"},
    })
    client.notify("initialized", {})
    client.notify("workspace/didChangeConfiguration", {"settings": {"abl": abl}})
    idle_since, max_pending = None, 0
    while True:
        if time.monotonic() - t0 > TIMEOUT_S:
            sys.exit("riverside: build not idle before the timeout")
        s = client.status or {}
        max_pending = max(max_pending, s.get("pendingTasks") or 0)
        idle = bool(s.get("projects")) and s.get("numInitializedProjects") == len(s["projects"]) \
            and s.get("pendingTasks") == 0
        if not idle:
            idle_since = None
        elif idle_since is None:
            idle_since = time.monotonic()
        elif time.monotonic() - idle_since >= 10:
            break
        client.pump(1.0)
    if max_pending == 0:
        sys.exit("riverside: no build task was ever pending; the build did not run")
    wall = idle_since - t0
    done.set()
    cpu_s = sum(cpu.values()) / os.sysconf("SC_CLK_TCK")
    try:
        client.request("shutdown", None)
        client.notify("exit", None)
        client.proc.wait(timeout=30)
    except Exception:
        client.proc.kill()
    rcode = sum(1 for _ in (root / "rs-build").rglob("*.r"))
    samples = dict(list(errors.items())[:15])
    print(json.dumps({"label": args.label, "rcode_files": rcode, "files_with_errors": len(errors),
                      "error_samples": samples, "wall_s": round(wall, 2),
                      "peak_rss_mb": round(peak["tool"] / 1024), "tool_processes": peak["procs"],
                      "tool_cpu_s": round(cpu_s, 2),
                      "openedge_peak_rss_mb": round(peak["oe"] / 1024),
                      "max_pending_tasks": max_pending, "status": client.status}), flush=True)


if __name__ == "__main__":
    main()
