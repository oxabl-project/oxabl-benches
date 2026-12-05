#!/usr/bin/env bash
# LSP initialize, completion and memory of both servers, on a typical file and
# on the largest file, three passes each. Writes $RESULTS/lsp.jsonl.
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
out=$RESULTS/lsp.jsonl
: > "$out"
record_load lsp-start
for file in src/app/m12/p1299.p src/app/m17/p1792.p; do
    for _ in 1 2 3; do
        clean_corpus
        python3 -I "$REPO/harness/lsp_compare.py" oxabl "$OXABL_BIN" "$CORPUS" --file "$file" --runs 30 --settle 30 >> "$out"
        clean_corpus
        oe_env python3 -I "$REPO/harness/lsp_compare.py" riverside "$RIVERSIDE_EXT" "$CORPUS" --dlc "$DLC" \
            --file "$file" --runs 30 --settle 30 >> "$out"
    done
done
clean_corpus
record_load lsp-end
