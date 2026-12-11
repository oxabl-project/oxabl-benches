//! The techniques behind oxabl's speed, each measured against the plain way of
//! doing the same work, on the data of oxabl's own bench inputs. Each pair of
//! implementations is checked to give the same result before it is timed.
//!
//! 1. the generated keyword `match` against hash maps,
//! 2. `memchr` scans of the preprocessor against byte loops,
//! 3. case-folded integer name ids against `HashMap<String, _>`.
//!
//! Usage: techniques INPUTS_DIR    (large_mixed.abl and lsp_bench_expanded.abl)
//!
//! `scripts/techniques.sh` pins the thread to one core.

use std::collections::HashMap;
use std::hint::black_box;
use std::path::Path;

use oxabl_ast::{FoldedNameId, FoldedNames, NameId, NameInterner, NamePool};
use oxabl_common::FileId;
use oxabl_lexer::{Kind, tokenize};
use oxabl_parser::Parser;
use oxabl_preprocessor::Preprocessor;
use oxabl_schema::Schema;
use oxabl_semantic::{AnalysisContext, declare_pass, resolve_pass};
use oxabl_workspace::InMemoryFileSystem;
use rustc_hash::FxHashMap;

mod report;
use report::{Plan, runs_with_drop, summarize};

#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

/// oxabl's generated keyword matcher, the file itself.
#[allow(dead_code, clippy::all)]
mod gen_kind {
    include!(concat!(env!("OUT_DIR"), "/kind.rs"));
}

/// oxabl's preprocessor scanners, the file itself.
#[allow(dead_code, clippy::all)]
mod scan {
    include!(concat!(env!("OUT_DIR"), "/scan.rs"));
}

struct Time {
    med: f64,
    min: f64,
    max: f64,
}

impl Time {
    fn ms(&self) -> String {
        format!(
            "{:.4} ms (min {:.4}, max {:.4})",
            self.med * 1e3,
            self.min * 1e3,
            self.max * 1e3
        )
    }
}

fn time<T>(f: impl FnMut() -> T) -> Time {
    let (med, min, max) = summarize(&runs_with_drop(Plan::auto(), f));
    Time { med, min, max }
}

fn read(dir: &Path, name: &str) -> String {
    std::fs::read_to_string(dir.join(name))
        .unwrap_or_else(|e| panic!("{name}: {e}; run `throughput-oxabl dump` first"))
}

/// The part of the slower side's time that the saving is: `delta` against the
/// time of the stage with the technique, plus `delta`.
fn share(delta: f64, stage: f64) -> String {
    format!("{:.1}%", 100.0 * delta / (stage + delta))
}

// ---- 1. keyword match -------------------------------------------------------

/// The keyword spellings of the generated matcher (abbreviations included), read
/// from the arms of `match_keyword`, each with the kind the matcher gives it.
fn keyword_table() -> Vec<(String, gen_kind::Kind)> {
    let text = include_str!(concat!(env!("OUT_DIR"), "/kind.rs"));
    let start = text
        .find("pub fn match_keyword")
        .expect("match_keyword in kind.rs");
    let mut table = Vec::new();
    for line in text[start..].lines() {
        let Some(rest) = line.trim().strip_prefix("b\"") else {
            continue;
        };
        let Some((spelling, _)) = rest.split_once("\" => Some(Kind::") else {
            continue;
        };
        assert!(!spelling.contains('\\'), "an escaped keyword: {spelling}");
        let kind = gen_kind::match_keyword(spelling)
            .unwrap_or_else(|| panic!("match_keyword({spelling}) is None"));
        table.push((spelling.to_string(), kind));
    }
    table
}

/// ASCII lower case of `word` in a stack buffer; `None` for what the matcher
/// refuses (empty, or longer than its buffer).
fn lower_in<'a>(word: &str, buf: &'a mut [u8; 64]) -> Option<&'a str> {
    if word.is_empty() || word.len() > buf.len() {
        return None;
    }
    for (slot, &b) in buf.iter_mut().zip(word.as_bytes()) {
        *slot = b.to_ascii_lowercase();
    }
    // SAFETY: ASCII lower-casing keeps valid UTF-8 valid.
    Some(unsafe { std::str::from_utf8_unchecked(&buf[..word.len()]) })
}

