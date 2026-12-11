# 2026-12-11, Intel Xeon Platinum 8462Y+

How fast oxabl's lexer, parser and front end are per core, next to the parsers of other languages, and where that speed comes from. The machine is in `machine.txt`: a 24-core KVM guest with 62 GiB.

**These numbers came from the first version of the harness.** Its author ran it by hand and did not keep its code. `./bench throughput` and `./bench techniques` are a rewrite that measures the same things and prints the same lines as the raw files here. The rewrite can differ in small ways:

- The workspace of this run was written by a generator without the `OVERRIDE` fix (`patches/0001-bench-generator-override.patch`). The workspace that `./bench setup` makes now has the same 5,495,462 lines and 33,525 more bytes (3,725 more tokens), which is 0.002%. `corpus.txt` here holds the numbers of the run's own workspace. Its SHA-256 was not recorded.
- The first harness measured swc-next and tree-sitter with the tree dropped only. The rewrite also prints the `no-drop` line for them.
- The Proparse and `oxabl conformance` rows were measured by running Riverside's benchmark class and oxabl's own command on a pinned core, by hand. `./bench parse` runs the same two tools on 16 threads and on 1, not pinned, so its figures differ from the rows here (see `results/2026-12-04-i7-11700/`).
- oxabl was version 10.1.0 plus 42 commits. Its lexer, parser, AST and preprocessor are those of the commit that `versions.env` pins.

The raw files are the harness output with the paths of the machine and the process counts of the load check taken out. `industry-parsers.txt` ends with an early run of esbuild; the figures below use `esbuild.txt`. Before each timed run no `rustc` was running and the load average was below 4.0 (`load.txt`).

## Parse throughput per core

Decimal MB/s (1 MB is 1,000,000 bytes) and lines/s on one core, the median of the samples, with the tree dropped inside the timed region unless the row says otherwise. For the whole workspace the bytes are those after include expansion: 1,384,769,892 bytes, 35,668,825 lines and 239,669,189 tokens over 10,386 compile units, with no parse error (`corpus.txt`). That is 6.57 times the 210,637,732 bytes of the files before expansion.

| Parser | Scope | Input | Cores | Median time | MB/s | Lines/s |
| --- | --- | --- | --- | --- | ---: | ---: |
| swc-next 0.10.1 (arena) | JS and TS parse | `typescript.js` (8.21 MB), `checker.ts` (3.06 MB), `cal.com.tsx` (1.06 MB), `three.module.js` (1.31 MB) | 1 | 26.1, 7.42, 3.05, 4.01 ms | 315 to 412 | 6.58M to 13.60M |
| oxc 0.162.0 (arena) | JS and TS parse | the same four files | 1 | 42.2, 15.3, 6.96, 5.86 ms | 152 to 225 | 3.45M to 9.32M |
| oxabl, `tokenize` | ABL lexer on expanded text | `large_mixed` (1.05 MB), `lsp_bench` (131 KB), largest unit (1.22 MB), all 10,386 units (1.385 GB) | 1 | 4.12 ms, 0.34 ms, 3.31 ms, 4.03 s | 245 to 390 (343 on all units) | 7.97M to 9.43M |
| oxabl, lexer and parser | ABL on expanded text | the same four inputs | 1 | 11.0 ms, 0.95 ms, 12.4 ms, 13.37 s | 93 to 137 (104 on all units) | 2.39M to 3.24M |
| oxabl, whole front end in memory | preprocessor, includes, lexer, parser | all 10,386 units | 1 | 15.69 s (15.23 to 16.70) | 88.3 | 2.27M |
| oxabl, `conformance --preprocess` | whole front end from disk | all 10,386 units | 1 | 14.19 s (12.73 to 17.54) | 97.6 | 2.51M |
| oxabl, `conformance --preprocess` | whole front end from disk | all 10,386 units | 16 (cores 0 to 15) | 1.31 s (1.28 to 1.35) | 66.1 per core, 1,057 in total | 1.70M per core, 27.2M in total |
| Ruff 0.17.7 `parse_module` | Python parse | `dataset.py` (43 KB), `pydantic_types.py` (27 KB), `test_descr.py` (202 KB) | 1 | 0.69, 0.26, 2.74 ms | 62 to 103 (77 to 122 no-drop) | 2.15M to 3.21M |
| swc 48.1.1 (heap AST) | JS and TS parse | the same four files | 1 | 127.6, 30.9, 15.6, 18.7 ms | 64 to 99 (64 to 120 no-drop) | 1.34M to 2.93M |
| esbuild v0.28.2 `js_parser.Parse` | JS and TS parse, scope binding, Go collector | `typescript.js`, `checker.ts`, `three.module.js` | 1 (`GOMAXPROCS=1`) | 419.9, 116.4, 62.5 ms | 20 to 26 | 409K to 873K |
| tree-sitter 0.27.2, JavaScript grammar 0.25.0 | concrete syntax tree | `typescript.js`, `three.module.js` | 1 | 1,017 and 137 ms | 8.1 to 9.6 | 169K to 397K |
| Proparse 3.11.1 (Java 21) | ABL preprocessor, includes, parser; warm passes 2 and 3 | all 10,386 units | 1 (SerialGC, see below) | 698.0 s (688.8 to 707.1) | 1.98 | 51.1K |
| Proparse 3.11.1 (Java 21) | the same | all 10,386 units | 16 (cores 0 to 15, G1GC) | 102.75 s (99.81 to 105.69) | 0.84 per core, 13.5 in total | 21.7K per core, 347K in total |

