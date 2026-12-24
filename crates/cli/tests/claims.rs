use crate::support::{Fixture, LIB, SPEC};

#[test]
fn claims_list_show_how_many_book_points_and_references_each_has() {
    let run = Fixture::standard().judge(&["claims", "list"]);
    assert_eq!(run.code, Some(0));
    assert_eq!(run.out, "  3 book   1 refs  The node answers\n");
}

#[test]
fn claims_check_asks_for_the_first_acceptance_of_each_claim() {
    let run = Fixture::standard().judge(&["claims", "check"]);
    assert_eq!(run.code, Some(1));
    assert_eq!(
        run.out,
        "unreviewed The node answers\n           never accepted\n1 claims over 3 book points and 1 distinct references; 1 findings\n"
    );
}

#[test]
fn claims_stamp_accepts_every_claim_and_check_then_passes() {
    let fixture = Fixture::standard();
    let head = fixture.head();
    let stamped = fixture.judge(&["claims", "stamp", "--all"]);
    assert_eq!(stamped.code, Some(0));
    assert_eq!(stamped.out, format!("accepted 1 at {}; refused 0\n", head.get(..7).expect("a hash")));
    assert!(fixture.rule_text("claims.yaml").contains(&format!("reviewed: {{rev: \"{head}\", hash: \"")));
    let checked = fixture.judge(&["claims", "check"]);
    assert_eq!(checked.code, Some(0), "{}", checked.out);
    assert_eq!(checked.out, "1 claims over 3 book points and 1 distinct references; 0 findings\n");
}

#[test]
fn claims_stamp_refuses_a_claim_that_is_not_there() {
    let fixture = Fixture::standard();
    let run = fixture.judge(&["claims", "stamp", "The node answers", "No such claim"]);
    assert_eq!(run.code, Some(1));
    assert!(run.out.ends_with("refused 1\n  No such claim\n"), "{}", run.out);
    assert_eq!(fixture.rule_text("claims.yaml").matches("reviewed:").count(), 1);
}

#[test]
fn claims_check_and_review_show_what_moved_since_the_acceptance() {
    let fixture = Fixture::standard();
    fixture.judge(&["claims", "stamp", "--all"]);
    fixture.commit(
        &[
            ("src/lib.rs", &LIB.replace("x + 41", "x + 42")),
            ("spec.md", &SPEC.replace("SHALL answer", "SHALL reply")),
        ],
        "move",
    );
    let checked = fixture.judge(&["claims", "check"]);
    assert_eq!(checked.code, Some(1));
    assert_eq!(
        checked.out,
        concat!(
            "moved      The node answers\n           book: Answer\n",
            "moved      The node answers\n           src/lib.rs#answer\n",
            "1 claims over 3 book points and 1 distinct references; 2 findings\n",
        )
    );
    let review = fixture.judge(&["claims", "review"]);
    assert_eq!(review.code, Some(0));
    assert!(
        review.out.starts_with("\n## The node answers\nbook: Answer\n   The node SHALL reply.\n"),
        "{}",
        review.out
    );
    assert!(
        review
            .out
            .contains("-- book: Answer\n   - The node SHALL answer.\n   + The node SHALL reply.\n"),
        "{}",
        review.out
    );
    assert!(review.out.contains("-- src/lib.rs#answer\n   - x + 41\n   + x + 42\n"), "{}", review.out);
}

#[test]
fn claims_review_prints_nothing_when_no_claim_moved() {
    let fixture = Fixture::standard();
    fixture.judge(&["claims", "stamp", "--all"]);
    let run = fixture.judge(&["claims", "review"]);
    assert_eq!(run.code, Some(0));
    assert_eq!(run.out, "");
}

#[test]
fn claims_replay_counts_the_commits_that_would_have_asked_for_review() {
    let fixture = Fixture::standard();
    let second = fixture.commit(&[("src/lib.rs", &LIB.replace("x + 41", "x + 42"))], "second");
    fixture.commit(&[("unrelated.txt", "nothing")], "third");
    let run = fixture.judge(&["claims", "replay", "--count", "10"]);
    assert_eq!(run.code, Some(0), "{}", run.err);
    assert_eq!(
        run.out,
        format!(
            concat!(
                "{} 2020-01-02 second\n        1 claims\n          The node answers  [book 0, code 1]\n",
                "\n1 of 3 commits ask for review; claims per such commit: 1\n",
            ),
            second.get(..7).expect("a hash")
        )
    );
}

#[test]
fn claims_name_the_claims_that_cannot_be_read() {
    let fixture = Fixture::standard();
    fixture.rule("evidence.yaml", "evidence: []\n");
    let run = fixture.judge(&["claims", "list"]);
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("capability"), "{}", run.err);
}