fn technique_keywords(source: &str, lex_ms: f64, lex_parse_ms: f64) {
    let tokens = tokenize(source);
    let words: Vec<&str> = tokens
        .iter()
        .map(|t| &source[t.start as usize..t.end as usize])
        .filter(|w| {
            w.as_bytes()
                .first()
                .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        })
        .collect();
    let table = keyword_table();
    let by_string: HashMap<String, gen_kind::Kind> = table.iter().cloned().collect();
    let by_str: HashMap<&str, gen_kind::Kind> =
        table.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let by_fx: FxHashMap<&str, gen_kind::Kind> =
        table.iter().map(|(k, v)| (k.as_str(), *v)).collect();

    let generated = |w: &str| gen_kind::match_keyword(w);
    let alloc = |w: &str| by_string.get(&w.to_ascii_lowercase()).copied();
    let stack = |w: &str| lower_in(w, &mut [0; 64]).and_then(|l| by_str.get(l).copied());
    let fx = |w: &str| lower_in(w, &mut [0; 64]).and_then(|l| by_fx.get(l).copied());

    let mut matched = 0;
    for w in &words {
        let want = generated(w);
        assert_eq!(want, alloc(w), "HashMap<String> differs on {w}");
        assert_eq!(want, stack(w), "HashMap<&str> differs on {w}");
        assert_eq!(want, fx(w), "FxHashMap<&str> differs on {w}");
        matched += usize::from(want.is_some());
    }

    println!("\n=== TECHNIQUE 1: generated match_keyword vs hash maps ===");
    println!(
        "keyword table entries: {}, word tokens in large_mixed: {}",
        table.len(),
        words.len()
    );
    println!(
        "matched keywords: {matched} / {} ({:.1}%); every implementation gives the same result on every word",
        words.len(),
        100.0 * matched as f64 / words.len() as f64
    );
    let run = |f: &dyn Fn(&str) -> Option<gen_kind::Kind>| {
        time(|| words.iter().filter(|w| f(black_box(w)).is_some()).count())
    };
    let base = run(&generated);
    println!("generated match_keyword   : {}", base.ms());
    for (name, f) in [
        (
            "HashMap<String> (alloc)",
            &alloc as &dyn Fn(&str) -> Option<gen_kind::Kind>,
        ),
        ("HashMap<&str> (stack buf)", &stack),
        ("FxHashMap<&str> (stack)", &fx),
    ] {
        let t = run(f);
        let delta = (t.med - base.med) * 1e3;
        println!(
            "{name:<26}: {} | speedup {:.2}x | delta {delta:.4} ms ({} of lex, {} of lex+parse)",
            t.ms(),
            t.med / base.med,
            share(delta, lex_ms),
            share(delta, lex_parse_ms)
        );
    }
}

// ---- 2. memchr scans --------------------------------------------------------

/// The byte loops that the `memchr` scanners replaced.
mod byte_loops {
    pub fn plain_stop(bytes: &[u8], mut i: usize) -> usize {
        while i < bytes.len() && !matches!(bytes[i], b'&' | b'{' | b'/' | b'\'' | b'"') {
            i += 1;
        }
        i
    }

    pub fn string_trigger(bytes: &[u8], mut i: usize, quote: u8, emitting: bool) -> usize {
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'~' || b == quote || (emitting && b == b'{') {
                break;
            }
            i += 1;
        }
        i
    }

    pub fn line_end(bytes: &[u8], mut i: usize) -> usize {
        while i < bytes.len() && bytes[i] != b'\n' {
            i += 1;
        }
        i
    }

    pub fn comment_body(bytes: &[u8], mut i: usize, mut depth: u32) -> (usize, u32) {
        while i < bytes.len() && depth > 0 {
            if i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                depth -= 1;
                i += 2;
            } else if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                depth += 1;
                i += 2;
            } else {
                i += 1;
            }
        }
        (i, depth)
    }
}

/// The scan functions of one implementation.
struct Scanners {
    plain_stop: fn(&[u8], usize, &mut Option<usize>) -> usize,
    string_trigger: fn(&[u8], usize, u8, bool) -> usize,
    line_end: fn(&[u8], usize) -> usize,
    comment_body: fn(&[u8], usize, u32) -> (usize, u32),
}

