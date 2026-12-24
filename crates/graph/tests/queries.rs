use tessera_graph::{GraphError, Item, extract_file};
use tessera_manifest::Side;

use crate::support::side;

fn queried(files: &str, query: &str, give: &str) -> Side {
    Side {
        files: vec![files.to_owned()],
        query: Some(query.to_owned()),
        give: give.to_owned(),
        ..Side::default()
    }
}

fn values(items: &[Item]) -> Vec<&str> {
    items.iter().map(|item| item.value.as_str()).collect()
}

fn places(items: &[Item]) -> Vec<&str> {
    items.iter().map(|item| item.at.as_str()).collect()
}

const MARKDOWN: &str = "# Title\n\nUse `alpha` and `beta` here.\n\n## Items\n\n- one `gamma`\n- two\n\n## Rest\n\nA `delta` here.\n";

#[test]
fn query_gives_the_captures_of_each_match_with_its_line() {
    let items = extract_file("a.md", MARKDOWN, &queried("a.md", "((list_item) @i)", "$i")).expect("a query that runs");
    assert_eq!(values(&items), ["- one `gamma`", "- two"]);
    assert_eq!(places(&items), ["a.md:7", "a.md:8"]);
    assert_eq!(items[0].groups.get("i").map(String::as_str), Some("- one `gamma`\n"));
    assert_eq!(items[0].groups.get("stem").map(String::as_str), Some("a"));
}

#[test]
fn query_inline_reads_code_spans_without_their_backticks() {
    let mut rule = queried("a.md", "((code_span) @c)", "$c");
    rule.inline = Some(true);
    let items = extract_file("a.md", MARKDOWN, &rule).expect("a query that runs");
    assert_eq!(values(&items), ["alpha", "beta", "gamma", "delta"]);
}

#[test]
fn query_item_reads_only_the_section_it_names() {
    let mut rule = queried("a.md", "((code_span) @c)", "$c");
    rule.inline = Some(true);
    rule.item = Some("Items".to_owned());
    let items = extract_file("a.md", MARKDOWN, &rule).expect("a query that runs");
    assert_eq!(values(&items), ["gamma"]);
    rule.item = Some("Nowhere".to_owned());
    assert_eq!(extract_file("a.md", MARKDOWN, &rule).expect("a query that runs").len(), 0);
}

#[test]
fn query_take_reads_the_captured_text_with_a_regex() {
    let mut rule = queried("a.md", "((list_item) @i)", "$stem-$name");
    rule.within = Some("i".to_owned());
    rule.take = Some("(?<name>[a-z]+)".to_owned());
    let items = extract_file("a.md", MARKDOWN, &rule).expect("a query that runs");
    assert_eq!(values(&items), ["a-one", "a-gamma", "a-two"]);
    assert_eq!(places(&items), ["a.md:7", "a.md:7", "a.md:8"]);
    assert_eq!(items[1].groups.get("i").map(String::as_str), Some("- one `gamma`\n"));
}

#[test]
fn query_take_without_a_capture_to_read_is_an_error() {
    let mut rule = queried("a.md", "((list_item) @i)", "$i");
    rule.take = Some("x".to_owned());
    let error = extract_file("a.md", MARKDOWN, &rule).expect_err("a take with no in");
    assert!(matches!(&error, GraphError::TakeNeedsIn(path) if path == "a.md"));
    rule.within = Some("other".to_owned());
    extract_file("a.md", MARKDOWN, &rule).expect_err("an in that names no capture");
}

#[test]
fn query_take_with_a_regex_that_is_not_valid_is_an_error() {
    let mut rule = queried("a.md", "((list_item) @i)", "$i");
    rule.within = Some("i".to_owned());
    rule.take = Some("(".to_owned());
    let error = extract_file("a.md", MARKDOWN, &rule).expect_err("a regex that is not valid");
    assert!(matches!(error, GraphError::Regex { .. }));
}

#[test]
fn query_reads_a_rust_file_by_its_grammar() {
    let text = "fn alpha() {}\n\nstruct Beta;\n\nfn gamma() {}\n";
    let items = extract_file("lib.rs", text, &queried("lib.rs", "(function_item name: (identifier) @n)", "$n")).expect("a query that runs");
    assert_eq!(values(&items), ["alpha", "gamma"]);
    assert_eq!(places(&items), ["lib.rs:1", "lib.rs:5"]);
}

#[test]
fn query_item_reads_only_the_declaration_it_names() {
    let text = "fn alpha() { beta(); }\n\nfn gamma() { delta(); }\n";
    let mut rule = queried("lib.rs", "(call_expression function: (identifier) @n)", "$n");
    rule.item = Some("gamma".to_owned());
    let items = extract_file("lib.rs", text, &rule).expect("a query that runs");
    assert_eq!(values(&items), ["delta"]);
}

#[test]
fn query_without_a_grammar_for_the_file_is_an_error() {
    let error = extract_file("a.txt", "x", &queried("a.txt", "((x) @x)", "$x")).expect_err("a query of plain text");
    assert!(matches!(&error, GraphError::NoGrammar { path, what } if path == "a.txt" && what == "query"));
    let mut rule = queried("a.txt", "((x) @x)", "$x");
    rule.item = Some("x".to_owned());
    let error = extract_file("a.txt", "x", &rule).expect_err("an item of plain text");
    assert!(matches!(&error, GraphError::NoGrammar { what, .. } if what == "item: x"));
}

#[test]
fn query_the_grammar_rejects_is_an_error() {
    let error = extract_file("a.md", MARKDOWN, &queried("a.md", "((no_such_node) @x)", "$x")).expect_err("a query that is not valid");
    assert!(matches!(error, GraphError::Item(_)));
}

#[test]
fn query_inline_on_a_file_that_is_not_markdown_is_an_error() {
    let mut rule = queried("lib.rs", "((identifier) @n)", "$n");
    rule.inline = Some(true);
    let error = extract_file("lib.rs", "fn a() {}", &rule).expect_err("an inline layer of source code");
    assert!(matches!(error, GraphError::Item(_)));
}

#[test]
fn query_ignores_the_side_regexes_that_only_read_whole_files() {
    let rule = side("a.md", "x", "$i");
    assert_eq!(extract_file("a.md", MARKDOWN, &rule).expect("a side that reads").len(), 0);
}

#[test]
fn query_take_with_a_regex_that_runs_away_is_an_error() {
    let text = format!("- {}b\n", "a".repeat(40));
    let mut rule = queried("a.md", "((list_item) @i)", "$i");
    rule.within = Some("i".to_owned());
    rule.take = Some(r"(a+)+\1c".to_owned());
    let error = extract_file("a.md", &text, &rule).expect_err("a regex that runs away");
    assert!(matches!(error, GraphError::Regex { message, .. } if message.contains("backtracking")));
}
