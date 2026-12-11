//! Copy the two source files of oxabl that the benchmarks run verbatim: the
//! generated keyword matcher and the preprocessor's byte scanners. The scanners'
//! file starts with `//!` lines, which cannot sit inside an `include!`d module,
//! so they are dropped.

use std::path::PathBuf;

fn main() {
    let oxabl = PathBuf::from(
        std::env::var("OXABL_BENCH_SRC").expect("OXABL_BENCH_SRC is the oxabl checkout"),
    );
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    for (from, to) in [
        ("crates/oxabl_lexer/src/kind.rs", "kind.rs"),
        ("crates/oxabl_preprocessor/src/scan.rs", "scan.rs"),
    ] {
        let path = oxabl.join(from);
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let kept: Vec<&str> = text
            .lines()
            .filter(|line| !line.starts_with("//!"))
            .collect();
        std::fs::write(out.join(to), kept.join("\n")).unwrap();
        println!("cargo:rerun-if-changed={}", path.display());
    }
    println!("cargo:rerun-if-env-changed=OXABL_BENCH_SRC");
}