The ranges run over the input files of a row, and the slowest and fastest file are not the same for every tool. `cal.com.tsx` is not in esbuild's range: esbuild reports 1,330 errors on it (a file with many `export default`), and its time of 0.50 MB/s includes formatting them (`esbuild.txt`).

Peak memory: oxabl 38.3 MB on 1 thread and 330 MB on 16; Proparse 637 MB on 1 pinned core and 4,588 MB on 16. Against Proparse on the 16 cores, oxabl takes 1.31 s against 102.75 s (78.4 times less wall time), 20.4 against 1,430 CPU seconds per pass (70.1 times less) and 330 MB against 4,588 MB. On the one pinned core, 14.19 s against 698.0 s (49.2 times).

Build profiles. oxc and swc-next: `opt-level = 3`, fat LTO, one codegen unit, `panic = "abort"`, mimalloc. Ruff: fat LTO, its parser crates at one codegen unit, jemalloc. oxabl: Cargo's default release profile (no LTO, 16 codegen units), jemalloc. esbuild: `go build`. Proparse: OpenJDK 21.0.13.1 with its default flags.

## Where the speed comes from

Two methods on one pinned core. The first builds oxabl's lexer and parser from four revisions of its own history and runs one harness on `large_mixed` (1,048,400 bytes, 34,080 lines, 175,681 tokens) and `lsp_bench` expanded (130,855 bytes, 3,432 lines, 20,520 tokens). The second replays the bytes, words and names of those inputs against the plain way of doing the same work.

