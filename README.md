# oxabl-benches

The harnesses behind the benchmark figures that oxabl publishes (oxabl.org and the launch video), so that anyone can measure them again on their own machine.

Every ABL input is synthetic: oxabl's workspace generator writes the ABL code and its schema, so no figure depends on a private codebase. `./bench throughput` also parses public files of other projects; the script downloads them and checks their SHA-256, and none is committed. The results of each published run are in `results/`, with the machine they ran on.

## What is measured

| Script | Figures | Tools |
| --- | --- | --- |
| `./bench lsp` | LSP initialize, time to the first completion, completion p50 over four contexts, settled and peak RSS of the server's processes | oxabl and Riverside, each as its VS Code extension starts it |
| `./bench build` | CPU time and peak RSS of each tool's own processes, for a cold build of the whole workspace and for a no change rebuild | `oxabl build` and Riverside's language server in "Build everything" mode |
| `./bench parse` | Wall time and peak RSS of a parse of every compile unit, on 16 threads and on 1 | oxabl and Riverside's Proparse, through oxabl's `scripts/bench/compare/compare.sh` |
| `./bench site` | The oxabl-only figures of oxabl.org's speed block: criterion benches, `oxabl check` and `oxabl format --check` on the workspace, and the memory of a 5,000-edit editor session | oxabl |
| `./bench throughput` | MB/s and lines/s on one core, median and spread, with and without dropping the syntax tree: oxabl's lexer, lexer and parser, and whole front end (preprocessor, includes, lexer, parser) in memory over every compile unit; the parsers of other languages on public files | oxabl; oxc, swc, swc-next and tree-sitter (JavaScript grammar) on JavaScript and TypeScript; Ruff's parser on Python; esbuild's `js_parser.Parse` |
| `./bench techniques` | Where the speed comes from: oxabl's lexer and parser built from four revisions of its history, and micro-benches of the generated keyword `match` against hash maps, `memchr` scans against byte loops, and case-folded name ids against `HashMap<String, _>`. Both sides of each pair are checked to give the same results | oxabl |

`versions.env` pins the versions. The published results of `./bench lsp`, `build`, `parse` and `site` used oxabl 10.0.1 (the binary in VS Code extension 0.17.1), Riverside's OpenEdge ABL extension 1.38.1 (language server 1.28.1, Proparse 3.11.1) and OpenEdge 12.8. `./bench throughput` and `./bench techniques` build oxabl's crates at `OXABL_THROUGHPUT_REV` and the other parsers at the versions that `versions.env` names; the harnesses in `harness/` have a `Cargo.lock` each.

### The workspace

`scripts/bench/gen-workspace --preset erp` in the oxabl repository writes it from a fixed seed: 14,380 files, 10,386 compile units (8,210 procedures and 2,176 classes) and 5,495,462 lines, with one database schema (`schema/app.df`, 1,230 tables). The generator at `oxabl-v10.0.1` wrote classes that the compiler rejects (a method defined again without `OVERRIDE`); `patches/0001-bench-generator-override.patch` fixes that, and `setup.sh` applies it while the pinned tag needs it. With the patch, every unit compiles with OpenEdge 12.8 and no error. `./bench setup` prints one SHA-256 of the generated files; when it equals the `sha256` line in a result's `corpus.txt`, you measure the same input.

### The inputs of `./bench throughput`

`inputs.txt` lists the public files with their SHA-256 and a URL pinned to a tag or a commit; the script stops when a download does not match. `typescript.js` and `cal.com.tsx` come from the oxc project's parser benchmark, `checker.ts` from the TypeScript repository, `three.module.js` from the three.js package, `dataset.py` and `pydantic_types.py` from Ruff's benchmark resources and `test_descr.py` from CPython. Each file keeps the licence of its project, and none is committed: the script downloads them to `work/inputs/`. The two ABL inputs, `large_mixed.abl` (1,048,400 bytes) and `lsp_bench_expanded.abl`, are written from oxabl's own bench fixtures. esbuild's parser is in an internal Go package, so `patches/esbuild/0001-parsebench.patch` adds one small command to a checkout of esbuild at the tag in `versions.env`.

### How each tool is set up

Both tools get the same PROPATH, schema and OpenEdge session settings:

