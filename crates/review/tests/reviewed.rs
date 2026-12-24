use tessera_corpus::MemorySource;
use tessera_graph::{Item, read_all};
use tessera_manifest::{Check, Many, Sections};
use tessera_review::{Lock, accept_check, identity, review_findings, show_review};

const RULE: &str = concat!(
    "checks:\n",
    "  - name: answers\n",
    "    reviewed:\n",
    "      - {files: [spec.md], take: '(?<said>The node SHALL \\w+)', give: '$said'}\n",
    "      - {files: [lib.rs], query: '((function_item name: (identifier) @n) @f (#eq? @n \"answer\"))', give: '$f'}\n",
);

fn rule() -> Check {
    let mut sections = Sections::default();
    sections.add(RULE, "checks.yaml").expect("a valid rulebook");
    sections.checks.remove(0)
}

fn sides(rule: &Check) -> &[Many] {
    rule.reviewed().expect("a reviewed check")
}

fn read(spec: &str, code: &str, rule: &Check) -> Vec<Vec<Item>> {
    let project = MemorySource::new([("spec.md", spec), ("lib.rs", code)]);
    read_all(&project, std::slice::from_ref(rule), None).expect("readable").remove(0)
}

const SPEC: &str = "The node SHALL answer.\n";
const CODE: &str = "fn answer() -> u32 {\n    42\n}\n";

fn locked(rule: &Check, read_sides: &[Vec<Item>]) -> Lock {
    let mut lock = Lock::default();
    lock.accepted.insert("answers".to_owned(), accept_check(sides(rule), read_sides, Some("old")));
    lock
}

#[test]
fn review_findings_of_a_check_never_accepted_say_so() {
    let rule = rule();
    let now = read(SPEC, CODE, &rule);
    assert_eq!(review_findings("answers", sides(&rule), &now, &Lock::default()), ["never accepted"]);
}

#[test]
fn review_findings_of_a_check_accepted_as_it_stands_are_none() {
    let rule = rule();
    let now = read(SPEC, CODE, &rule);
    let findings = review_findings("answers", sides(&rule), &now, &locked(&rule, &now));
    assert_eq!(findings.len(), 0, "{findings:?}");
}

#[test]
fn review_findings_name_the_side_that_moved() {
    let rule = rule();
    let lock = locked(&rule, &read(SPEC, CODE, &rule));
    let moved_code = read(SPEC, &CODE.replace("42", "41"), &rule);
    assert_eq!(
        review_findings("answers", sides(&rule), &moved_code, &lock),
        ["2 lib.rs moved since it was accepted"]
    );
    let moved_spec = read("The node SHALL reply.\n", CODE, &rule);
    assert_eq!(
        review_findings("answers", sides(&rule), &moved_spec, &lock),
        ["1 spec.md moved since it was accepted"]
    );
}

#[test]
fn review_findings_see_an_edit_inside_the_braces_of_code() {
    let rule = rule();
    let lock = locked(&rule, &read(SPEC, "fn answer() -> u32 {\n    let x = 1;\n    x + 41\n}\n", &rule));
    let edited = read(SPEC, "fn answer() -> u32 {\n    let x = 1;\n    x + 42\n}\n", &rule);
    assert_eq!(review_findings("answers", sides(&rule), &edited, &lock).len(), 1);
}

#[test]
fn review_findings_say_a_check_was_edited_after_it_was_accepted() {
    let rule = rule();
    let now = read(SPEC, CODE, &rule);
    let mut lock = locked(&rule, &now);
    lock.accepted.get_mut("answers").expect("accepted").identity = "stale".to_owned();
    assert_eq!(
        review_findings("answers", sides(&rule), &now, &lock),
        ["its sides were edited after it was accepted"]
    );
}

#[test]
fn identity_changes_with_what_a_side_reads_and_not_with_where_the_rule_is_written() {
    let rule = rule();
    let mut other = Sections::default();
    other
        .add(&RULE.replace("\\w+", "\\w{2,}"), "elsewhere/anywhere.yaml")
        .expect("a valid rulebook");
    let same = {
        let mut sections = Sections::default();
        sections.add(RULE, "somewhere/else.yaml").expect("a valid rulebook");
        sections.checks.remove(0)
    };
    assert_eq!(identity(sides(&rule)), identity(sides(&same)));
    assert_ne!(identity(sides(&rule)), identity(sides(&other.checks[0])));
}

#[test]
fn show_review_gives_every_side_whole_when_the_check_was_never_accepted() {
    let rule = rule();
    let now = read(SPEC, CODE, &rule);
    let read = show_review("answers", sides(&rule), &now, None, &Lock::default());
    assert_eq!(
        read,
        "## answers\n-- 1 spec.md\n   The node SHALL answer\n-- 2 lib.rs\n   fn answer() -> u32 {\n    42\n}"
    );
}

#[test]
fn show_review_gives_old_and_new_lines_of_the_side_that_moved() {
    let rule = rule();
    let before = read(SPEC, CODE, &rule);
    let lock = locked(&rule, &before);
    let now = read(SPEC, &CODE.replace("42", "41"), &rule);
    let read = show_review("answers", sides(&rule), &now, Some(&before), &lock);
    assert_eq!(
        read,
        "## answers\n-- 1 spec.md\n   The node SHALL answer\n-- 2 lib.rs\n   -     42\n   +     41"
    );
}

#[test]
fn show_review_says_the_old_text_is_not_available_without_the_commit_or_when_it_is_not_what_was_accepted() {
    let rule = rule();
    let lock = locked(&rule, &read(SPEC, CODE, &rule));
    let now = read(SPEC, &CODE.replace("42", "41"), &rule);
    let none = show_review("answers", sides(&rule), &now, None, &lock);
    assert!(
        none.ends_with("-- 2 lib.rs\n   moved since it was accepted; its old text is not available"),
        "{none}"
    );
    let elsewhere = read(SPEC, &CODE.replace("42", "40"), &rule);
    let wrong = show_review("answers", sides(&rule), &now, Some(&elsewhere), &lock);
    assert!(wrong.contains("its old text is not available"), "{wrong}");
}

#[test]
fn show_review_cuts_a_long_side_it_shows_whole() {
    let rule = rule();
    let long = format!("fn answer() -> u32 {{\n    {}\n}}\n", "x".repeat(500));
    let now = read(SPEC, &long, &rule);
    let shown = show_review("answers", sides(&rule), &now, None, &Lock::default());
    assert!(shown.ends_with(" …"), "{shown}");
}
