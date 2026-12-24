use tessera_corpus::MemorySource;
use tessera_review::{Unit, page_units, spec_units, units};

fn unit(id: &str, text: &str, at: &str) -> Unit {
    Unit {
        id: id.to_owned(),
        text: text.to_owned(),
        at: at.to_owned(),
    }
}

const SPEC: &str = "\
# Capability

## Requirement: A node answers
It SHALL answer
  within a second.

### Scenario: Quick
WHEN asked
THEN it answers

## Requirement: Second
It SHALL stay up.

## Purpose
Not a unit.
";

#[test]
fn spec_units_are_requirements_and_scenarios() {
    let found = spec_units("spec.md", SPEC);
    assert_eq!(
        found,
        [
            unit("A node answers", "It SHALL answer within a second.", "spec.md:3"),
            unit("A node answers / Quick", "WHEN asked THEN it answers", "spec.md:7"),
            unit("Second", "It SHALL stay up.", "spec.md:11"),
        ]
    );
}

#[test]
fn spec_units_stop_collecting_text_at_a_heading_that_is_neither() {
    let found = spec_units("spec.md", "## Requirement: R\nsays this\n\n## Purpose\nnot this\n");
    assert_eq!(found, [unit("R", "says this", "spec.md:1")]);
}

#[test]
fn spec_units_need_two_to_four_hashes_and_a_space() {
    assert_eq!(spec_units("spec.md", "# Requirement: R\n##### Requirement: R\n##Requirement: R\n").len(), 0);
}

#[test]
fn page_units_name_a_paragraph_by_its_section_and_first_words() {
    let found = page_units(
        "handbook/page.md",
        "# Title\n\nIntro text here.\n\n## Part\n\nOne two three four five six seven.\n",
    );
    assert_eq!(
        found,
        [
            unit("page.md / intro / Intro text here.", "Intro text here.", "handbook/page.md:3"),
            unit(
                "page.md / Part / One two three four five six",
                "One two three four five six seven.",
                "handbook/page.md:7"
            ),
        ]
    );
}

#[test]
fn page_units_make_each_list_item_a_unit_without_its_marker() {
    let found = page_units("p.md", "- first item\n  continued\n* second\n1. third\n");
    let ids: Vec<&str> = found.iter().map(|unit| unit.id.as_str()).collect();
    assert_eq!(ids, ["p.md / intro / first item", "p.md / intro / second", "p.md / intro / third"]);
    assert_eq!(found.first().map(|unit| unit.text.as_str()), Some("- first item continued"));
}

#[test]
fn page_units_make_a_fenced_block_one_unit_named_by_its_language() {
    let found = page_units("p.md", "```sh\njust gate\n\nmore\n```\n\n```\nplain\n```\n");
    let ids: Vec<&str> = found.iter().map(|unit| unit.id.as_str()).collect();
    assert_eq!(ids, ["p.md / intro / sh block just gate", "p.md / intro / code block plain"]);
    assert_eq!(found.first().map(|unit| unit.text.as_str()), Some("```sh just gate more ```"));
}

#[test]
fn page_units_number_a_name_that_repeats() {
    let found = page_units("p.md", "Same words.\n\nSame words.\n\nSame words.\n");
    let ids: Vec<&str> = found.iter().map(|unit| unit.id.as_str()).collect();
    assert_eq!(
        ids,
        ["p.md / intro / Same words.", "p.md / intro / Same words. (2)", "p.md / intro / Same words. (3)"]
    );
}

#[test]
fn page_units_keep_a_table_as_one_unit() {
    let found = page_units("p.md", "| a | b |\n|---|---|\n| 1 | 2 |\n");
    assert_eq!(found.len(), 1);
}

#[test]
fn page_units_of_a_page_without_text_are_none() {
    assert_eq!(page_units("p.md", "# Title\n\n").len(), 0);
}

#[test]
fn units_are_the_spec_then_the_pages_that_exist() {
    let project = MemorySource::new([("spec.md", "## Requirement: R\nsays\n"), ("p.md", "Some page text.\n")]);
    let found = units(&project, "spec.md", &["missing.md".to_owned(), "p.md".to_owned()]);
    let ids: Vec<&str> = found.iter().map(|unit| unit.id.as_str()).collect();
    assert_eq!(ids, ["R", "p.md / intro / Some page text."]);
}