| Setting | oxabl | Riverside |
| --- | --- | --- |
| PROPATH | `include_paths = ["src", "."]` (the workspace's `oxabl.toml`) | `src` as a source directory, then `.` as a PROPATH entry (`templates/openedge-project.json`) |
| Schema | `schema/app.df` | `schemaFile: schema/app.df` |
| Database for the compiler | `app`, made from the `.df`, connected `-RO` | the same |
| OpenEdge sessions | 8 build workers, `_progres -b` (`templates/build-overlay.toml`) | `numThreads: 8`, `graphicalMode: false` |
| Compile options | none | none; Riverside writes XREF for its own analysis |
| Build mode | `oxabl build` | `abl.buildMode` 1 ("Build everything") for the build, 4 ("No build") for the LSP figures |

## Rules of the measurement

- **OpenEdge is never timed or counted.** Both tools drive OpenEdge sessions to compile, and the OpenEdge licence makes benchmark results of OpenEdge confidential. So the build figures are the CPU time (user and system, `tool_cpu_s`) and the peak RSS of each tool's own processes. A process's CPU time leaves out its children, and every `_progres` process and its children are left out of the memory (and reported apart as `openedge_peak_rss_mb`, which is not published). The wall time of a build is mostly OpenEdge compiling; the scripts record it (`wall_s`) to check a run, and it is not published. For oxabl the LSP figures add the `oxabl lsp` process and its daemon, each counted once.
- **A build that does not build everything does not count.** `riverside_build.py` fails when Riverside queues no task, and reports the r-code files it wrote and every file with an error diagnostic. Check `rcode_files` (10,386) and `files_with_errors` (0) in `build.jsonl`, and `failed` in oxabl's build log.
- **No change rebuild** is a build with every unit up to date: for oxabl a second `oxabl build`, for Riverside a new language server on the project with its r-code in place.
- **Compare warm JVM passes** for Proparse: its first pass includes class loading and JIT. oxabl is a native binary, and each of its runs is a new process.
- **One core, the same for every tool.** `./bench throughput` and `./bench techniques` run each tool on one core (`BENCH_CPU`, core 2 by default) and report decimal MB/s (1 MB is 1,000,000 bytes) and lines/s of the median of the samples, with the minimum and maximum. Every harness reports a parse with the tree dropped inside the timed region and, where the tree has a cost to drop, with the drop left out (`no-drop`). Each parser builds with its own project's release profile: oxc and swc-next with fat LTO and one codegen unit, Ruff with its parser crates at one codegen unit, oxabl with Cargo's default release profile (no LTO).
- **The figures are not a ranking of languages.** ABL is case-insensitive, has more than a thousand keyword spellings and has a preprocessor; the other inputs are JavaScript, TypeScript and Python. The tools also do different work in the call that is timed: oxc and swc-next write into an arena and drop it at once, oxabl's pools are owned vectors, esbuild's `js_parser.Parse` also binds scopes and checks exports and runs the Go collector on the one core, and tree-sitter builds a concrete tree for incremental reparsing. For oxabl's whole front end the bytes are those after include expansion, which `./bench expanded` (also run by `parse` and `throughput`) writes to `corpus.txt`.
- **A smoke run is not a result.** `BENCH_SMOKE=1` runs a few samples on a few compile units to show that a script works. Its output must not be published.
- **Record the load.** Wall time follows the load of the whole machine; every script writes the load average before and after it to `load.txt`. Run on a quiet machine, and run a figure again when the load was high.

## Run it

Requirements:

- Linux x86_64, Python 3.11 or later, git, and a Rust toolchain (the setup builds oxabl's workspace generator, and `./bench site` runs criterion).
- An OpenEdge 12.8 installation with a developer licence, as `DLC`. The OpenEdge binaries need `libcrypt.so.1`; on a distribution that no longer ships it (Arch: `libxcrypt-compat`), put a copy in a directory and set `OE_LIB` to it.
- VS Code with both extensions: `code --install-extension oxabl-project.oxabl@0.17.1` and `code --install-extension riversidesoftware.openedge-abl-lsp@1.38.1`. The scripts find them in `~/.vscode/extensions` (`VSCODE_EXTENSIONS` changes that, and `OXABL_BIN` and `RIVERSIDE_EXT` name them directly).
- For `./bench parse`: Java 21, Maven and GNU time. With nix: `nix shell nixpkgs#jdk21 nixpkgs#maven nixpkgs#time`.
- For `./bench throughput` and `./bench techniques`: no OpenEdge and no VS Code (leave `DLC` unset and `./bench setup` makes the workspace only), `taskset`, curl, and a Rust toolchain. `./bench throughput` also needs Go (esbuild) and a C compiler (tree-sitter). The first run builds oxabl's crates and the parsers, with fat LTO for some, which takes some minutes.

```sh
export DLC=/path/to/openedge-12.8
./bench setup      # clone oxabl at the tag, generate the workspace, make the database
./bench machine    # record the machine and versions
./bench lsp        # about 10 minutes
./bench build      # about 25 minutes
./bench parse      # about 25 minutes
./bench site       # about 5 minutes
./bench throughput # about 10 minutes, and the first build
./bench techniques # about 5 minutes, and the first build
```

`./bench throughput` and `./bench techniques` need only `./bench setup` before them, and no `DLC`: `./bench setup` skips the database and the OpenEdge project files without it. To check that they work, run them with `BENCH_SMOKE=1`. To change a pin in `versions.env`, run with `UPDATE_LOCKS=1` once: the build then writes the new `Cargo.lock` into `harness/`.

Everything goes below `work/` (`WORK` changes it) and the results below `work/results/` (`RESULTS`). Each script runs one tool at a time; do not run two scripts at once.

## Results

`results/<date>-<cpu>/` holds the raw output of a published run and a `summary.md` that derives each figure from it. `results/2026-12-11-xeon-8462y/` holds the first run of `./bench throughput` and `./bench techniques`.

## Licence

MIT. Riverside's extension and Proparse, OpenEdge and VS Code keep their own licences; this repository downloads or uses them and redistributes none of them. Benchmark results of OpenEdge itself are subject to Progress's licence terms: these harnesses time oxabl and Riverside, and OpenEdge only as the compiler that both tools drive.
