use crate::support::{Fixture, LIB};

fn moved_code() -> String {
    LIB.replace("x + 41", "x + 42")
}

#[test]
fn evidence_units_list_the_statements_of_the_spec_and_the_pages() {
    let run = Fixture::standard().judge(&["evidence", "units"]);
    assert_eq!(run.code, Some(0));
    assert_eq!(
        run.out,
        "spec.md:1\tAnswer\nspec.md:4\tAnswer / Quick\nhandbook/p.md:1\tp.md / intro / Intro text.\n"
    );
}

#[test]
fn evidence_units_say_what_a_rulebook_without_a_capability_lacks() {
    let fixture = Fixture::standard();
    fixture.rule("evidence.yaml", "evidence: []\n");
    let run = fixture.judge(&["evidence", "units"]);
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("no `capability:` section"), "{}", run.err);
}

#[test]
fn evidence_check_asks_for_the_first_acceptance_of_each_statement() {
    let run = Fixture::standard().judge(&["evidence", "check"]);
    assert_eq!(run.code, Some(1));
    assert_eq!(
        run.out,
        concat!(
            "unreviewed Answer\n           evidence never accepted\n",
            "unreviewed Answer / Quick\n           evidence never accepted\n",
            "unreviewed p.md / intro / Intro text.\n           evidence never accepted\n",
            "3 statements: 1 tied, 2 marked as having no code, 0 untied; 3 findings\n",
        )
    );
}

#[test]
fn evidence_check_counts_a_statement_nothing_is_evidence_for_as_untied() {
    let fixture = Fixture::standard();
    fixture.rule(
        "evidence.yaml",
        "capability: {spec: spec.md, pages: [handbook/p.md]}\nevidence:\n  - statement: Answer\n    code: ['src/lib.rs#answer']\n",
    );
    let run = fixture.judge(&["evidence", "check"]);
    assert!(run.out.contains("untied     Answer / Quick\n           spec.md:4\n"), "{}", run.out);
    assert!(
        run.out.ends_with("3 statements: 1 tied, 0 marked as having no code, 2 untied; 3 findings\n"),
        "{}",
        run.out
    );
}

#[test]
fn evidence_stamp_accepts_every_statement_and_check_then_passes() {
    let fixture = Fixture::standard();
    let head = fixture.head();
    let stamped = fixture.judge(&["evidence", "stamp", "--all"]);
    assert_eq!(stamped.code, Some(0));
    assert_eq!(stamped.out, format!("accepted 3 at {}; refused 0\n", head.get(..7).expect("a hash")));
    let text = fixture.rule_text("evidence.yaml");
    assert_eq!(text.matches(&format!("reviewed: {{rev: \"{head}\", hash: \"")).count(), 3, "{text}");
    let checked = fixture.judge(&["evidence", "check"]);
    assert_eq!(checked.code, Some(0), "{}", checked.out);
    assert_eq!(checked.out, "3 statements: 1 tied, 2 marked as having no code, 0 untied; 0 findings\n");
}

#[test]
fn evidence_stamp_accepts_only_the_statements_named_and_refuses_the_unknown() {
    let fixture = Fixture::standard();
    let run = fixture.judge(&["evidence", "stamp", "Answer", "Nothing"]);
    assert_eq!(run.code, Some(1));
    assert!(run.out.starts_with("accepted 1 at "), "{}", run.out);
    assert!(run.out.ends_with("refused 1\n  Nothing\n"), "{}", run.out);
    let text = fixture.rule_text("evidence.yaml");
    assert_eq!(text.matches("reviewed:").count(), 1, "{text}");
    assert!(text.contains("  - statement: Answer\n    reviewed: "), "{text}");
}

#[test]
fn evidence_stamp_refuses_a_statement_whose_reference_does_not_resolve() {
    let fixture = Fixture::standard();
    fixture.rule(
        "evidence.yaml",
        "capability: {spec: spec.md, pages: [handbook/p.md]}\nevidence:\n  - statement: Answer\n    code: ['src/lib.rs#gone']\n",
    );
    let run = fixture.judge(&["evidence", "stamp", "Answer"]);
    assert_eq!(run.code, Some(1));
    assert!(run.out.ends_with("refused 1\n  Answer\n"), "{}", run.out);
    assert_eq!(fixture.rule_text("evidence.yaml").matches("reviewed:").count(), 0);
}

#[test]
fn evidence_check_and_review_show_what_moved_since_the_acceptance() {
    let fixture = Fixture::standard();
    fixture.judge(&["evidence", "stamp", "--all"]);
    fixture.commit(
        &[
            ("src/lib.rs", &moved_code()),
            ("spec.md", &crate::support::SPEC.replace("SHALL answer", "SHALL reply")),
        ],
        "move",
    );
    let checked = fixture.judge(&["evidence", "check"]);
    assert_eq!(checked.code, Some(1));
    assert!(
        checked.out.contains("reference  Answer\n           src/lib.rs#answer changed\n"),
        "{}",
        checked.out
    );
    assert!(checked.out.contains("statement  Answer\n           the statement changed\n"), "{}", checked.out);
    assert!(
        checked.out.contains("reference  Answer / Quick\n           src/lib.rs#answer changed\n"),
        "{}",
        checked.out
    );
    let review = fixture.judge(&["evidence", "review"]);
    assert_eq!(review.code, Some(0));
    assert_eq!(
        review.out,
        concat!(
            "\n## Answer\nstatement was: The node SHALL answer.\nstatement is:  The node SHALL reply.\n",
            "-- src/lib.rs#answer\n   - x + 41\n   + x + 42\n",
            "\n## Answer / Quick\n-- src/lib.rs#answer\n   - x + 41\n   + x + 42\n",
        )
    );
}