const MEMCHR: Scanners = Scanners {
    plain_stop: scan::next_plain_stop,
    string_trigger: scan::next_string_trigger,
    line_end: scan::skip_line,
    comment_body: scan::skip_comment_body,
};

const BYTE_LOOPS: Scanners = Scanners {
    plain_stop: |bytes, from, _| byte_loops::plain_stop(bytes, from),
    string_trigger: byte_loops::string_trigger,
    line_end: byte_loops::line_end,
    comment_body: byte_loops::comment_body,
};

/// Walk `bytes` the way the preprocessor's body scan does: jump to the next
/// byte it acts on, then skip the comment, line comment or string it starts.
/// Returns the number of stops and a checksum of their positions.
fn walk(bytes: &[u8], s: &Scanners) -> (usize, usize) {
    let (mut i, mut stops, mut sum) = (0, 0usize, 0usize);
    let mut next_quote = None;
    while i < bytes.len() {
        i = (s.plain_stop)(bytes, i, &mut next_quote);
        if i >= bytes.len() {
            break;
        }
        stops += 1;
        sum = sum.wrapping_mul(31).wrapping_add(i);
        match (bytes[i], bytes.get(i + 1)) {
            (b'/', Some(b'*')) => i = (s.comment_body)(bytes, i + 2, 1).0,
            (b'/', Some(b'/')) => i = (s.line_end)(bytes, i + 2),
            (quote @ (b'\'' | b'"'), _) => {
                i += 1;
                while i < bytes.len() {
                    i = (s.string_trigger)(bytes, i, quote, true);
                    match bytes.get(i) {
                        Some(b'~') => i += 2,
                        Some(b'{') => i += 1,
                        Some(_) => {
                            i += 1;
                            break;
                        }
                        None => break,
                    }
                }
            }
            _ => i += 1,
        }
    }
    (stops, sum)
}

fn technique_scan(source: &str, preprocess_ms: f64, whole_ms: f64) {
    let bytes = source.as_bytes();
    let (stops, sum) = walk(bytes, &MEMCHR);
    assert_eq!(
        (stops, sum),
        walk(bytes, &BYTE_LOOPS),
        "the scanners stop at different places"
    );

    println!("\n=== TECHNIQUE 2: memchr trigger scan vs byte-by-byte loop ===");
    println!("large_mixed scan stops: {stops}; both implementations stop at the same positions");
    let fast = time(|| walk(black_box(bytes), &MEMCHR));
    let slow = time(|| walk(black_box(bytes), &BYTE_LOOPS));
    let mb_s = |t: &Time| bytes.len() as f64 / 1e6 / t.med;
    let delta = (slow.med - fast.med) * 1e3;
    println!("memchr scan      : {} ({:.1} MB/s)", fast.ms(), mb_s(&fast));
    println!(
        "byte-by-byte loop: {} ({:.1} MB/s) | speedup {:.2}x | delta {delta:.4} ms ({} of preprocess, {} of pp+lex+parse)",
        slow.ms(),
        mb_s(&slow),
        slow.med / fast.med,
        share(delta, preprocess_ms),
        share(delta, whole_ms)
    );
}

// ---- 3. case-folded name ids ------------------------------------------------

/// One pass declares each name (the first occurrence wins), three passes look
/// every name up. The sum of what the lookups find is the answer to compare.
fn symbols_by_string(idents: &[&str]) -> u64 {
    let mut table: HashMap<String, u32> = HashMap::new();
    for (i, text) in idents.iter().enumerate() {
        table.entry(text.to_ascii_lowercase()).or_insert(i as u32);
    }
    let mut acc = 0u64;
    for _ in 0..3 {
        for text in idents {
            if let Some(&v) = table.get(&text.to_ascii_lowercase()) {
                acc = acc.wrapping_add(u64::from(v));
            }
        }
    }
    acc
}

/// The same passes with names folded once into integer ids.
fn symbols_by_id(ids: &[NameId], pool: &NamePool) -> u64 {
    let mut names = FoldedNames::new();
    let mut table: FxHashMap<FoldedNameId, u32> = FxHashMap::default();
    for (i, &id) in ids.iter().enumerate() {
        table
            .entry(names.intern_pool_name(pool, id))
            .or_insert(i as u32);
    }
    let mut acc = 0u64;
    for _ in 0..3 {
        for &id in ids {
            if let Some(&v) = table.get(&names.intern_pool_name(pool, id)) {
                acc = acc.wrapping_add(u64::from(v));
            }
        }
    }
    acc
}

