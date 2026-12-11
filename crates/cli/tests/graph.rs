use std::fmt::Write as _;

use crate::support::Fixture;

const WORDS_ONLY: &str = concat!(
    "entities:\n",
    "  - entity: Word\n    from: {files: [a.txt], take: '(?<w>[a-z]+)', give: '$w'}\n    set: {name: '$w'}\n",
    "  - entity: Word\n    from: {files: [b.txt], take: '(?<w>[a-z]+)', give: '$w'}\n    set: {name: '$w', tag: yes}\n",
    "shapes:\n",
    "  - shape: WordIsTagged\n    on: {class: Word}\n    must:\n      - {has: tag, message: no tag}\n",
);

fn words_only() -> Fixture {
    let fixture = Fixture::empty();
    fixture.commit(&[("a.txt", "one two"), ("b.txt", "one three")], "first");
    fixture.rule("graph.yaml", WORDS_ONLY);
    fixture
}

#[test]
fn graph_prints_each_violated_shape_once_with_its_entities() {
    let run = Fixture::standard().judge(&["graph", "--no-cache"]);
    assert_eq!(run.code, Some(1));
    assert!(run.out.contains("\nWordIsTagged (1): no tag\n   two   a.txt:1\n"), "{}", run.out);
    assert!(
        run.out.ends_with("\n3 entities from 2 rules, 1 shapes, 1 violations, 0 empty regexes\n"),
        "{}",
        run.out
    );
}

#[test]
fn graph_succeeds_when_no_shape_finds_anything() {
    let fixture = Fixture::standard();
    fixture.commit(&[("b.txt", "one two")], "tag");
    fixture.commit(&[("unrelated.txt", "x")], "unrelated");
    let run = fixture.judge(&["graph", "--no-cache"]);
    assert_eq!(run.code, Some(0), "{}", run.out);
    assert!(run.out.ends_with(" 0 violations, 0 empty regexes\n"), "{}", run.out);
}

#[test]
fn graph_shows_eight_entities_of_a_shape_and_counts_the_rest() {
    let fixture = words_only();
    let mut words = String::from("one");
    for letter in "bcdefghijk".chars() {
        write!(words, " {letter}{letter}").expect("writing to a String cannot fail");
    }
    fixture.commit(&[("a.txt", &words)], "many");
    let run = fixture.judge(&["graph", "--no-cache"]);
    assert_eq!(run.code, Some(1));
    assert!(run.out.contains("\nWordIsTagged (10): no tag\n"), "{}", run.out);
    assert_eq!(
        run.out.lines().filter(|line| line.starts_with("   ") && line.contains("a.txt:1")).count(),
        8,
        "{}",
        run.out
    );
    assert!(run.out.contains("\n   and 2 more\n"), "{}", run.out);
}

#[test]
fn graph_shows_the_value_a_shape_found_wrong() {
    let fixture = words_only();
    fixture.rule(
        "long.yaml",
        concat!(
            "shapes:\n  - shape: WordIsShort\n    on: {class: Word}\n    must:\n",
            "      - message: a word that is too long\n",
            "        select: 'SELECT $this ?value WHERE { $this rx:name ?value . FILTER(STRLEN(?value) > 3) }'\n",
        ),
    );
    let run = fixture.judge(&["graph", "--no-cache"]);
    assert!(run.out.contains("\nWordIsShort (1): a word that is too long\n"), "{}", run.out);
    assert!(run.out.contains(" -> three   "), "{}", run.out);
    let structured = fixture.judge(&["check", "--no-cache", "--json"]);
    assert_eq!(structured.code, Some(1), "{}", structured.err);
    assert!(structured.out.contains("three -> three: a word that is too long"), "{}", structured.out);
}

#[test]
fn graph_reports_a_side_that_matches_nothing() {
    let fixture = words_only();
    fixture.rule(
        "ghost.yaml",
        "entities:\n  - entity: Ghost\n    from: {files: [nothing.txt], take: '(?<w>[a-z]+)', give: '$w'}\n    set: {name: '$w'}\n",
    );
    let run = fixture.judge(&["graph", "--no-cache"]);
    assert_eq!(run.code, Some(1));
    assert!(run.out.starts_with("EMPTY  "), "{}", run.out);
    assert!(run.out.contains(": it matches nothing\n"), "{}", run.out);
    assert!(run.out.ends_with(" 1 empty regexes\n"), "{}", run.out);
    let structured = fixture.judge(&["check", "--no-cache", "--json"]);
    assert_eq!(structured.code, Some(1), "{}", structured.err);
    assert!(structured.out.contains("selector matched nothing"), "{}", structured.out);
}

#[test]
fn graph_faults_are_proven_when_every_shape_reports_its_injected_fault() {
    let fixture = words_only();
    fixture.rule("faults.yaml", "faults:\n  - {shape: WordIsTagged, file: a.txt, find: two, replace: two six}\n");
    let run = fixture.judge(&["graph", "--faults", "--no-cache"]);
    assert_eq!(run.code, Some(0), "{}", run.out);
    assert_eq!(run.out, "1 shapes, 1 injected faults, 0 problems\n");
}

#[test]
fn graph_faults_name_each_shape_whose_fault_goes_unnoticed() {
    let fixture = words_only();
    fixture.rule("faults.yaml", "faults:\n  - {shape: WordIsTagged, file: a.txt, find: one, replace: one two}\n");
    let run = fixture.judge(&["graph", "--faults", "--no-cache"]);
    assert_eq!(run.code, Some(1));
    assert_eq!(
        run.out,
        "WordIsTagged: its injected fault goes unnoticed\n1 shapes, 1 injected faults, 1 problems\n"
    );
}

#[test]
fn graph_faults_ask_for_a_fault_of_each_shape() {
    let run = words_only().judge(&["graph", "--faults", "--no-cache"]);
    assert_eq!(run.code, Some(1));
    assert_eq!(run.out, "WordIsTagged: no injected fault\n1 shapes, 0 injected faults, 1 problems\n");
}
