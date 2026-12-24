use std::fmt::Write as _;

use tessera_corpus::MemorySource;
use tessera_graph::{GraphError, check, check_all, number};

use crate::support::sections;

const WORDS: &str = "{files: ['WORDS'], take: '(?<w>[a-z]+)', give: '$w'}";

fn words(files: &str) -> String {
    WORDS.replace("WORDS", files)
}

fn rule(kind: &str, sides: &[String]) -> String {
    named("rule", kind, sides)
}

fn named(name: &str, kind: &str, sides: &[String]) -> String {
    let mut yaml = format!("checks:\n  - name: {name}\n    {kind}:\n");
    for side in sides {
        writeln!(yaml, "      - {side}").expect("a string takes text");
    }
    yaml
}

fn found(project: &MemorySource, yaml: &str) -> Vec<String> {
    let checks = sections(yaml).checks;
    check(project, checks.first().expect("a check"), None).expect("a check that runs")
}

#[test]
fn number_reads_digits_and_words_up_to_twenty() {
    assert_eq!(number("0"), 0);
    assert_eq!(number("42"), 42);
    assert_eq!(number("zero"), 0);
    assert_eq!(number("seven"), 7);
    assert_eq!(number("Twenty"), 20);
    assert_eq!(number("THREE"), 3);
}

#[test]
fn number_reads_anything_else_as_minus_one() {
    assert_eq!(number(""), -1);
    assert_eq!(number("twenty-one"), -1);
    assert_eq!(number("many"), -1);
    assert_eq!(number("4x"), -1);
    assert_eq!(number("-3"), -1);
    assert_eq!(number("99999999999999999999"), -1);
}

#[test]
fn check_same_names_each_value_the_other_side_lacks() {
    let project = MemorySource::new([("a.txt", "one two"), ("b.txt", "one three")]);
    let yaml = rule("same", &[words("a.txt"), words("b.txt")]);
    assert_eq!(found(&project, &yaml), ["a.txt:1  two  — not in b.txt", "b.txt:1  three  — not in a.txt"]);
}

#[test]
fn check_same_finds_nothing_when_the_sides_agree() {
    let project = MemorySource::new([("a.txt", "one two"), ("b.txt", "two\none")]);
    assert_eq!(found(&project, &rule("same", &[words("a.txt"), words("b.txt")])).len(), 0);
}

#[test]
fn check_same_names_a_repeated_value_once() {
    let project = MemorySource::new([("a.txt", "one\none\none"), ("b.txt", "two")]);
    let findings = found(&project, &rule("same", &[words("a.txt"), words("b.txt")]));
    assert_eq!(findings, ["a.txt:1  one  — not in b.txt", "b.txt:1  two  — not in a.txt"]);
}

#[test]
fn check_same_compares_three_sides_pairwise() {
    let project = MemorySource::new([("a.txt", "one"), ("b.txt", "one"), ("c.txt", "two")]);
    let findings = found(&project, &rule("same", &[words("a.txt"), words("b.txt"), words("c.txt")]));
    assert_eq!(
        findings,
        [
            "a.txt:1  one  — not in c.txt",
            "b.txt:1  one  — not in c.txt",
            "c.txt:1  two  — not in a.txt",
            "c.txt:1  two  — not in b.txt",
        ]
    );
}

#[test]
fn check_same_reads_several_sides_together_and_names_where_they_are() {
    let project = MemorySource::new([("a.txt", "one"), ("b.txt", "two"), ("c.txt", "one two three")]);
    let several = format!("[{}, {}]", words("a.txt"), words("b.txt"));
    let findings = found(&project, &rule("same", &[several, words("c.txt")]));
    assert_eq!(findings, ["c.txt:1  three  — not in a.txt, b.txt"]);
}

#[test]
fn check_within_names_what_the_second_side_lacks() {
    let project = MemorySource::new([("a.txt", "one two\nthree"), ("b.txt", "one three four")]);
    let findings = found(&project, &rule("within", &[words("a.txt"), words("b.txt")]));
    assert_eq!(findings, ["a.txt:1  two  — no such thing"]);
}

#[test]
fn check_within_does_not_mind_what_only_the_second_side_has() {
    let project = MemorySource::new([("a.txt", "one"), ("b.txt", "one two")]);
    assert_eq!(found(&project, &rule("within", &[words("a.txt"), words("b.txt")])).len(), 0);
}

#[test]
fn check_count_compares_a_stated_number_with_the_distinct_values_counted() {
    let said = "{files: [a.txt], take: 'has (?<n>[A-Za-z0-9]+) parts', give: '$n'}";
    let counted = "{files: [b.txt], take: 'part (?<p>[a-z]+)', give: '$p'}";
    let yaml = rule("count", &[said.to_owned(), counted.to_owned()]);
    let project = MemorySource::new([("a.txt", "it has three parts\nthen it has 2 parts"), ("b.txt", "part x\npart y\npart x")]);
    assert_eq!(found(&project, &yaml), ["a.txt:1  says three, there are 2"]);
    let right = MemorySource::new([("a.txt", "it has Two parts"), ("b.txt", "part x\npart y")]);
    assert_eq!(found(&right, &yaml).len(), 0);
}