/// Time of the declare and resolve passes over `source`, the work that the
/// symbol table of technique 3 belongs to.
fn time_semantic_passes(source: &str, tokens: &[oxabl_lexer::Token]) -> Time {
    let parsed = Parser::new(tokens, source).parse_program();
    let schema = Schema::empty();
    let ctx = AnalysisContext::new(FileId::new(1), source, &schema, &parsed.pools);
    let program = parsed.statements;
    time(|| {
        let (tree, mut symbols, _d, rev) = declare_pass(program, &ctx);
        let resolved = resolve_pass(program, &ctx, &tree, &mut symbols, rev);
        (tree, symbols, resolved)
    })
}

fn technique_names(source: &str, lex_parse_ms: f64) {
    let tokens = tokenize(source);
    let idents: Vec<&str> = tokens
        .iter()
        .filter(|t| t.kind == Kind::Identifier)
        .map(|t| &source[t.start as usize..t.end as usize])
        .collect();
    let mut interner = NameInterner::new();
    let ids: Vec<NameId> = idents.iter().map(|text| interner.intern(text)).collect();
    let pool = interner.finish();
    let mut folded_spellings: Vec<String> = idents.iter().map(|s| s.to_ascii_lowercase()).collect();
    folded_spellings.sort();
    folded_spellings.dedup();

    let by_string = || symbols_by_string(&idents);
    let by_id = || symbols_by_id(&ids, &pool);
    assert_eq!(
        by_string(),
        by_id(),
        "the two symbol tables answer differently"
    );

    println!("\n=== TECHNIQUE 3: folded name ids vs HashMap<String> symbol table ===");
    println!(
        "lsp_bench_expanded identifier occurrences: {}, distinct spellings: {} ({} case-folded); both tables give the same answers",
        idents.len(),
        pool.len(),
        folded_spellings.len()
    );
    let passes = time_semantic_passes(source, &tokens);
    println!("lsp_bench declare+resolve : {}", passes.ms());
    let fast = time(by_id);
    let slow = time(by_string);
    let delta = (slow.med - fast.med) * 1e3;
    println!("FoldedNameId + FxHashMap  : {}", fast.ms());
    println!(
        "HashMap<String> lowercase : {} | speedup {:.2}x | delta {delta:.4} ms ({} of declare+resolve, {} of lex+parse)",
        slow.ms(),
        slow.med / fast.med,
        share(delta, passes.med * 1e3),
        share(delta, lex_parse_ms)
    );
}

fn main() {
    let dir = std::env::args_os()
        .nth(1)
        .expect("usage: techniques INPUTS_DIR");
    let dir = Path::new(&dir);
    let large = read(dir, "large_mixed.abl");
    let lsp = read(dir, "lsp_bench_expanded.abl");

    println!(
        "=== BASELINES (large_mixed = {} bytes, lsp_bench_expanded = {} bytes) ===",
        large.len(),
        lsp.len()
    );
    let lex = time(|| tokenize(black_box(&large)));
    let lex_parse = time(|| {
        let tokens = tokenize(black_box(&large));
        Parser::new(&tokens, &large).parse_program()
    });
    let fs = InMemoryFileSystem::new();
    let preprocess = time(|| {
        let preprocessor = Preprocessor::new(&fs, &[]);
        preprocessor
            .process(FileId::new(1), black_box(&large))
            .expect("preprocess")
            .to_text()
    });
    let lsp_lex_parse = time(|| {
        let tokens = tokenize(black_box(&lsp));
        Parser::new(&tokens, &lsp).parse_program()
    });
    println!("large_mixed lex       : {}", lex.ms());
    println!("large_mixed lex+parse : {}", lex_parse.ms());
    println!("large_mixed preprocess: {}", preprocess.ms());
    println!("lsp_bench lex+parse   : {}", lsp_lex_parse.ms());

    technique_keywords(&large, lex.med * 1e3, lex_parse.med * 1e3);
    technique_scan(
        &large,
        preprocess.med * 1e3,
        (preprocess.med + lex_parse.med) * 1e3,
    );
    technique_names(&lsp, lsp_lex_parse.med * 1e3);
}
