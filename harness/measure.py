#!/usr/bin/env python3
"""Run a command; print its wall time and the peak summed RSS of its process
tree, without the OpenEdge processes (`_progres` and their descendants), which
are counted apart.

Also sums the CPU time (user and system) of the tool's own processes. A
process's CPU time leaves out its children, so OpenEdge's compile time is never
in it. A process that exits between two samples keeps its last sampled value,
so a short-lived helper can be undercounted by at most one sample interval.

Usage: measure.py <label> -- <command...>
Prints one JSON line on stdout; the command's output goes to stderr.
"""

import json
import os
import subprocess
import sys
import threading
import time
from pathlib import Path

EXCLUDED = {"_progres"}


def snapshot():
    procs = {}
    for entry in Path("/proc").iterdir():
        if not entry.name.isdigit():
            continue
        try:
            stat = (entry / "stat").read_text()
            comm = stat[stat.index("(") + 1:stat.rindex(")")]
            ppid = int(stat.rsplit(")", 1)[1].split()[1])
            fields = stat.rsplit(")", 1)[1].split()
            cpu_ticks = int(fields[11]) + int(fields[12])
            rss = 0
            for line in (entry / "status").read_text().splitlines():
                if line.startswith("VmRSS:"):
                    rss = int(line.split()[1])
            procs[int(entry.name)] = (ppid, comm, rss, cpu_ticks)
        except (OSError, ValueError):
            continue
    return procs


def measure(roots, cpu=None):
    """(tool kB, OpenEdge kB, tool process count) of the trees under `roots`
    (one pid or several); a process under two roots counts once.
    With `cpu`, a dict, store the CPU ticks of each tool process in it."""
    if isinstance(roots, int):
        roots = [roots]
    procs = snapshot()
    children = {}
    for pid, (ppid, _, _, _) in procs.items():
        children.setdefault(ppid, []).append(pid)
    tool = oe = count = 0
    stack = [(root, False) for root in roots if root]
    seen = set()
    while stack:
        pid, in_oe = stack.pop()
        if pid not in procs or pid in seen:
            continue
        seen.add(pid)
        _, comm, rss, ticks = procs[pid]
        in_oe = in_oe or comm in EXCLUDED
        if in_oe:
            oe += rss
        else:
            tool += rss
            count += 1
            if cpu is not None:
                cpu[pid] = max(cpu.get(pid, 0), ticks)
        stack.extend((c, in_oe) for c in children.get(pid, []))
    return tool, oe, count


def main():
    label = sys.argv[1]
    command = sys.argv[sys.argv.index("--") + 1:]
    peak = {"tool": 0, "oe": 0, "procs": 0}
    cpu = {}
    started = time.monotonic()
    proc = subprocess.Popen(command, stdout=sys.stderr, stderr=sys.stderr)
    done = threading.Event()

    def sample():
        while not done.is_set():
            tool, oe, count = measure(proc.pid, cpu)
            peak["tool"] = max(peak["tool"], tool)
            peak["oe"] = max(peak["oe"], oe)
            peak["procs"] = max(peak["procs"], count)
            time.sleep(0.05)

    thread = threading.Thread(target=sample, daemon=True)
    thread.start()
    code = proc.wait()
    wall = time.monotonic() - started
    done.set()
    thread.join()
    print(json.dumps({"label": label, "exit": code, "wall_s": round(wall, 2),
                      "peak_rss_mb": round(peak["tool"] / 1024),
                      "tool_processes": peak["procs"],
                      "tool_cpu_s": round(sum(cpu.values()) / os.sysconf("SC_CLK_TCK"), 2),
                      "openedge_peak_rss_mb": round(peak["oe"] / 1024)}), flush=True)


if __name__ == "__main__":
    main()
