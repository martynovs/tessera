//! What a tree-sitter query captures in a file.

use tessera_cite::{Captured, ItemError, Region, query_in, release_trees};

fn run(path: &str, source: &str, query: &str) -> Vec<Captured> {
    query_in(path, source, query, None, false)
        .expect("a valid query")
        .expect("a file with a grammar")
}

fn capture<'a>(found: &'a Captured, name: &str) -> &'a str {
    found.captures.get(name).map(String::as_str).expect("the capture is there")
}

#[test]
fn query_in_captures_each_match_by_name_with_where_it_starts() {
    let source = "fn one() {}\nfn two() {}\n";
    let found = run("a.rs", source, "(function_item name: (identifier) @name) @item");
    assert_eq!(found.len(), 2);
    assert_eq!(capture(&found[0], "name"), "one");
    assert_eq!(capture(&found[0], "item"), "fn one() {}");
    assert_eq!(found[0].at, 0);
    assert_eq!(capture(&found[1], "name"), "two");
    assert_eq!(found[1].at, source.find("fn two").expect("second function"));
}

#[test]
fn query_in_a_file_no_grammar_reads_is_none() {
    assert!(query_in("a.png", "", "(x)", None, false).expect("no error").is_none());
}

#[test]
fn query_in_strips_the_quotes_of_a_string() {
    let found = run("a.json", "{\"key\": \"value\"}", "(pair value: (string) @value)");
    assert_eq!(capture(&found[0], "value"), "value");
    let single = run("a.js", "const a = 'one';\n", "(string) @text");
    assert_eq!(capture(&single[0], "text"), "one");
}

#[test]
fn query_in_keeps_the_text_of_a_string_that_is_not_quoted_alike() {
    let found = run("a.toml", "a = \"\"\"multi\"\"\"\n", "(string) @text");
    assert_eq!(found.len(), 1);
    assert_eq!(capture(&found[0], "text"), "\"\"multi\"\"");
}

#[test]
fn query_in_keeps_the_whole_text_of_any_other_node() {
    let found = run("a.json", "{\"n\": 12}", "(number) @n");
    assert_eq!(capture(&found[0], "n"), "12");
}

#[test]
fn query_in_markdown_blocks_captures_headings() {
    let found = run("a.md", "# Shop\n\ntext\n", "(atx_heading (inline) @words)");
    assert_eq!(found.len(), 1);
    assert_eq!(capture(&found[0], "words"), "Shop");
}

#[test]
fn query_in_the_inline_layer_captures_code_spans_without_their_ticks() {
    let source = "An order is kept, see `place` and `` a`b ``.\n\nAnd `second`.\n";
    let found = query_in("a.md", source, "(code_span) @code", None, true)
        .expect("a valid query")
        .expect("markdown");
    let codes: Vec<&str> = found.iter().map(|one| capture(one, "code")).collect();
    assert_eq!(codes, vec!["place", "a`b", "second"]);
}

#[test]
fn query_in_the_inline_layer_does_not_pair_ticks_across_paragraphs() {
    let found = query_in("a.md", "A lone ` tick\n\nanother ` tick\n", "(code_span) @code", None, true)
        .expect("a valid query")
        .expect("markdown");
    assert_eq!(found.len(), 0);
}

#[test]
fn query_in_the_inline_layer_reads_table_cells() {
    let source = "| name | what |\n| --- | --- |\n| `place` | an order |\n";
    let found = query_in("a.md", source, "(code_span) @code", None, true)
        .expect("a valid query")
        .expect("markdown");
    assert_eq!(found.len(), 1);
    assert_eq!(capture(&found[0], "code"), "place");
}

#[test]
fn query_in_the_inline_layer_stays_within_a_region() {
    let source = "First `one`.\n\nSecond `two`.\n\nThird `three`.\n";
    let start = source.find("Second").expect("second paragraph");
    let region = Region {
        start,
        end: source.find("Third").expect("third paragraph"),
    };
    let found = query_in("a.md", source, "(code_span) @code", Some(region), true)
        .expect("a valid query")
        .expect("markdown");
    assert_eq!(found.len(), 1);
    assert_eq!(capture(&found[0], "code"), "two");
}

#[test]
fn query_in_a_region_finds_only_what_it_contains() {
    let source = "fn one() {}\nfn two() {}\n";
    let region = Region {
        start: source.find("fn two").expect("second function"),
        end: source.len(),
    };
    let found = query_in("a.rs", source, "(function_item name: (identifier) @name)", Some(region), false)
        .expect("a valid query")
        .expect("rust");
    assert_eq!(found.len(), 1);
    assert_eq!(capture(&found[0], "name"), "two");
}

