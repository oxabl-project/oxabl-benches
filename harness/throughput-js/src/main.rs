//! Parse throughput of the JavaScript and TypeScript parsers: oxc, swc,
//! swc-next and tree-sitter (JavaScript grammar). Each call parses one file in
//! memory, on the calling thread; `scripts/throughput.sh` pins that thread to
//! one core.
//!
//! Usage: throughput-js INPUTS_DIR

use std::hint::black_box;
use std::path::Path;

mod report;
use report::{Input, Plan, bench_both, count_lines};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

const OXC: &str = concat!("oxc ", env!("OXC_VERSION"));
const SWC: &str = concat!("swc ", env!("SWC_VERSION"));
const SWC_NEXT: &str = concat!("swc-next ", env!("SWC_NEXT_VERSION"));
const TREE_SITTER: &str = concat!("tree-sitter-js ", env!("TREE_SITTER_JS_VERSION"));

/// The files and the parsers that run on them. Tree-sitter has only the
/// JavaScript grammar here, so it runs on the two `.js` files.
const FILES: [(&str, bool); 4] = [
    ("typescript.js", true),
    ("checker.ts", false),
    ("cal.com.tsx", false),
    ("three.module.js", true),
];

fn oxc_parse(path: &Path, source: &str) -> oxc::allocator::Allocator {
    use oxc::{allocator::Allocator, parser::Parser, span::SourceType};
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(path).unwrap();
    let ret = Parser::new(&allocator, source, source_type).parse();
    assert!(
        ret.diagnostics.is_empty(),
        "oxc errors on {}",
        path.display()
    );
    allocator
}

fn swc_parse(path: &Path, source: &str) -> swc_ecma_ast::Module {
    use swc_common::BytePos;
    use swc_ecma_parser::{EsSyntax, Parser, StringInput, Syntax, TsSyntax};
    let syntax = match path.extension().unwrap().to_str().unwrap() {
        "js" => Syntax::Es(EsSyntax::default()),
        "ts" => Syntax::Typescript(TsSyntax::default()),
        "tsx" => Syntax::Typescript(TsSyntax {
            tsx: true,
            ..TsSyntax::default()
        }),
        other => panic!("no swc syntax for .{other}"),
    };
    let input = StringInput::new(source, BytePos(0), BytePos(source.len() as u32));
    Parser::new(syntax, input, None).parse_module().unwrap()
}

fn swc_next_parse(path: &Path, source: &str) -> swc_next_allocator::Allocator {
    use swc_next_ecma_parser::{Lang, NoTokenParserConfig, Options, Parser};
    let allocator = swc_next_allocator::Allocator::new();
    let lang = match path.extension().unwrap().to_str().unwrap() {
        "js" => Lang::Js,
        "ts" => Lang::Ts,
        "tsx" => Lang::Tsx,
        other => panic!("no swc-next language for .{other}"),
    };
    let result = Parser::init(
        &allocator,
        source,
        Options {
            lang,
            ..Options::default()
        },
        NoTokenParserConfig,
    )
    .parse();
    assert!(
        result.diagnostics.is_empty(),
        "swc-next errors on {}",
        path.display()
    );
    allocator
}

fn tree_sitter_parse(parser: &mut tree_sitter::Parser, source: &str) -> tree_sitter::Tree {
    let tree = parser.parse(source, None).expect("tree-sitter parse");
    assert!(
        !tree.root_node().has_error(),
        "tree-sitter reported a syntax error"
    );
    tree
}

fn main() {
    let dir = std::env::args_os()
        .nth(1)
        .expect("usage: throughput-js INPUTS_DIR");
    let dir = Path::new(&dir);

    let mut ts_parser = tree_sitter::Parser::new();
    ts_parser
        .set_language(&tree_sitter_javascript::LANGUAGE.into())
        .expect("load the JavaScript grammar");

    for (file, has_tree_sitter) in FILES {
        let path = dir.join(file);
        let source =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let (bytes, lines) = (source.len(), count_lines(&source));
        let name_path = Path::new(file);
        let input = |tool: &str| format!("{tool} {file}");

        let name = input(OXC);
        bench_both(
            &Input {
                name: &name,
                bytes,
                lines,
                tokens: None,
            },
            Plan::auto(),
            || oxc_parse(black_box(name_path), black_box(&source)),
        );
        let name = input(SWC);
        bench_both(
            &Input {
                name: &name,
                bytes,
                lines,
                tokens: None,
            },
            Plan::auto(),
            || swc_parse(black_box(name_path), black_box(&source)),
        );
        let name = input(SWC_NEXT);
        bench_both(
            &Input {
                name: &name,
                bytes,
                lines,
                tokens: None,
            },
            Plan::auto(),
            || swc_next_parse(black_box(name_path), black_box(&source)),
        );
        if has_tree_sitter {
            let name = input(TREE_SITTER);
            bench_both(
                &Input {
                    name: &name,
                    bytes,
                    lines,
                    tokens: None,
                },
                Plan::auto(),
                || tree_sitter_parse(&mut ts_parser, black_box(&source)),
            );
        }
    }
}
