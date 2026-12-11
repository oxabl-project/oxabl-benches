# shellcheck shell=bash
# Settings and helpers of every script. Source it; do not run it.
set -euo pipefail

REPO=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
# The versions are exported: the harnesses read the ones they report at build time.
set -a
# shellcheck source=versions.env
source "$REPO/versions.env"
set +a

WORK=${WORK:-$REPO/work}
WORK=$(mkdir -p "$WORK" && cd "$WORK" && pwd)
CORPUS=$WORK/corpus
OXABL_SRC=$WORK/oxabl
DBDIR=$WORK/db
DB=$DBDIR/app
RESULTS=${RESULTS:-$WORK/results}
# The inputs of ./bench throughput and ./bench techniques, and oxabl at the
# revision that they measure (all of its history, for ./bench techniques).
INPUTS=$WORK/inputs
OXABL_BENCH_SRC=$WORK/oxabl-bench
export WORK CORPUS OXABL_SRC DBDIR DB RESULTS INPUTS OXABL_BENCH_SRC
mkdir -p "$RESULTS"

die() { echo "error: $*" >&2; exit 1; }

record_load() { echo "$(date -Is) $1 $(cut -d' ' -f1-3 /proc/loadavg)" >> "$RESULTS/load.txt"; }

need() {
    local tool
    for tool in "$@"; do
        command -v "$tool" > /dev/null || die "$tool is required for this script; see Requirements in README.md"
    done
}

# Run a command on one core, the same core for every tool. BENCH_CPU names it.
BENCH_CPU=${BENCH_CPU:-$(($(nproc) > 2 ? 2 : 0))}
pinned() { taskset -c "$BENCH_CPU" "$@"; }

# Warn when the machine is busy: a wall time follows the load of the whole machine.
check_quiet() {
    local load
    load=$(cut -d' ' -f1 /proc/loadavg)
    if awk -v l="$load" 'BEGIN { exit !(l >= 4.0) }'; then
        echo "warning: the 1-minute load average is $load; a figure measured now is not a result" >&2
    fi
}

# Fetch oxabl at OXABL_THROUGHPUT_REV, with its history.
oxabl_bench_src() {
    need git
    if [[ ! -d $OXABL_BENCH_SRC/.git ]]; then
        git clone --quiet https://github.com/oxabl-project/oxabl.git "$OXABL_BENCH_SRC"
    fi
    git -C "$OXABL_BENCH_SRC" checkout --quiet --detach "$OXABL_THROUGHPUT_REV" 2> /dev/null ||
        { git -C "$OXABL_BENCH_SRC" fetch --quiet origin && git -C "$OXABL_BENCH_SRC" checkout --quiet --detach "$OXABL_THROUGHPUT_REV"; }
}

# Copy a file with every @NAME@ replaced by the NAME of versions.env, and @OXABL@
# by the checkout of oxabl.
fill_versions() {
    local line args=(-e "s|@OXABL@|$OXABL_BENCH_SRC|g")
    while read -r line; do
        args+=(-e "s|@${line%%=*}@|${line#*=}|g")
    done < <(grep -E '^[A-Z][A-Z0-9_]*=' "$REPO/versions.env")
    sed "${args[@]}" "$@"
}

# Build the Cargo package harness/$1 in release mode, below $WORK/build, and
# print the path of its binary on stdout (cargo's output goes to stderr). The
# package's Cargo.lock is in the repository: the build fails when the pins in
# versions.env no longer match it. UPDATE_LOCKS=1 builds without --locked and
# copies the new lock back. $2 names the directory of the build output, to share
# the compiled dependencies of harnesses that use the same crates.
build_rust() {
    local name=$1 group=${2:-$1} dir=$WORK/build/$1 locked=--locked
    need cargo
    [[ ${UPDATE_LOCKS:-0} == 1 ]] && locked=
    if grep -q '@OXABL@' "$REPO/harness/$name/Cargo.toml.in"; then oxabl_bench_src; fi
    rm -rf "${dir:?}" && mkdir -p "$dir"
    cp -r "$REPO/harness/$name/." "$dir/"
    cp "$REPO/harness/common/report.rs" "$dir/src/report.rs"
    fill_versions "$REPO/harness/$name/Cargo.toml.in" > "$dir/Cargo.toml"
    rm "$dir/Cargo.toml.in"
    # shellcheck disable=SC2086 # $locked is one flag or nothing
    (cd "$dir" && CARGO_TARGET_DIR="$WORK/target/$group" cargo build --release $locked >&2)
    [[ -z $locked ]] && cp "$dir/Cargo.lock" "$REPO/harness/$name/Cargo.lock"
    echo "$WORK/target/$group/release/$name"
}
