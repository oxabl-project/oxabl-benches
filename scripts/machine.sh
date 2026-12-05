#!/usr/bin/env bash
# Record the machine and the tool versions next to the results.
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
{
    echo "date: $(date -Is)"
    echo "cpu: $(lscpu | sed -n 's/^Model name: *//p')"
    echo "cores: $(lscpu | sed -n 's/^Core(s) per socket: *//p') per socket, threads: $(nproc)"
    echo "ram: $(free -g | awk '/^Mem:/ {print $2}') GiB"
    echo "kernel: $(uname -sr)"
    echo "oxabl: $("$OXABL_BIN" --version) (extension $OXABL_EXT_VERSION, tag $OXABL_TAG)"
    echo "riverside: $(basename "$RIVERSIDE_EXT")"
    echo "openedge: $(head -n 1 "$DLC/version")"
    echo "rust: $(rustc --version 2>/dev/null || echo none)"
    echo "python: $(python3 --version)"
    echo "java (riverside): $("$RIVERSIDE_EXT/jre/bin/java" -version 2>&1 | head -n 1)"
} | tee "$RESULTS/machine.txt"
