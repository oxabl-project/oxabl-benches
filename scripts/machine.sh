#!/usr/bin/env bash
# Record the machine and the tool versions next to the results. With DLC set,
# the OpenEdge, extension and Riverside lines too.
source "$(dirname "${BASH_SOURCE[0]}")/base.sh"
if [[ -n ${DLC:-} ]]; then source "$(dirname "${BASH_SOURCE[0]}")/common.sh"; fi
{
    echo "date: $(date -Is)"
    echo "cpu: $(lscpu | sed -n 's/^Model name: *//p')"
    echo "cores: $(lscpu | sed -n 's/^Core(s) per socket: *//p') per socket, threads: $(nproc)"
    echo "ram: $(free -g | awk '/^Mem:/ {print $2}') GiB"
    echo "kernel: $(uname -sr)"
    if [[ -n ${DLC:-} ]]; then
        echo "oxabl: $("$OXABL_BIN" --version) (extension $OXABL_EXT_VERSION, tag $OXABL_TAG)"
        echo "riverside: $(basename "$RIVERSIDE_EXT")"
        echo "openedge: $(head -n 1 "$DLC/version")"
        echo "java (riverside): $("$RIVERSIDE_EXT/jre/bin/java" -version 2>&1 | head -n 1)"
    fi
    echo "oxabl (throughput, techniques): commit $OXABL_THROUGHPUT_REV"
    echo "rust: $(rustc --version 2> /dev/null || echo none)"
    echo "go: $(go version 2> /dev/null || echo none)"
    echo "c compiler: $(${CC:-cc} --version 2> /dev/null | head -n 1 || echo none)"
    echo "python: $(python3 --version 2> /dev/null || echo none)"
    echo "benchmark core: $BENCH_CPU"
} | tee "$RESULTS/machine.txt"
