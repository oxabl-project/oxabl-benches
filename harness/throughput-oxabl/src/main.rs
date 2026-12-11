//! Throughput of oxabl's front end, in memory on the calling thread:
//! the lexer, the lexer and parser, and the whole front end (preprocessor,
//! includes, lexer, parser) over every compile unit of the generated workspace.
//!
//! Usage:
//!   throughput-oxabl dump INPUTS_DIR        write the two small ABL inputs
//!   throughput-oxabl stats CORPUS           the size of the workspace, expanded
//!   throughput-oxabl run INPUTS_DIR CORPUS  measure
//!
//! `scripts/throughput.sh` pins the thread to one core.

use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use oxabl_bench::fixtures;
use oxabl_common::FileId;
use oxabl_lexer::tokenize;
use oxabl_parser::{Parser, Program};
use oxabl_pipeline::{ConfigOverrides, LintPipeline, PipelineConfig};
use oxabl_preprocessor::Preprocessor;
use oxabl_workspace::{FileSystem, InMemoryFileSystem, discover_path};

mod report;
use report::{Input, Plan, bench_no_drop, bench_with_drop, count_lines};

#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

/// The file id of the file a run starts from, as oxabl's own commands use it.
const ROOT_FILE_ID: FileId = FileId::new(1);

/// The workspace in memory, with the search paths of its compile units.
struct Corpus {
    root: PathBuf,
    fs: InMemoryFileSystem,
    config: PipelineConfig,
    /// The compile units, sorted.
    roots: Vec<PathBuf>,
    abl_files: usize,
    abl_bytes: usize,
    abl_lines: usize,
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Read every file of the workspace, and find its compile units the way
/// `oxabl conformance` does, with the search paths `-I . -I src`.
fn load_corpus(dir: &Path) -> Corpus {
    let root = dir
        .canonicalize()
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let mut files = Vec::new();
    walk(&root, &mut files);
    files.sort();
    let mut fs = InMemoryFileSystem::new();
    let (mut abl_files, mut abl_bytes, mut abl_lines) = (0, 0, 0);
    for path in files {
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let is_abl = !matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("toml" | "df")
        );
        if is_abl {
            abl_files += 1;
            abl_bytes += text.len();
            abl_lines += count_lines(&text);
        }
        fs.insert(path, text);
    }
    let overrides = ConfigOverrides {
        include_paths: vec![root.clone(), root.join("src")],
        ..Default::default()
    };
    let (config, warnings) = PipelineConfig::resolve_style_only(&root, &overrides);
    assert!(
        warnings.is_empty(),
        "the workspace configuration has warnings"
    );
    let mut roots = discover_path(&root).expect("discover the compile units");
    roots.sort();
    assert!(!roots.is_empty(), "no compile units in {}", root.display());
    Corpus {
        root,
        fs,
        config,
        roots,
        abl_files,
        abl_bytes,
        abl_lines,
    }
}

impl Corpus {
    /// The units that a run uses: all of them, or the first few under `BENCH_SMOKE`.
    fn units(&self) -> &[PathBuf] {
        if report::smoke() {
            &self.roots[..self.roots.len().min(300)]
        } else {
            &self.roots
        }
    }

    fn source(&self, root: &Path) -> Arc<str> {
        self.fs
            .read(root)
            .unwrap_or_else(|e| panic!("{}: {e}", root.display()))
    }

    /// One compile unit with its includes expanded: the text the lexer sees.
    fn expand(&self, root: &Path) -> Arc<str> {
        let source = self.source(root);
        let include_paths = self.config.include_paths_for(Some(root), &source);
        let preprocessor = Preprocessor::new(&self.fs, &include_paths);
        let file = preprocessor
            .process(ROOT_FILE_ID, &source)
            .unwrap_or_else(|_| panic!("preprocess {}", root.display()));
        file.to_text()
    }

    fn relative(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .display()
            .to_string()
    }
}

fn lex_parse(text: &str) -> Program {
    let tokens = tokenize(text);
    Parser::new(&tokens, text).parse_program()
}

/// Size of the expanded workspace: what every ERP figure divides by.
struct Expanded {
    texts: Vec<Arc<str>>,
    bytes: usize,
    lines: usize,
    tokens: usize,
    errors: usize,
    /// Index of the largest text, by bytes.
    largest: usize,
}

fn expand_all(corpus: &Corpus, units: &[PathBuf]) -> Expanded {
    let mut e = Expanded {
        texts: Vec::new(),
        bytes: 0,
        lines: 0,
        tokens: 0,
        errors: 0,
        largest: 0,
    };
    for (i, root) in units.iter().enumerate() {
        let text = corpus.expand(root);
        e.bytes += text.len();
        e.lines += count_lines(&text);
        let tokens = tokenize(&text);
        e.tokens += tokens.len();
        e.errors += Parser::new(&tokens, &text).parse_program().errors.len();
        if text.len() > e.texts.get(e.largest).map_or(0, |t| t.len()) {
            e.largest = i;
        }
        e.texts.push(text);
    }
    e
}

fn dump(dir: &Path) {
    let mixed = fixtures::large_mixed();
    std::fs::write(dir.join("large_mixed.abl"), &mixed).unwrap();
    let (fs, config, path, raw) = fixtures::lsp_bench();
    let expansion = LintPipeline::new(&config, &fs)
        .with_file(&path)
        .expand(&raw);
    let expanded = expansion.text().expect("lsp_bench expands");
    std::fs::write(dir.join("lsp_bench_expanded.abl"), expanded).unwrap();
    println!(
        "large_mixed.abl: {} bytes; lsp_bench_expanded.abl: {} bytes (from {} bytes)",
        mixed.len(),
        expanded.len(),
        raw.len()
    );
}

