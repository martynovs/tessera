use tessera_corpus::MemorySource;
use tessera_graph::{GraphError, Item, extract, extract_file, extract_file_as};
use tessera_manifest::Side;

use crate::support::side;

/// A regex that backtracks past the limit of the engine on the text of `runaway`.
const RUNAWAY: &str = r"(a+)+\1c";

fn runaway() -> String {
    format!("{}b", "a".repeat(40))
}

fn values(items: &[Item]) -> Vec<&str> {
    items.iter().map(|item| item.value.as_str()).collect()
}

fn places(items: &[Item]) -> Vec<&str> {
    items.iter().map(|item| item.at.as_str()).collect()
}

fn read(path: &str, text: &str, side: &Side) -> Vec<Item> {
    extract_file(path, text, side).expect("a side that reads")
}

#[test]
fn extract_file_take_reads_each_match_with_its_line() {
    let items = read("a.txt", "alpha\nbeta gamma\n", &side("a.txt", "(?<w>[a-z]+)", "$w"));
    assert_eq!(values(&items), ["alpha", "beta", "gamma"]);
    assert_eq!(places(&items), ["a.txt:1", "a.txt:2", "a.txt:2"]);
    assert_eq!(items[1].groups.get("w").map(String::as_str), Some("beta"));
}

#[test]
fn extract_file_without_take_reads_nothing() {
    let items = read(
        "a.txt",
        "alpha",
        &Side {
            files: vec!["a.txt".to_owned()],
            give: "$w".to_owned(),
            ..Side::default()
        },
    );
    assert_eq!(items.len(), 0);
}

#[test]
fn extract_file_give_upper_cases_a_capitalised_name() {
    let items = read("a.txt", "alpha beta", &side("a.txt", "(?<w>[a-z]+)", "$W"));
    assert_eq!(values(&items), ["ALPHA", "BETA"]);
}

#[test]
fn extract_file_give_converts_capture_case_in_a_template() {
    let give = "${word:snake}/${word:camel}/${word:pascal}/${word:kebab}/${word:unknown}";
    let items = read("a.txt", "MarketMaker", &side("a.txt", "(?<word>[A-Za-z]+)", give));
    assert_eq!(values(&items), ["market_maker/marketMaker/MarketMaker/market-maker/MarketMaker"]);
    let malformed = "${word} ${bad name:snake} ${word:snake";
    let read = extract_file_as("a.txt", "MarketMaker", &side("a.txt", "(?<word>[A-Za-z]+)", malformed), false).expect("as written");
    assert_eq!(values(&read), [malformed]);
}

#[test]
fn extract_file_give_names_the_directory_and_the_stem() {
    let give = "$dir/$stem";
    assert_eq!(values(&read("docs/guide.txt", "x", &side("*", "x", give))), ["docs/guide"]);
    assert_eq!(values(&read("guide.txt", "x", &side("*", "x", give))), ["/guide"]);
    assert_eq!(values(&read("a/b/README", "x", &side("*", "x", give))), ["b/README"]);
}

#[test]
fn extract_file_give_keeps_a_lone_dollar_and_empties_an_unknown_name() {
    let items = read("a.txt", "x", &side("a.txt", "x", "$ $nothing|price $5"));
    assert_eq!(values(&items), ["$ |price"]);
}

#[test]
fn extract_file_give_prefers_the_exact_group_over_the_upper_cased_one() {
    let items = read("a.txt", "ab", &side("a.txt", "(?<w>a)(?<W>b)", "$W$w"));
    assert_eq!(values(&items), ["ba"]);
}

#[test]
fn extract_file_value_writes_path_parameters_the_same_and_joins_lines() {
    let text = "GET /items/{id}/parts/{name}\n  and   wrapped";
    let items = read("a.txt", text, &side("a.txt", "(?<w>GET[^]*)", "$w"));
    assert_eq!(values(&items), ["GET /items/{}/parts/{} and wrapped"]);
}

#[test]
fn extract_file_value_keeps_an_unclosed_brace() {
    let items = read("a.txt", "see {open here", &side("a.txt", "(?<w>see.*)", "$w"));
    assert_eq!(values(&items), ["see {open here"]);
}

