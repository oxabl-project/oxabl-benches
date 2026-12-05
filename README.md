# oxabl-benches

The harnesses behind the benchmark figures that oxabl publishes (oxabl.org and the launch video), so that anyone can measure them again on their own machine.

Every input is synthetic: oxabl's workspace generator writes the ABL code and its schema, so no figure depends on a private codebase. The results of each published run are in `results/`, with the machine they ran on.

## What is measured

| Script | Figures | Tools |
| --- | --- | --- |
| `./bench lsp` | LSP initialize, time to the first completion, completion p50 over four contexts, settled and peak RSS of the server's processes | oxabl and Riverside, each as its VS Code extension starts it |
| `./bench build` | CPU time and peak RSS of each tool's own processes, for a cold build of the whole workspace and for a no change rebuild | `oxabl build` and Riverside's language server in "Build everything" mode |
| `./bench parse` | Wall time and peak RSS of a parse of every compile unit, on 16 threads and on 1 | oxabl and Riverside's Proparse, through oxabl's `scripts/bench/compare/compare.sh` |
| `./bench site` | The oxabl-only figures of oxabl.org's speed block: criterion benches, `oxabl check` and `oxabl format --check` on the workspace, and the memory of a 5,000-edit editor session | oxabl |

`versions.env` pins the versions. The published results used oxabl 10.0.1 (the binary in VS Code extension 0.17.1), Riverside's OpenEdge ABL extension 1.38.1 (language server 1.28.1, Proparse 3.11.1) and OpenEdge 12.8.

### The workspace

`scripts/bench/gen-workspace --preset erp` in the oxabl repository writes it from a fixed seed: 14,380 files, 10,386 compile units (8,210 procedures and 2,176 classes) and 5,495,462 lines, with one database schema (`schema/app.df`, 1,230 tables). The generator at `oxabl-v10.0.1` wrote classes that the compiler rejects (a method defined again without `OVERRIDE`); `patches/0001-bench-generator-override.patch` fixes that, and `setup.sh` applies it while the pinned tag needs it. With the patch, every unit compiles with OpenEdge 12.8 and no error. `./bench setup` prints one SHA-256 of the generated files; when it equals the `sha256` line in a result's `corpus.txt`, you measure the same input.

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
- **Record the load.** Wall time follows the load of the whole machine; every script writes the load average before and after it to `load.txt`. Run on a quiet machine, and run a figure again when the load was high.

## Run it

Requirements:

- Linux x86_64, Python 3.11 or later, git, and a Rust toolchain (the setup builds oxabl's workspace generator, and `./bench site` runs criterion).
- An OpenEdge 12.8 installation with a developer licence, as `DLC`. The OpenEdge binaries need `libcrypt.so.1`; on a distribution that no longer ships it (Arch: `libxcrypt-compat`), put a copy in a directory and set `OE_LIB` to it.
- VS Code with both extensions: `code --install-extension oxabl-project.oxabl@0.17.1` and `code --install-extension riversidesoftware.openedge-abl-lsp@1.38.1`. The scripts find them in `~/.vscode/extensions` (`VSCODE_EXTENSIONS` changes that, and `OXABL_BIN` and `RIVERSIDE_EXT` name them directly).
- For `./bench parse`: Java 21, Maven and GNU time. With nix: `nix shell nixpkgs#jdk21 nixpkgs#maven nixpkgs#time`.

```sh
export DLC=/path/to/openedge-12.8
./bench setup      # clone oxabl at the tag, generate the workspace, make the database
./bench machine    # record the machine and versions
./bench lsp        # about 10 minutes
./bench build      # about 25 minutes
./bench parse      # about 25 minutes
./bench site       # about 5 minutes
```

Everything goes below `work/` (`WORK` changes it) and the results below `work/results/` (`RESULTS`). Each script runs one tool at a time; do not run two scripts at once.

## Results

`results/<date>-<cpu>/` holds the raw output of a published run and a `summary.md` that derives each figure from it.

## Licence

MIT. Riverside's extension and Proparse, OpenEdge and VS Code keep their own licences; this repository downloads or uses them and redistributes none of them. Benchmark results of OpenEdge itself are subject to Progress's licence terms: these harnesses time oxabl and Riverside, and OpenEdge only as the compiler that both tools drive.
