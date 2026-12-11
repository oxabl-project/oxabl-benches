#!/usr/bin/env bash
# Parse every compile unit with oxabl and with Riverside's Proparse, through
# oxabl's scripts/bench/compare/compare.sh, on PARSE_THREADS threads and on one.
# Needs Java 21, Maven and GNU time (with nix: run it inside
# `nix shell nixpkgs#jdk21 nixpkgs#maven nixpkgs#time`).
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
# The bytes, lines and tokens after include expansion go to corpus.txt: they turn
# the wall times below into MB/s and lines/s.
"$(dirname "${BASH_SOURCE[0]}")/expanded.sh" > /dev/null
clean_corpus
for threads in "$PARSE_THREADS" 1; do
    record_load "parse-$threads-start"
    "$OXABL_SRC/scripts/bench/compare/compare.sh" --root "$CORPUS" --propath "$CORPUS" \
        --df "$CORPUS/schema/app.df" --charset UTF-8 --threads "$threads" --passes 3 \
        --only oxabl,riverside --out "$WORK/parse-$threads" 2>&1 | tee "$RESULTS/parse-$threads.txt"
    record_load "parse-$threads-end"
done
