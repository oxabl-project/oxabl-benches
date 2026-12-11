#!/usr/bin/env bash
# Add the size of the workspace after include expansion to corpus.txt, so that a
# wall time of a parse gives MB/s and lines/s: the bytes, lines and tokens that
# the lexer and parser read, and those of the files before expansion.
source "$(dirname "${BASH_SOURCE[0]}")/base.sh"
[[ -d $CORPUS ]] || die "$CORPUS not found; run ./bench setup first"
oxabl_bench_src
bin=$(build_rust throughput-oxabl oxabl)
# Keep the lines setup wrote (files, roots, lines, sha256); the rest is this script's.
touch "$RESULTS/corpus.txt"
grep -E '^(files|roots|lines|sha256) ' "$RESULTS/corpus.txt" > "$RESULTS/corpus.txt.new" || true
"$bin" stats "$CORPUS" | grep -v -E '^roots ' >> "$RESULTS/corpus.txt.new"
mv "$RESULTS/corpus.txt.new" "$RESULTS/corpus.txt"
cat "$RESULTS/corpus.txt"
