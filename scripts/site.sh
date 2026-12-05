#!/usr/bin/env bash
# The oxabl-only figures of oxabl.org's speed block: criterion benches,
# command-line wall time and memory, and the memory of a long editor session.
# Writes $RESULTS/criterion.txt, cli.txt and soak.json.
source "$(dirname "${BASH_SOURCE[0]}")/common.sh"
cd "$OXABL_SRC" || exit
bench() { cargo bench -q -p "$1" --bench "$2" -- "$3" 2>&1 | tee -a "$RESULTS/criterion.txt"; }
: > "$RESULTS/criterion.txt"
record_load criterion-start
bench oxabl_pipeline completion_bench '^completion/(request_stale/expression|fresh/run_large)$'
bench oxabl_daemon daemon_cycle_bench '^daemon_cycle/warm_single_edit_cycle$'
bench oxabl_daemon daemon_features_bench '^daemon_cycle/features_on_one_revision$'
bench oxabl_pipeline references_bench '^references/search_every_lens_of_a_class$'
bench oxabl_bench e2e_bench '^(check/file|format/file_end_to_end|navigation/definitions)$'
record_load criterion-end
scripts/bench/cli.sh --tools time --preset erp --only check-lsp,check-ws,format-ws --out "$WORK/cli" 2>&1 | tee "$RESULTS/cli.txt"
record_load cli-end
runtime=$(mktemp -d /tmp/oxsoak.XXXXXX)
python3 -I scripts/soak/session.py --binary "$OXABL_BIN" --runtime "$runtime" --edits 5000 --rate 100 \
    --out "$RESULTS/soak" > /dev/null
record_load soak-end