#[test]
fn check_count_takes_a_stated_word_that_is_no_number_as_wrong() {
    let said = "{files: [a.txt], take: 'has (?<n>[A-Za-z0-9]+) parts', give: '$n'}";
    let counted = "{files: [b.txt], take: 'part (?<p>[a-z]+)', give: '$p'}";
    let yaml = rule("count", &[said.to_owned(), counted.to_owned()]);
    let project = MemorySource::new([("a.txt", "it has many parts"), ("b.txt", "part x")]);
    assert_eq!(found(&project, &yaml), ["a.txt:1  says many, there are 1"]);
}

#[test]
fn check_a_side_that_matches_nothing_is_no_agreement() {
    let project = MemorySource::new([("a.txt", "one"), ("b.txt", "42")]);
    let first = found(&project, &rule("same", &[words("b.txt"), words("a.txt")]));
    assert_eq!(first, ["the first side matches nothing"]);
    let second = found(&project, &rule("within", &[words("a.txt"), words("b.txt")]));
    assert_eq!(second, ["the second side matches nothing"]);
    let nowhere = found(&project, &rule("count", &[words("a.txt"), words("none.txt")]));
    assert_eq!(nowhere, ["the second side matches nothing"]);
}

#[test]
fn check_a_side_past_the_sixth_that_matches_nothing_is_numbered() {
    let project = MemorySource::new([("a.txt", "one")]);
    let mut sides = vec![words("a.txt"); 6];
    sides.push(words("none.txt"));
    assert_eq!(found(&project, &rule("same", &sides)), ["the #7 side matches nothing"]);
    sides.truncate(3);
    sides.insert(0, words("none.txt"));
    assert_eq!(found(&project, &rule("same", &sides)), ["the first side matches nothing"]);
}

#[test]
fn check_reads_markdown_and_rust_sides() {
    let project = MemorySource::new([
        ("docs.md", "# Guide\n\nCalls `alpha` and `beta`.\n"),
        ("lib.rs", "fn alpha() {}\nfn gamma() {}\n"),
    ]);
    let markdown = "{files: [docs.md], inline: true, query: '((code_span) @c)', give: '$c'}";
    let rust = "{files: [lib.rs], query: '(function_item name: (identifier) @n)', give: '$n'}";
    let findings = found(&project, &rule("same", &[markdown.to_owned(), rust.to_owned()]));
    assert_eq!(findings, ["docs.md:3  beta  — not in lib.rs", "lib.rs:2  gamma  — not in docs.md"]);
}

#[test]
fn check_reads_a_rust_item_against_plain_text() {
    let project = MemorySource::new([
        ("lib.rs", "enum Kind { Red, Green }\nenum Other { Blue }\n"),
        ("kinds.txt", "kind: red\nkind: blue\n"),
    ]);
    let rust = "{files: [lib.rs], item: Kind, query: '(enum_variant name: (identifier) @v)', give: '$V'}";
    let text = "{files: [kinds.txt], take: 'kind: (?<v>[A-Za-z]+)', give: '$V'}";
    let findings = found(&project, &rule("same", &[rust.to_owned(), text.to_owned()]));
    assert_eq!(findings, ["lib.rs:1  GREEN  — not in kinds.txt", "kinds.txt:2  BLUE  — not in lib.rs"]);
}

#[test]
fn check_all_answers_each_rule_in_order() {
    let project = MemorySource::new([("a.txt", "one two"), ("b.txt", "one"), ("c.txt", "one two")]);
    let mut yaml = rule("same", &[words("a.txt"), words("b.txt")]);
    yaml.push_str(&named("second", "same", &[words("a.txt"), words("c.txt")]).replacen("checks:\n", "", 1));
    yaml.push_str(&named("third", "within", &[words("b.txt"), words("a.txt")]).replacen("checks:\n", "", 1));
    let rules = sections(&yaml).checks;
    let answers = check_all(&project, &rules, None).expect("checks that run");
    assert_eq!(answers, [vec!["a.txt:1  two  — not in b.txt".to_owned()], Vec::new(), Vec::new()]);
}

#[test]
fn check_all_with_no_rules_answers_nothing() {
    let project = MemorySource::new([("a.txt", "one")]);
    assert_eq!(check_all(&project, &[], None).expect("no checks").len(), 0);
}

#[test]
fn check_requires_explicit_file_paths_instead_of_globs() {
    let project = MemorySource::new([("a.txt", "one")]);
    let checks = sections(&rule("same", &[words("*.txt"), words("a.txt")])).checks;
    let error = check(&project, &checks[0], None).expect_err("a check must list its files explicitly");
    assert!(matches!(error, GraphError::Rule { .. }));
    assert!(error.to_string().contains("list explicit paths"));
}

#[test]
fn check_reports_a_regex_that_is_not_valid() {
    let project = MemorySource::new([("a.txt", "one")]);
    let broken = "{files: [a.txt], take: '(', give: '$w'}";
    let checks = sections(&rule("same", &[broken.to_owned(), words("a.txt")])).checks;
    let error = check(&project, &checks[0], None).expect_err("a regex that is not valid");
    assert!(matches!(error, GraphError::Regex { pattern, .. } if pattern == "("));
}
