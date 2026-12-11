#!/usr/bin/env bash
# The techniques behind oxabl's speed. Two measurements on one core (BENCH_CPU):
#  - oxabl's lexer and parser at four points of its history, each built from the
#    source of that revision: before the flat AST pools, before and after the
#    12-byte token, and at the pinned revision;
#  - micro-benches of the generated keyword match, the memchr scans and the
#    case-folded name ids against the plain way of doing the same work.
# Both check that the two sides give the same results. Needs Rust.
# BENCH_SMOKE=1 runs a few samples to show that it works; that is not a result.
source "$(dirname "${BASH_SOURCE[0]}")/base.sh"
need cargo git python3 taskset
oxabl_bench_src

mkdir -p "$INPUTS"
oxabl_bin=$(build_rust throughput-oxabl oxabl)
"$oxabl_bin" dump "$INPUTS"
techniques_bin=$(build_rust techniques oxabl)

# The four revisions: label and git revision.
history=(
    "pre-pools $HISTORY_POOLS~1"
    "pre-token12 $HISTORY_TOKEN~1"
    "post-token12 $HISTORY_TOKEN"
    "head $OXABL_THROUGHPUT_REV"
)

# Build harness/history against the lexer and parser of git revision $2, as $1.
# The snapshot keeps oxabl's own Cargo.lock of that revision, so the
# dependencies are the ones oxabl built with then.
build_snapshot() {
    local label=$1 rev=$2 dir=$WORK/history/$1
    rm -rf "${dir:?}" && mkdir -p "$dir/bench/src"
    git -C "$OXABL_BENCH_SRC" archive "$rev" Cargo.lock crates/oxabl_common crates/oxabl_lexer crates/oxabl_ast crates/oxabl_parser | tar -x -C "$dir"
    # Without what only oxabl's own tests and benches use.
    python3 -I - "$dir"/crates/*/Cargo.toml << 'PY'
import pathlib, re, sys
for name in sys.argv[1:]:
    path = pathlib.Path(name)
    text = path.read_text()
    for table in (r"\[dev-dependencies\]", r"\[\[bench\]\]", r"\[lints\]"):
        text = re.sub(rf"(?ms)^{table}.*?(?=^\[|\Z)", "", text)
    path.write_text(text)
PY
    printf '[workspace]\nmembers = ["crates/oxabl_common", "crates/oxabl_lexer", "crates/oxabl_ast", "crates/oxabl_parser", "bench"]\nresolver = "2"\n' > "$dir/Cargo.toml"
    cp "$REPO/harness/history/Cargo.toml.in" "$dir/bench/Cargo.toml"
    cp "$REPO/harness/history/src/main.rs" "$REPO/harness/common/report.rs" "$dir/bench/src/"
    (cd "$dir" && CARGO_TARGET_DIR="$WORK/target/history" cargo build --release --package history >&2)
    cp "$WORK/target/history/release/history" "$WORK/target/history-$label"
}

for point in "${history[@]}"; do
    build_snapshot "${point%% *}" "${point#* }"
done

check_quiet
record_load techniques-start
{
    echo "=== START history $(date -Is) ==="
    echo "load average: $(cut -d' ' -f1-3 /proc/loadavg)"
    for point in "${history[@]}"; do
        pinned "$WORK/target/history-${point%% *}" "${point%% *}" "$INPUTS"
    done
    echo "=== END history $(date -Is) ==="
    echo "load average: $(cut -d' ' -f1-3 /proc/loadavg)"
} | tee "$RESULTS/hist-snapshots.txt"

# Every revision must lex and parse the inputs to the same tokens and statements.
for input in 1mb lsp; do
    [[ $(grep "^# .*:$input " "$RESULTS/hist-snapshots.txt" | sed 's/^# [^:]*://' | sort -u | wc -l) == 1 ]] ||
        die "the revisions disagree on the tokens or statements of $input; see $RESULTS/hist-snapshots.txt"
done

{
    echo "=== START techniques $(date -Is) ==="
    echo "load average: $(cut -d' ' -f1-3 /proc/loadavg)"
    pinned "$techniques_bin" "$INPUTS"
    echo "=== END techniques $(date -Is) ==="
    echo "load average: $(cut -d' ' -f1-3 /proc/loadavg)"
} | tee "$RESULTS/techniques.txt"
record_load techniques-end
