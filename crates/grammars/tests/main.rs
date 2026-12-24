//! The grammars parse what the tools read, and a file finds its grammar.

use tessera_grammars::Grammar;
use tree_sitter::Parser;

/// A small, valid source in each language.
fn sample(grammar: Grammar) -> &'static str {
    match grammar {
        Grammar::Rust => "pub fn place(id: u32) -> bool { seen(id) }\n",
        Grammar::TypeScript | Grammar::Tsx => "export const place = (id: number): boolean => seen(id);\n",
        Grammar::JavaScript => "export const place = (id) => seen(id);\n",
        Grammar::CSharp => "class Shop { bool Place(int id) { return Seen(id); } }\n",
        Grammar::Markdown => "# Shop\n\nAn order is kept once, see `place`.\n\n- a refund returns the money\n",
        Grammar::MarkdownInline => "an order is kept once, see `place` and *more*\n",
        Grammar::Toml => "[package]\nname = \"shop\"\nversion = \"1.0\"\n",
        Grammar::Yaml => "shop:\n  orders: [a, b]\n",
        Grammar::Json => "{\"orders\": [1, 2]}\n",
        Grammar::Sql => "select id from orders where id = 1;\n",
        Grammar::Just => "build:\n    cargo build\n",
        Grammar::Dockerfile => "FROM rust:1\nRUN cargo build\n",
        Grammar::Bash => "echo \"$HOME\" | cat\n",
        Grammar::TlaPlus => "---- MODULE shop ----\nVARIABLE x\nInit == x = 0\n====\n",
        Grammar::Quint => "module shop {\n  var x: int\n  action init = x' = 0\n}\n",
        Grammar::TypeSpec => "model Order {\n  id: string;\n}\n\n@route(\"/orders\")\nop list(): Order[];\n",
        Grammar::LikeC4 => concat!(
            "specification {\n  element service\n}\n",
            "model {\n  api = service 'API'\n}\n",
            "views {\n  view index {\n    include *\n  }\n}\n",
        ),
    }
}

#[test]
fn every_grammar_parses_its_sample_without_an_error() {
    for grammar in Grammar::ALL {
        let mut parser = Parser::new();
        parser.set_language(&grammar.language()).unwrap_or_else(|error| panic!("{grammar:?}: {error}"));
        let tree = parser.parse(sample(grammar), None).unwrap_or_else(|| panic!("{grammar:?} did not parse"));
        assert!(!tree.root_node().has_error(), "{grammar:?}: {}", tree.root_node().to_sexp());
    }
}

#[test]
fn a_file_finds_its_grammar_by_name_or_by_extension() {
    let cases = [
        ("crates/x/src/lib.rs", Some(Grammar::Rust)),
        ("api/orders.tsp", Some(Grammar::TypeSpec)),
        ("arch/system.c4", Some(Grammar::LikeC4)),
        ("arch/views.likec4", Some(Grammar::LikeC4)),
        ("specs/market.qnt", Some(Grammar::Quint)),
        ("tla/market.tla", Some(Grammar::TlaPlus)),
        ("handbook/index.md", Some(Grammar::Markdown)),
        ("Cargo.lock", Some(Grammar::Toml)),
        ("just/ci.justfile", Some(Grammar::Just)),
        ("justfile", Some(Grammar::Just)),
        ("Dockerfile", Some(Grammar::Dockerfile)),
        ("Dockerfile.dev", Some(Grammar::Dockerfile)),
        ("docker.compose/db.Dockerfile", Some(Grammar::Dockerfile)),
        ("docker.compose/db.yml", Some(Grammar::Yaml)),
        ("compose.yaml", Some(Grammar::Yaml)),
        ("web/app.tsx", Some(Grammar::Tsx)),
        ("web/app.mts", Some(Grammar::TypeScript)),
        ("web/app.ts", Some(Grammar::TypeScript)),
        ("web/app.js", Some(Grammar::JavaScript)),
        ("web/app.jsx", Some(Grammar::JavaScript)),
        ("src/App.cs", Some(Grammar::CSharp)),
        ("Cargo.toml", Some(Grammar::Toml)),
        ("data/rows.json", Some(Grammar::Json)),
        ("db/schema.sql", Some(Grammar::Sql)),
        ("scripts/run.sh", Some(Grammar::Bash)),
        ("images/app.dockerfile", Some(Grammar::Dockerfile)),
        ("no_extension_dir/file", None),
        ("image.png", None),
        ("Makefile", None),
    ];
    for (path, expected) in cases {
        assert_eq!(Grammar::of_path(path), expected, "{path}");
    }
}
