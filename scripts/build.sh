#!/usr/bin/env bash
# Build the whole workspace with both tools: a cold build and a no change
# rebuild, three passes each. Memory leaves out the OpenEdge processes.
# Writes $RESULTS/build.jsonl.
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
out=$RESULTS/build.jsonl
: > "$out"
oxabl_build() {
    (cd "$CORPUS" && python3 -I "$REPO/harness/measure.py" "$1" -- \
        "$OXABL_BIN" build --config-overlay "$WORK/build-overlay.toml" 2>> "$RESULTS/build-oxabl.log") >> "$out"
}
riverside_build() {
    oe_env python3 -I "$REPO/harness/riverside_build.py" "$RIVERSIDE_EXT" "$CORPUS" --dlc "$DLC" --label "$1" >> "$out"
}
record_load build-start
for pass in 1 2 3; do
    clean_corpus
    rm -rf -- "${WORK:?}/cache"
    oxabl_build "oxabl cold $pass"
    oxabl_build "oxabl no-change $pass"
done
for pass in 1 2 3; do
    clean_corpus
    riverside_build "riverside cold $pass"
    riverside_build "riverside no-change $pass"
done
clean_corpus
record_load build-end