| Revision | Token | `large_mixed` lex | parse | lex and parse | `lsp_bench` lex | parse | lex and parse |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `888c13a4~1`, before names and expressions move into per-program pools (#632) | 48 B | 7.78 ms (134.8 MB/s) | 16.07 ms (65.2) | 25.66 ms (40.9) | 0.577 ms (227.0) | 1.515 ms (86.4) | 2.186 ms (59.9) |
| `fb7bc657~1`, after the pools and statement pools, before the 12-byte token (#639) | 48 B | 7.65 ms (137.1) | 8.84 ms (118.6) | 18.74 ms (55.9) | 0.545 ms (240.2) | 0.861 ms (151.9) | 1.461 ms (89.6) |
| `fb7bc657`, with the 12-byte token | 12 B | 4.86 ms (215.6) | 9.21 ms (113.8) | 14.14 ms (74.2) | 0.355 ms (368.4) | 0.740 ms (176.8) | 1.044 ms (125.3) |
| the pinned revision | 12 B | 4.12 ms (254.3) | 6.52 ms (160.7) | 11.00 ms (95.3) | 0.336 ms (389.7) | 0.607 ms (215.5) | 0.953 ms (137.3) |

`./bench techniques` checks that all four revisions give the same tokens and statements on both inputs, and fails when they do not. From the first row to the last, lexer and parser together are 2.33 times faster on `large_mixed` and 2.29 times on `lsp_bench`, and the parse alone 2.46 and 2.50 times. From the second row to the third, the 12-byte token makes the lexer 1.54 to 1.57 times faster and cuts lexer and parser time by 24.6% to 28.5%.

| Technique | What was compared | Without | With | Ratio | Saving |
| --- | --- | --- | --- | ---: | --- |
| Generated keyword `match` | the 111,200 words of `large_mixed` (67.7% are keywords) against a table of 1,001 spellings, results equal | `HashMap<String>` with `to_ascii_lowercase`: 4.52 ms. `HashMap<&str>` on a stack buffer: 3.99 ms. `FxHashMap<&str>`: 2.90 ms | generated `match` on `(length, first byte)`: 1.40 ms | 3.23, 2.85, 2.07 | against `HashMap<String>`: 3.12 ms, 42.9% of lex time and 22.2% of lexer and parser time; against `FxHashMap`: 1.50 ms, 26.5% and 12.0% |
| `memchr` scan of the preprocessor | 6,160 stops of the body scan over `large_mixed`, same stops | byte loop: 1.427 ms (735 MB/s) | `memchr`, `memchr2`, `memchr3`: 0.1315 ms (7,972 MB/s) | 10.85 | 1.30 ms, 81.1% of preprocess time of a file without includes and 10.3% of preprocess, lexer and parser. Preprocessing is 6.6% of the front end on the workspace, so the share there is small |
| Case-folded name ids | 6,620 identifier occurrences, 121 spellings of `lsp_bench`: one declare pass and three lookup passes, same answers | `HashMap<String, u32>` with `to_ascii_lowercase` per operation: 0.720 ms | `FoldedNames` and `FxHashMap<FoldedNameId, u32>`: 0.0606 ms | 11.88 | 0.660 ms, 75.9% of declare and resolve passes (0.210 ms). This is in the semantic passes, not in lexer and parser |

Stage split of the front end over all units on one core: preprocessing 1.035 s (6.6%), lexing 4.035 s (25.7%), parsing and building and dropping the tree about 10.6 s (67.7%).

## Caveats

- The languages are not comparable. ABL is case-insensitive, has 1,001 keyword spellings in the generated matcher (abbreviations included; 67.7% of the words of `large_mixed` are keywords), keywords with spaces (`NO LOCK`), keywords that are also names, and a textual preprocessor with include arguments. JavaScript, TypeScript and Python are case-sensitive, have about 40 to 65 keywords and no preprocessor. `large_mixed` is ten parser test files repeated 40 times and is denser in tokens (168 per KB) than the generated units.
- Each tool builds with its own profile, and oxabl's has no LTO. oxc and swc-next parse into a bump arena that they drop at once (oxc is 194.5 MB/s with the drop and 195.7 without). oxabl's pools are owned vectors, so a Salsa query can store a `Program` with no lifetime; dropping them costs 4% to 9% (92.7 against 96.5 MB/s on `large_mixed`, 99.1 against 108.5 on the largest unit).
- The timed call does different work in each tool. esbuild's `js_parser.Parse` also binds scopes and checks exports, and its Go collector runs on the one core. tree-sitter builds a concrete tree for incremental reparsing. Proparse's figure is the full front end, with a JVM.
- Pinning the JVM to one core makes OpenJDK 21 report one processor, which picks SerialGC and puts JIT compilation on that core. The unpinned run on another machine (`results/2026-12-04-i7-11700/`) took 276.5 s for Proparse and 13.35 s for oxabl, 20.7 times. The 16-core comparison, with G1GC and parallel JIT, is the fair one.
- Riverside's Proparse 3.11.1 only. Consultingwerk's Proparse 5.1.0 was not run.
- A shared KVM guest. With the load below 2.5 and no build running, wall times of multi-second runs still moved by 10% to 25% between runs (`oxabl-conformance-1t-warm.txt`: 12.73, 14.19 and 17.54 s at 99% CPU), which is host frequency scaling or hypervisor scheduling. The spread of every row is in the raw files.
