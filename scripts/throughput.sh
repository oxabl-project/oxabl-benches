#!/usr/bin/env bash
# Parse throughput per core of oxabl's lexer, parser and whole front end, next to
# oxc, swc, swc-next, Ruff's Python parser, tree-sitter (JavaScript grammar) and
# esbuild, each built with its own project's release profile and run on one
# core (BENCH_CPU). Needs `./bench setup` first, and Rust, Go and a C compiler.
# BENCH_SMOKE=1 runs a few samples to show that it works; that is not a result.
source "$(dirname "${BASH_SOURCE[0]}")/base.sh"
need cargo go cc git curl sha256sum taskset
[[ -d $CORPUS ]] || die "$CORPUS not found; run ./bench setup first"

# The public inputs, each checked against its SHA-256.
mkdir -p "$INPUTS"
while read -r sha name url; do
    [[ -z $sha || $sha == '#'* ]] && continue
    if [[ ! -f $INPUTS/$name ]]; then
        curl --fail --silent --show-error --location --output "$INPUTS/$name" "$url"
    fi
    echo "$sha  $INPUTS/$name" | sha256sum --check --quiet - || die "$name does not match its SHA-256 in inputs.txt"
done < "$REPO/inputs.txt"

oxabl_bin=$(build_rust throughput-oxabl oxabl)
"$oxabl_bin" dump "$INPUTS"
# The sha256, bytes and lines of every input, for the record.
(cd "$INPUTS" && for f in typescript.js checker.ts cal.com.tsx three.module.js dataset.py pydantic_types.py test_descr.py large_mixed.abl lsp_bench_expanded.abl; do
    echo "$(sha256sum "$f" | cut -d' ' -f1) $(wc -c < "$f") $(wc -l < "$f") $f"
done) > "$RESULTS/inputs.txt"
grep -q '^expanded_bytes ' "$RESULTS/corpus.txt" 2> /dev/null || "$(dirname "${BASH_SOURCE[0]}")/expanded.sh"

js_bin=$(build_rust throughput-js)
ruff_bin=$(build_rust throughput-ruff)

# esbuild's parser is in an internal package: the harness goes into its checkout.
if [[ ! -d $WORK/esbuild/.git ]]; then
    git clone --quiet --depth 1 --branch "v$ESBUILD_VERSION" https://github.com/evanw/esbuild.git "$WORK/esbuild"
fi
if git -C "$WORK/esbuild" apply --check "$REPO/patches/esbuild/0001-parsebench.patch" 2> /dev/null; then
    git -C "$WORK/esbuild" apply "$REPO/patches/esbuild/0001-parsebench.patch"
fi
mkdir -p "$WORK/target"
(cd "$WORK/esbuild" && go build -o "$WORK/target/esbuild-parsebench" ./cmd/parsebench)

section() {
    echo "=== START $1 $(date -Is) ==="
    echo "load average: $(cut -d' ' -f1-3 /proc/loadavg)"
}
finish() {
    echo "=== END $1 $(date -Is) ==="
    echo "load average: $(cut -d' ' -f1-3 /proc/loadavg)"
}

check_quiet
record_load throughput-start
{
    section oxabl
    pinned "$oxabl_bin" run "$INPUTS" "$CORPUS"
    finish oxabl
} | tee "$RESULTS/oxabl-throughput.txt"
{
    section "industry parsers"
    echo "--- JavaScript and TypeScript (oxc, swc, swc-next, tree-sitter) ---"
    pinned "$js_bin" "$INPUTS"
    echo "--- Python (Ruff) ---"
    pinned "$ruff_bin" "$INPUTS"
    finish "industry parsers"
} | tee "$RESULTS/industry-parsers.txt"
{
    section esbuild
    GOMAXPROCS=1 pinned "$WORK/target/esbuild-parsebench" "$INPUTS"
    finish esbuild
} | tee "$RESULTS/esbuild.txt"
record_load throughput-end