#[test]
fn extract_file_value_reads_underscores_as_dashes_only_when_asked() {
    let mut dashed = side("a.txt", "(?<w>[a-z_]+)", "$w");
    assert_eq!(values(&read("a.txt", "one_two", &dashed)), ["one_two"]);
    dashed.dashes = Some(true);
    assert_eq!(values(&read("a.txt", "one_two", &dashed)), ["one-two"]);
}

#[test]
fn extract_file_from_and_to_cut_what_is_read() {
    let text = "one\nSTART\ntwo three\nEND\nfour\n";
    let mut cut = side("a.txt", "(?<w>[a-z]+)", "$w");
    cut.from = Some("^START$".to_owned());
    cut.to = Some("^END$".to_owned());
    let items = read("a.txt", text, &cut);
    assert_eq!(values(&items), ["two", "three"]);
    assert_eq!(places(&items), ["a.txt:3", "a.txt:3"]);
    cut.to = None;
    assert_eq!(values(&read("a.txt", text, &cut)), ["two", "three", "four"]);
    cut.from = None;
    cut.to = Some("^START$".to_owned());
    assert_eq!(values(&read("a.txt", text, &cut)), ["one"]);
}

#[test]
fn extract_file_from_that_matches_nothing_reads_nothing() {
    let mut cut = side("a.txt", "(?<w>[a-z]+)", "$w");
    cut.from = Some("^NOWHERE$".to_owned());
    assert_eq!(read("a.txt", "one two", &cut).len(), 0);
}

#[test]
fn extract_file_from_a_markdown_file_cuts_by_regex() {
    let mut cut = side("a.md", "(?<w>[a-z]+)", "$w");
    cut.from = Some("^## Here$".to_owned());
    assert_eq!(values(&read("a.md", "ignored\n## Here\nkept\n", &cut)), ["kept"]);
}

#[test]
fn extract_file_refuses_to_cut_a_file_with_a_grammar_by_regex() {
    let mut cut = side("a.rs", "x", "$dir");
    cut.from = Some("fn".to_owned());
    let error = extract_file("a.rs", "fn x() {}", &cut).expect_err("a cut of source code");
    assert!(matches!(error, GraphError::CutByGrammar(path) if path == "a.rs"));
    cut.from = None;
    cut.to = Some("}".to_owned());
    extract_file("a.rs", "fn x() {}", &cut).expect_err("a cut of source code by its end");
}

#[test]
fn extract_file_blocks_keep_only_those_that_have_what_is_asked() {
    let text = "before foo\n## one\nfoo ok\n## two\nbar\n## three\nfoo and ok\n";
    let mut blocks = side("a.md", "(?<w>foo|bar)", "$w");
    blocks.block = Some("^## ".to_owned());
    assert_eq!(places(&read("a.txt", text, &blocks)), ["a.txt:3", "a.txt:5", "a.txt:7"]);
    blocks.has = Some("ok".to_owned());
    let items = read("a.txt", text, &blocks);
    assert_eq!(values(&items), ["foo", "foo"]);
    assert_eq!(places(&items), ["a.txt:3", "a.txt:7"]);
}

#[test]
fn extract_file_blocks_start_from_the_cut_part() {
    let text = "## one\nfoo\nSTART\n## two\nbar\n";
    let mut blocks = side("a.txt", "(?<w>foo|bar)", "$w");
    blocks.block = Some("^## ".to_owned());
    blocks.from = Some("^START$".to_owned());
    let items = read("a.txt", text, &blocks);
    assert_eq!(values(&items), ["bar"]);
    assert_eq!(places(&items), ["a.txt:5"]);
}

#[test]
fn extract_file_item_cuts_a_rust_file_to_a_declaration() {
    let text = "fn one() {\n    let alpha = 1;\n}\n\nfn two() {\n    let beta = 2;\n}\n";
    let mut cut = side("a.rs", "let (?<w>[a-z]+)", "$w");
    cut.item = Some("two".to_owned());
    let items = read("a.rs", text, &cut);
    assert_eq!(values(&items), ["beta"]);
    assert_eq!(places(&items), ["a.rs:6"]);
}

#[test]
fn extract_file_item_cuts_a_markdown_file_to_a_section() {
    let text = "# Top\n\nalpha\n\n## Other\n\nbeta\n";
    let mut cut = side("a.md", "(?<w>alpha|beta)", "$w");
    cut.item = Some("Other".to_owned());
    let items = read("a.md", text, &cut);
    assert_eq!(values(&items), ["beta"]);
    assert_eq!(places(&items), ["a.md:7"]);
}