#[test]
fn evidence_review_prints_nothing_when_nothing_moved() {
    let fixture = Fixture::standard();
    fixture.judge(&["evidence", "stamp", "--all"]);
    let run = fixture.judge(&["evidence", "review"]);
    assert_eq!(run.code, Some(0));
    assert_eq!(run.out, "");
}

#[test]
fn evidence_review_skips_a_reference_that_no_longer_resolves() {
    let fixture = Fixture::standard();
    fixture.judge(&["evidence", "stamp", "--all"]);
    fixture.commit(
        &[
            ("src/lib.rs", "pub fn other() {}\n"),
            ("spec.md", &crate::support::SPEC.replace("SHALL answer", "SHALL reply")),
        ],
        "move",
    );
    let run = fixture.judge(&["evidence", "review"]);
    assert_eq!(run.code, Some(0));
    assert!(run.out.contains("\n## Answer\nstatement was: The node SHALL answer.\n"), "{}", run.out);
    assert!(!run.out.contains("-- src/lib.rs#answer"), "{}", run.out);
}

#[test]
fn evidence_claims_show_each_statement_with_the_references_it_rests_on() {
    let fixture = Fixture::standard();
    fixture.rule(
        "evidence.yaml",
        concat!(
            "capability: {spec: spec.md, pages: [handbook/p.md]}\nevidence:\n",
            "  - statement: Answer\n    code: ['src/lib.rs#answer']\n    model: ['spec.md']\n",
            "  - statement: Answer / Quick\n    test: ['src/lib.rs#answer']\n    none: why\n",
        ),
    );
    let all = fixture.judge(&["evidence", "claims"]);
    assert_eq!(all.code, Some(0));
    assert_eq!(
        all.out,
        concat!(
            "\n## Answer\nThe node SHALL answer.\n-- code: src/lib.rs#answer\n-- model: spec.md\n",
            "\n## Answer / Quick\nWHEN asked THEN answered\n-- no code: why\n-- test: src/lib.rs#answer\n",
        )
    );
    let named = fixture.judge(&["evidence", "claims", "Answer / Quick"]);
    assert_eq!(
        named.out,
        "\n## Answer / Quick\nWHEN asked THEN answered\n-- no code: why\n-- test: src/lib.rs#answer\n"
    );
}

#[test]
fn evidence_annotate_writes_the_excerpts_and_what_is_watched_keeping_the_head() {
    let fixture = Fixture::standard();
    let text = fixture.rule_text("evidence.yaml");
    fixture.rule("evidence.yaml", &format!("# yaml head\nabout: the evidence\n{text}"));
    let run = fixture.judge(&["evidence", "annotate"]);
    assert_eq!(run.code, Some(0));
    assert_eq!(
        run.out,
        format!("excerpts written into {}\n", fixture.rulebook().join("evidence.yaml").display())
    );
    let written = fixture.rule_text("evidence.yaml");
    assert!(
        written.starts_with("# yaml head\nabout: the evidence\ncapability:\n  spec: spec.md\n"),
        "{written}"
    );
    assert!(written.contains("    says: \"The node SHALL answer.\"\n"), "{written}");
    assert!(written.contains("        watches: \"pub fn answer() -> u32 {  (+2 lines)\"\n"), "{written}");
    assert!(written.contains("    none: \"why\"\n"), "{written}");
}

#[test]
fn evidence_replay_counts_the_commits_that_would_have_asked_for_review() {
    let fixture = Fixture::standard();
    let second = fixture.commit(&[("src/lib.rs", &moved_code())], "second");
    let run = fixture.judge(&["evidence", "replay", "--count", "10"]);
    assert_eq!(run.code, Some(0), "{}", run.err);
    assert_eq!(
        run.out,
        format!(
            concat!(
                "{} 2020-01-02 second\n        2 flagged: 0 statement changed, 2 only the code side\n          src/lib.rs#answer\n",
                "0 commits back (2020-01-02): 1 of 1 references exist\n",
                "\n1 of 2 commits ask for review; entries per such commit: median 2, most 2, all 2\n",
            ),
            second.get(..7).expect("a hash")
        )
    );
}

#[test]
fn evidence_replay_says_what_a_rulebook_without_evidence_lacks() {
    let fixture = Fixture::standard();
    fixture.rule("evidence.yaml", "capability: {spec: spec.md, pages: [handbook/p.md]}\n");
    let run = fixture.judge(&["evidence", "replay"]);
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("no evidence"), "{}", run.err);
}
