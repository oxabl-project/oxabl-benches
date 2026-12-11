//! Parse throughput of Ruff's Python parser (`parse_module`). Each call parses
//! one file in memory on the calling thread; `scripts/throughput.sh` pins that
//! thread to one core.
//!
//! Usage: throughput-ruff INPUTS_DIR

use std::hint::black_box;
use std::path::Path;

mod report;
use report::{Input, Plan, bench_both, count_lines};

#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

const RUFF: &str = concat!("ruff ", env!("RUFF_VERSION"));
const FILES: [&str; 3] = ["dataset.py", "pydantic_types.py", "test_descr.py"];

fn main() {
    let dir = std::env::args_os()
        .nth(1)
        .expect("usage: throughput-ruff INPUTS_DIR");
    for file in FILES {
        let path = Path::new(&dir).join(file);
        let source =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        ruff_python_parser::parse_module(&source).expect("the input is valid Python");

        let name = format!("{RUFF} {file}");
        let input = Input {
            name: &name,
            bytes: source.len(),
            lines: count_lines(&source),
            tokens: None,
        };
        bench_both(&input, Plan::auto(), || {
            ruff_python_parser::parse_module(black_box(&source)).unwrap()
        });
    }
}