#[test]
fn extract_file_item_without_a_grammar_is_an_error() {
    let mut cut = side("a.txt", "x", "$dir");
    cut.item = Some("two".to_owned());
    let error = extract_file("a.txt", "x", &cut).expect_err("an item of plain text");
    assert!(matches!(&error, GraphError::NoGrammar { path, what } if path == "a.txt" && what == "item: two"));
    assert_eq!(error.to_string(), "a.txt: no grammar for this file, so `item: two` cannot be found");
}

#[test]
fn extract_file_a_regex_that_is_not_valid_is_an_error() {
    let invalid = |change: fn(&mut Side)| {
        let mut broken = side("a.txt", "(?<w>x)", "$w");
        change(&mut broken);
        extract_file("a.txt", "x", &broken).expect_err("a regex that is not valid")
    };
    assert!(matches!(invalid(|side| side.take = Some("(".to_owned())), GraphError::Regex { pattern, .. } if pattern == "("));
    assert!(matches!(invalid(|side| side.from = Some("(".to_owned())), GraphError::Regex { .. }));
    assert!(matches!(invalid(|side| side.to = Some("(".to_owned())), GraphError::Regex { .. }));
    assert!(matches!(invalid(|side| side.block = Some("(".to_owned())), GraphError::Regex { .. }));
    assert!(matches!(invalid(|side| side.has = Some("(".to_owned())), GraphError::Regex { .. }));
}

#[test]
fn extract_file_a_regex_that_runs_away_is_an_error() {
    let text = runaway();
    let runs = |change: fn(&mut Side)| {
        let mut broken = side("a.txt", "(?<w>a)", "$w");
        change(&mut broken);
        extract_file("a.txt", &text, &broken).expect_err("a regex that runs away")
    };
    let error = runs(|side| side.take = Some(RUNAWAY.to_owned()));
    assert!(matches!(&error, GraphError::Regex { pattern, message } if pattern.ends_with(RUNAWAY) && message.contains("backtracking")));
    assert!(matches!(runs(|side| side.from = Some(RUNAWAY.to_owned())), GraphError::Regex { .. }));
    assert!(matches!(runs(|side| side.to = Some(RUNAWAY.to_owned())), GraphError::Regex { .. }));
    assert!(matches!(runs(|side| side.block = Some(RUNAWAY.to_owned())), GraphError::Regex { .. }));
    assert!(matches!(runs(|side| side.has = Some(RUNAWAY.to_owned())), GraphError::Regex { .. }));
}

#[test]
fn extract_file_a_regex_is_compiled_once_and_read_again_the_same() {
    let rule = side("a.txt", "(?<w>[a-z]+)", "$w");
    assert_eq!(values(&read("a.txt", "one", &rule)), values(&read("a.txt", "one", &rule)));
}

#[test]
fn extract_file_regex_reads_a_negated_empty_class_as_anything() {
    let items = read("a.txt", "one\ntwo", &side("a.txt", "(?<w>o[^]*o)", "$w"));
    assert_eq!(values(&items), ["one two"]);
}

#[test]
fn extract_reads_each_file_the_globs_name() {
    let project = MemorySource::new([("docs/a.txt", "one"), ("docs/b.txt", "two"), ("src/c.txt", "three")]);
    let items = extract(&project, &side("docs/*.txt", "(?<w>[a-z]+)", "$stem:$w")).expect("a side that reads");
    assert_eq!(values(&items), ["a:one", "b:two"]);
    assert_eq!(places(&items), ["docs/a.txt:1", "docs/b.txt:1"]);
}

#[test]
fn extract_reports_a_glob_that_is_not_valid() {
    let project = MemorySource::new([("a.txt", "one")]);
    let error = extract(&project, &side("[", "x", "$dir")).expect_err("a glob that is not valid");
    assert!(matches!(error, GraphError::Source(_)));
}

#[test]
fn extract_reports_a_file_that_cannot_be_read_by_the_side() {
    let project = MemorySource::new([("a.txt", "one")]);
    let error = extract(&project, &side("a.txt", "(", "$dir")).expect_err("a regex that is not valid");
    assert!(matches!(error, GraphError::Regex { .. }));
}
