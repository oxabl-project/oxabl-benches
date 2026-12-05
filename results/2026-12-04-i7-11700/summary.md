# 2026-12-04, Intel Core i7-11700

oxabl 10.0.1 (VS Code extension 0.17.1) against Riverside's OpenEdge ABL extension 1.38.1, on the generated `erp` workspace (14,380 files, 10,386 compile units, 5,495,462 lines). The machine is in `machine.txt`. Each figure is the median of three passes unless the line says otherwise.

## Editor (`lsp.jsonl`)

The typical file is `src/app/m12/p1299.p` (128 lines and 5 includes); the large file is `src/app/m17/p1792.p` (about 18,000 lines). Completion is the median of the p50 over four contexts, 30 requests each. Riverside's memory is its JVM; its OpenEdge sessions are not counted.

| Figure | oxabl | Riverside | Ratio |
| --- | --- | --- | --- |
| LSP initialize, typical file | 50.0 ms | 1,449 ms | 29x faster |
| Completion p50, typical file | 0.72 ms | 558 ms | 775x faster |
| Completion p50, large file | 1.73 ms | 2,889 ms | 1,670x faster |
| Settled RSS, typical file | 78 MB | 1,236 MB | 15.8x less |
| Settled RSS, large file | 120 MB | 1,186 MB | 9.9x less |

## Build (`build.jsonl`)

Every pass of both tools compiled all 10,386 units with no error (Riverside: `rcode_files` and `files_with_errors`). The figures are each tool's own processes; OpenEdge is not timed or counted.

| Figure | oxabl | Riverside | Ratio |
| --- | --- | --- | --- |
| Cold build, CPU time | 108 s | 1,357 s | 12.6x less |
| No change rebuild, CPU time | 5.2 s | 50.3 s | 9.6x less |
| Cold build, peak RSS | 267 MB | 6,905 MB | 26x less |

Riverside's peak RSS ranged from 4,223 to 7,541 MB over the three passes: its JVM grows its heap up to a quarter of RAM before it collects.

## Parse (`parse-16.txt`, `parse-1.txt`)

Proparse is the median of its warm passes (2 and 3). Neither tool failed a file.

| Figure | oxabl | Proparse | Ratio |
| --- | --- | --- | --- |
| 16 threads, wall time | 2.13 s | 99.7 s | 47x faster |
| 16 threads, peak RSS | 212 MB | 8,336 MB | 39x less |
| 1 thread, wall time | 13.3 s | 276 s | 21x faster |
| 1 thread, peak RSS | 38 MB | 1,722 MB | 45x less |

## oxabl only (`criterion.txt`, `cli.txt`, `soak.json`)

| Figure | Value | Source |
| --- | --- | --- |
| Autocomplete inside an expression, 10,000-line file | 3.5 ms | `completion/request_stale/expression` |
| Check a 3,385-line file again after a keystroke | 1.5 ms | `daemon_cycle/warm_single_edit_cycle` |
| Go to definition | 2.4 ms | `navigation/definitions` |
| Features after an edit | 6.0 ms | `daemon_cycle/features_on_one_revision` |
| Autocomplete a RUN target, 20,000 programs | 7.2 ms | `completion/fresh/run_large` |
| References of a class and its 70 methods | 8.2 ms | `references/search_every_lens_of_a_class` |
| Format one 3,385-line program | 1.7 ms | `format/file_end_to_end` |
| Lint one 3,385-line program | 2.9 ms | `check/file` |
| Format check of the workspace, 16 threads | 0.36 s | `cli.sh format-ws` (one run) |
| Lint the workspace, 16 threads | 5.1 s | `cli.sh check-ws` (one run) |
| Memory: lint one file | 15 MB | `cli.sh check-lsp` |
| Memory: lint the workspace | 319 MB | `cli.sh check-ws` |
| Memory: LSP and daemon after 5,000 edits | 51 MB | `soak.json`, `rss_kb_start_peak_end` of both |

Criterion figures are the middle estimate. `completion/request_stale/expression` was 0.21 ms at commit 9370c94; oxabl issue #880 tracks that change.

## Load

Another workload shared the machine during part of the runs. Each figure above comes from a run on a quiet machine, or from one whose result matched a quiet run: the three `e2e_bench` figures, the 16-thread oxabl parse and the `cli.sh` figures were run again when the load average was below 2. CPU time and memory are not sensitive to load in the way wall time is.