fn stats(corpus: &Corpus) {
    let root_bytes: usize = corpus.roots.iter().map(|r| corpus.source(r).len()).sum();
    let root_lines: usize = corpus
        .roots
        .iter()
        .map(|r| count_lines(&corpus.source(r)))
        .sum();
    let e = expand_all(corpus, &corpus.roots);
    assert_eq!(e.errors, 0, "the expanded units have parse errors");
    let row = |key: &str, value: usize| println!("{key:<25}{value}");
    row("abl_files", corpus.abl_files);
    row("abl_bytes", corpus.abl_bytes);
    row("abl_lines", corpus.abl_lines);
    row("roots", corpus.roots.len());
    row("root_bytes", root_bytes);
    row("root_lines", root_lines);
    row("expanded_bytes", e.bytes);
    row("expanded_lines", e.lines);
    row("expanded_tokens", e.tokens);
}

fn read_input(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name))
        .unwrap_or_else(|e| panic!("{name}: {e}; run `throughput-oxabl dump` first"))
}

/// The four measurements of one text: lexer, parser, both, and both with the
/// tree dropped outside the timed region.
fn bench_text(label: &str, text: &str) {
    let tokens = tokenize(text);
    let program = Parser::new(&tokens, text).parse_program();
    assert!(program.errors.is_empty(), "{label} has parse errors");
    let at = |what: &str| format!("{label} [{what}]");
    let (bytes, lines, token_count) = (text.len(), count_lines(text), tokens.len());

    bench_with_drop(
        &Input::new(&at("lex"), bytes, lines, Some(token_count)),
        Plan::auto(),
        || tokenize(black_box(text)),
    );
    bench_with_drop(
        &Input::new(&at("parse_only"), bytes, lines, Some(token_count)),
        Plan::auto(),
        || Parser::new(black_box(&tokens), black_box(text)).parse_program(),
    );
    bench_with_drop(
        &Input::new(&at("lex+parse"), bytes, lines, Some(token_count)),
        Plan::auto(),
        || lex_parse(black_box(text)),
    );
    bench_no_drop(
        &Input::new(&at("lex+parse no-drop"), bytes, lines, Some(token_count)),
        Plan::auto(),
        || lex_parse(black_box(text)),
    );
}

/// The four measurements over every compile unit: the lexer, the lexer and
/// parser, the preprocessor, and the whole front end.
fn bench_workspace(corpus: &Corpus, e: Expanded) {
    let units = e.texts.len();
    let (bytes, lines, token_count) = (e.bytes, e.lines, e.tokens);
    let lex_name = format!("erp_{units}_expanded [lex]");
    bench_with_drop(
        &Input::new(&lex_name, bytes, lines, Some(token_count)),
        Plan::slow(5),
        || {
            for text in &e.texts {
                black_box(tokenize(black_box(text)));
            }
        },
    );
    let both_name = format!("erp_{units}_expanded [lex+parse]");
    bench_with_drop(
        &Input::new(&both_name, bytes, lines, Some(token_count)),
        Plan::slow(5),
        || {
            for text in &e.texts {
                black_box(lex_parse(black_box(text)));
            }
        },
    );
    drop(e.texts);

    let pp_name = format!("erp_{units}_inmem [preprocess_only]");
    bench_with_drop(
        &Input::new(&pp_name, bytes, lines, Some(token_count)),
        Plan::slow(3),
        || {
            for root in corpus.units() {
                black_box(corpus.expand(root));
            }
        },
    );
    let full_name = format!("erp_{units}_inmem [pp+lex+parse]");
    bench_with_drop(
        &Input::new(&full_name, bytes, lines, Some(token_count)),
        Plan::slow(3),
        || {
            for root in corpus.units() {
                black_box(lex_parse(&corpus.expand(root)));
            }
        },
    );
}

fn run(inputs: &Path, corpus: &Corpus) {
    let mixed = read_input(inputs, "large_mixed.abl");
    bench_text("large_mixed_1mb", &mixed);
    let lsp = read_input(inputs, "lsp_bench_expanded.abl");
    bench_text("lsp_bench_expanded", &lsp);

    let t0 = Instant::now();
    let e = expand_all(corpus, corpus.units());
    eprintln!(
        "expanded {} units in {:.1} s",
        e.texts.len(),
        t0.elapsed().as_secs_f64()
    );
    assert_eq!(e.errors, 0, "the expanded units have parse errors");
    let units = e.texts.len();
    println!(
        "ERP expanded inventory: units={units} exp_bytes={} ({:.2} MB) exp_lines={} tokens={} parse_errors={}",
        e.bytes,
        e.bytes as f64 / 1e6,
        e.lines,
        e.tokens,
        e.errors
    );
    let largest = &e.texts[e.largest];
    println!(
        "ERP largest expanded root: {} bytes={} lines={}",
        corpus.relative(&corpus.units()[e.largest]),
        largest.len(),
        count_lines(largest)
    );
    bench_text("erp_largest_root_expanded", largest);

    bench_workspace(corpus, e);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["dump", dir] => dump(Path::new(dir)),
        ["stats", corpus] => stats(&load_corpus(Path::new(corpus))),
        ["run", inputs, corpus] => run(Path::new(inputs), &load_corpus(Path::new(corpus))),
        _ => {
            eprintln!(
                "usage: throughput-oxabl dump INPUTS_DIR | stats CORPUS | run INPUTS_DIR CORPUS"
            );
            std::process::exit(2);
        }
    }
}
