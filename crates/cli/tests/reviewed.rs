use crate::support::{Fixture, LIB};

const RULE: &str = concat!(
    "checks:\n",
    "  - name: the node answers\n",
    "    reviewed:\n",
    "      - files: [spec.md]\n",
    "        take: '(?<said>The node SHALL \\w+)'\n",
    "        give: '$said'\n",
    "      - files: [src/lib.rs]\n",
    "        query: '((function_item name: (identifier) @n) @f (#eq? @n \"answer\"))'\n",
    "        give: '$f'\n",
);

fn fixture() -> Fixture {
    let fixture = Fixture::standard();
    fixture.rule("reviewed.yaml", RULE);
    fixture
}

#[test]
fn checks_ask_for_the_first_acceptance_of_a_reviewed_check() {
    let fixture = fixture();
    let run = fixture.judge(&["checks", "--no-cache"]);
    assert_eq!(run.code, Some(1), "{}", run.out);
    assert!(run.out.contains("  1  the node answers\n       never accepted\n"), "{}", run.out);
    let structured = fixture.judge(&["check", "--no-cache", "--json"]);
    assert_eq!(structured.code, Some(1), "{}", structured.err);
    assert!(structured.out.contains("never accepted"), "{}", structured.out);
}

#[test]
fn accept_records_the_check_in_the_lock_and_checks_then_pass() {
    let fixture = fixture();
    let accepted = fixture.judge(&["accept", "--all"]);
    assert_eq!(accepted.code, Some(0), "{}{}", accepted.out, accepted.err);
    assert_eq!(
        accepted.out,
        format!("accepted 1 into {}; refused 0\n", fixture.rulebook().join("review.lock").display())
    );
    let lock = fixture.rule_text("review.lock");
    assert!(
        lock.contains("\"the node answers\": {") && lock.contains(&format!("\"rev\": \"{}\"", fixture.head())),
        "{lock}"
    );
    assert!(lock.contains("\"1 spec.md\"") && lock.contains("\"2 src/lib.rs\""), "{lock}");
    let checked = fixture.judge(&["checks", "--no-cache"]);
    assert!(checked.out.contains(" ok  the node answers\n"), "{}", checked.out);
}

#[test]
fn accept_refuses_a_name_that_is_no_reviewed_check_and_forgets_what_is_gone() {
    let fixture = fixture();
    fixture.rule(
        "review.lock",
        "{\"version\": 1, \"accepted\": {\"gone\": {\"identity\": \"x\", \"sides\": {}}}}",
    );
    let run = fixture.judge(&["accept", "the node answers", "no such check", "the words match"]);
    assert_eq!(run.code, Some(1));
    assert!(run.out.contains("; refused 2\n  no such check\n  the words match\n"), "{}", run.out);
    let lock = fixture.rule_text("review.lock");
    assert!(lock.contains("\"the node answers\"") && !lock.contains("\"gone\""), "{lock}");
}

#[test]
fn accept_refuses_a_check_whose_side_reads_nothing() {
    let fixture = fixture();
    fixture.rule("reviewed.yaml", &RULE.replace("\"answer\"", "\"nothing\""));
    let run = fixture.judge(&["accept", "--all"]);
    assert_eq!(run.code, Some(1), "{}", run.out);
    assert!(run.out.ends_with("refused 1\n  the node answers\n"), "{}", run.out);
}

#[test]
fn checks_and_review_show_what_moved_since_the_acceptance() {
    let fixture = fixture();
    fixture.judge(&["accept", "--all"]);
    fixture.commit(&[("src/lib.rs", &LIB.replace("x + 41", "x + 42"))], "move");
    let checked = fixture.judge(&["checks", "--no-cache"]);
    assert_eq!(checked.code, Some(1));
    assert!(
        checked.out.contains("  1  the node answers\n       2 src/lib.rs moved since it was accepted\n"),
        "{}",
        checked.out
    );
    let review = fixture.judge(&["review"]);
    assert_eq!(review.code, Some(0), "{}", review.err);
    assert!(
        review
            .out
            .starts_with("\n## the node answers\n-- 1 spec.md\n   The node SHALL answer\n-- 2 src/lib.rs\n"),
        "{}",
        review.out
    );
    assert!(review.out.contains("   -     x + 41\n   +     x + 42"), "{}", review.out);
}

#[test]
fn review_prints_nothing_when_every_check_is_accepted() {
    let fixture = fixture();
    fixture.judge(&["accept", "--all"]);
    let run = fixture.judge(&["review"]);
    assert_eq!(run.code, Some(0));
    assert_eq!(run.out, "");
}

#[test]
fn review_says_the_old_text_is_not_available_when_the_commit_does_not_hold_what_was_accepted() {
    let fixture = fixture();
    std::fs::write(fixture.project().join("src/lib.rs"), LIB.replace("x + 41", "x + 40")).expect("an uncommitted edit");
    fixture.judge(&["accept", "--all"]);
    std::fs::write(fixture.project().join("src/lib.rs"), LIB.replace("x + 41", "x + 42")).expect("another edit");
    let run = fixture.judge(&["review"]);
    assert!(
        run.out
            .contains("-- 2 src/lib.rs\n   moved since it was accepted; its old text is not available"),
        "{}",
        run.out
    );
}

#[test]
fn accept_keeps_the_lock_beside_a_rulebook_that_is_one_file() {
    let fixture = fixture();
    let beside = fixture.rulebook().with_file_name("single");
    std::fs::create_dir_all(&beside).expect("a directory");
    let file = beside.join("one.yaml");
    std::fs::write(&file, RULE).expect("a rulebook file");
    let project = fixture.project();
    let run = crate::support::run(&[
        "accept",
        "--all",
        "--project",
        project.to_str().expect("text"),
        "--rulebook",
        file.to_str().expect("text"),
    ]);
    assert_eq!(run.code, Some(0), "{}{}", run.out, run.err);
    assert!(
        std::fs::read_to_string(beside.join("review.lock"))
            .expect("a lock beside the file")
            .contains("\"the node answers\"")
    );
}

#[test]
fn checks_name_a_lock_that_cannot_be_read() {
    let fixture = fixture();
    fixture.rule("review.lock", "not a lock");
    let run = fixture.judge(&["checks", "--no-cache"]);
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("review.lock") && run.err.contains("not a review lock"), "{}", run.err);
}

#[test]
fn checks_name_a_lock_that_is_not_a_file() {
    let fixture = fixture();
    std::fs::create_dir(fixture.rulebook().join("review.lock")).expect("a directory");
    let run = fixture.judge(&["checks", "--no-cache"]);
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("reading") && run.err.contains("review.lock"), "{}", run.err);
}
