//! Lexer and parser time of one revision of oxabl, on the two ABL inputs. The
//! source is the same for every revision: only `tokenize`, `Parser::new` and
//! `parse_program` are used, which have kept their shape.
//!
//! Usage: history LABEL INPUTS_DIR
//!
//! `scripts/techniques.sh` pins the thread to one core.

use std::hint::black_box;
use std::path::Path;

use oxabl_lexer::{Token, tokenize};
use oxabl_parser::Parser;

mod report;
use report::{Plan, runs_with_drop, summarize};

#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

fn cell(label: &str, bytes: usize, runs: &[f64]) -> String {
    let (med, min, max) = summarize(runs);
    format!(
        "{label}={:>7.3}ms ({:>5.1} MB/s, {:.3}..{:.3})",
        med * 1e3,
        bytes as f64 / 1e6 / med,
        min * 1e3,
        max * 1e3
    )
}

fn bench(label: &str, input: &str, text: &str) {
    let tokens = tokenize(text);
    let program = Parser::new(&tokens, text).parse_program();
    assert!(
        program.errors.is_empty(),
        "{label}:{input} has parse errors"
    );
    // What every revision must agree on.
    println!(
        "# {label}:{input} tokens={} statements={} errors={}",
        tokens.len(),
        program.statements.len(),
        program.errors.len()
    );

    let lex = runs_with_drop(Plan::auto(), || tokenize(black_box(text)));
    let parse = runs_with_drop(Plan::auto(), || {
        Parser::new(black_box(&tokens), text).parse_program()
    });
    let both = runs_with_drop(Plan::auto(), || {
        let tokens = tokenize(black_box(text));
        Parser::new(&tokens, text).parse_program()
    });
    println!(
        "{:<22} tok_sz={:>2}B | {} | {} | {}",
        format!("{label}:{input}"),
        std::mem::size_of::<Token>(),
        cell("lex", text.len(), &lex),
        cell("parse", text.len(), &parse),
        cell("lex+parse", text.len(), &both)
    );
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(label), Some(dir)) = (args.next(), args.next()) else {
        eprintln!("usage: history LABEL INPUTS_DIR");
        std::process::exit(2);
    };
    for (input, file) in [
        ("1mb", "large_mixed.abl"),
        ("lsp", "lsp_bench_expanded.abl"),
    ] {
        let path = Path::new(&dir).join(file);
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        bench(&label, input, &text);
    }
}