#[test]
fn query_in_the_inline_layer_of_a_file_that_is_not_markdown_is_an_error() {
    let error = query_in("a.rs", "fn a() {}", "(x)", None, true).expect_err("only Markdown has an inline layer");
    assert!(matches!(error, ItemError::NoInlineLayer(path) if path == "a.rs"));
}

#[test]
fn query_in_a_query_the_grammar_rejects_is_an_error() {
    let error = query_in("a.rs", "fn a() {}", "(no_such_node) @x", None, false).expect_err("the grammar rejects it");
    assert!(matches!(&error, ItemError::Query(path, _) if path == "a.rs"), "{error}");
    assert!(error.to_string().starts_with("a.rs: the grammar rejects the query"), "{error}");
}

#[test]
fn query_in_filters_matches_by_a_regex_predicate() {
    let source = "fn get_one() {}\nfn set_one() {}\nfn get_two() {}\n";
    let found = run("a.rs", source, "((identifier) @name (#match? @name \"^get_\"))");
    let names: Vec<&str> = found.iter().map(|one| capture(one, "name")).collect();
    assert_eq!(names, vec!["get_one", "get_two"]);
    let rest = run("a.rs", source, "(function_item name: (identifier) @name (#not-match? @name \"^get_\"))");
    assert_eq!(rest.len(), 1);
    assert_eq!(capture(&rest[0], "name"), "set_one");
}

#[test]
fn query_in_a_regex_predicate_reads_look_around_and_javascript_any_character() {
    let source = "fn alpha() {}\nfn beta() {}\n";
    let ahead = run("a.rs", source, "((identifier) @name (#match? @name \"^(?!beta).*$\"))");
    assert_eq!(ahead.len(), 1);
    assert_eq!(capture(&ahead[0], "name"), "alpha");
    let any = run("a.rs", source, "((source_file) @all (#match? @all \"alpha[^]*beta\"))");
    assert_eq!(any.len(), 1);
}

#[test]
fn query_in_a_regex_predicate_that_does_not_compile_is_an_error() {
    let error = query_in("a.rs", "fn a() {}", "((identifier) @name (#match? @name \"(\"))", None, false).expect_err("an invalid regex");
    assert!(matches!(&error, ItemError::Query(_, reason) if reason.contains("invalid regex")), "{error}");
}

#[test]
fn query_in_other_predicates_are_left_to_tree_sitter() {
    let found = run("a.rs", "fn one() {}\nfn two() {}\n", "((identifier) @name (#eq? @name \"two\"))");
    assert_eq!(found.len(), 1);
    assert_eq!(capture(&found[0], "name"), "two");
}

#[test]
fn query_in_a_query_asked_again_gives_the_same_matches_while_the_trees_are_kept_or_released() {
    let source = "fn one() {}\n";
    let first = run("a.rs", source, "(identifier) @name");
    let again = run("a.rs", source, "(identifier) @name");
    release_trees();
    let after = run("a.rs", source, "(identifier) @name");
    assert_eq!(first.len(), 1);
    assert_eq!(again.len(), 1);
    assert_eq!(after.len(), 1);
    assert_eq!(capture(&after[0], "name"), "one");
}

#[test]
fn query_in_many_files_keeps_giving_each_its_own_matches() {
    for index in 0..24 {
        let source = format!("fn item_{index}() {{}}\n");
        let found = run("a.rs", &source, "(identifier) @name");
        assert_eq!(capture(&found[0], "name"), format!("item_{index}"));
    }
}

#[test]
fn query_in_reads_a_format_with_no_items() {
    let found = run("a.yaml", "key: value\n# note\n", "(comment) @note");
    assert_eq!(capture(&found[0], "note"), "# note");
}

#[test]
fn query_in_a_predicate_of_another_kind_does_not_filter() {
    let found = run("a.rs", "fn one() {}\n", "((identifier) @name (#custom? @name \"x\"))");
    assert_eq!(found.len(), 1);
}

#[test]
fn query_in_a_regex_predicate_with_no_string_to_match_does_not_filter() {
    let found = run("a.rs", "fn one() {}\n", "((identifier) @name (#match? @name @name))");
    assert_eq!(found.len(), 1);
}
