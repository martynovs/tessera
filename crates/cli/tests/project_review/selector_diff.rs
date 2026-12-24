use std::fs;

use serde_json::Value;

use super::{RULE, at, json, project};
use crate::support::Fixture;

#[test]
fn diff_compares_all_matches_of_a_selector_without_touching_unchanged_matches() {
    let fixture = project();
    let rule = RULE.replace(
        "    evidence: {file: src/lib.rs, item: answer}",
        "    evidence:\n      - {file: src/lib.rs, query: '(function_item) @function'}\n      - {file: src/stopped.rs, item: stopped}",
    );
    fixture.commit(
        &[
            ("rulebook/answer.yaml", &rule),
            ("src/lib.rs", "fn answer() -> u32 { 41 }\nfn unchanged() {}\nfn retired() {}\n"),
            ("src/stopped.rs", "fn stopped() {}\n"),
        ],
        "select three functions as evidence",
    );
    let accept = at(&fixture, &["accept", "--all", "--json"]);
    assert_eq!(accept.code, Some(0), "{} {}", accept.err, accept.out);
    let unchanged = at(&fixture, &["diff", "Node answers"]);
    assert_eq!(unchanged.code, Some(0), "{}", unchanged.err);
    assert_eq!(unchanged.out, "", "an accepted fact should have no diff");
    let changed_rule = rule.replace("{file: src/stopped.rs, item: stopped}", "{file: src/started.rs, item: started}");
    fixture.commit(
        &[
            ("src/lib.rs", "fn inserted() {}\nfn answer() -> u32 { 42 }\nfn unchanged() {}\n"),
            ("src/started.rs", "fn started() {}\n"),
            ("rulebook/answer.yaml", &changed_rule),
        ],
        "insert, change and retire functions",
    );
    let changed = at(&fixture, &["diff", "Node answers"]);
    assert_eq!(changed.code, Some(0), "{}", changed.err);
    assert!(changed.out.contains("+fn inserted() {}"), "{}", changed.out);
    assert!(changed.out.contains("-fn answer() -> u32 { 41 }"), "{}", changed.out);
    assert!(changed.out.contains("+fn answer() -> u32 { 42 }"), "{}", changed.out);
    assert!(changed.out.contains("-fn retired() {}"), "{}", changed.out);
    assert!(changed.out.contains("-fn stopped() {}"), "{}", changed.out);
    assert!(changed.out.contains("+fn started() {}"), "{}", changed.out);
    assert!(!changed.out.contains("fn unchanged"), "{}", changed.out);
}

#[test]
fn diff_anchors_on_whole_matches_before_comparing_individual_lines() {
    let fixture = project();
    let rule = RULE.replace(
        "    evidence: {file: src/lib.rs, item: answer}",
        "    evidence: {file: src/lib.rs, query: '(function_item) @function'}",
    );
    fixture.commit(
        &[
            ("rulebook/answer.yaml", &rule),
            (
                "src/lib.rs",
                "fn keep() {}\nfn retired() {\n    let a = 1;\n    let b = 2;\n    dbg!(a + b);\n}\n",
            ),
        ],
        "match a short function and a multiline function",
    );
    assert_eq!(at(&fixture, &["accept", "--all"]).code, Some(0));
    fixture.commit(
        &[(
            "src/lib.rs",
            "fn inserted() {\n    let a = 1;\n    let b = 2;\n    dbg!(a + b);\n}\nfn keep() {}\n",
        )],
        "replace the multiline function on the other side of the unchanged function",
    );
    let changed = at(&fixture, &["diff", "Node answers"]);
    assert_eq!(changed.code, Some(0), "{}", changed.err);
    assert!(
        changed.out.contains("-fn retired() {") && changed.out.contains("+fn inserted() {"),
        "{}",
        changed.out
    );
    assert!(!changed.out.contains("fn keep()"), "{}", changed.out);
}

#[test]
fn diff_preserves_match_boundaries_and_line_endings() {
    let fixture = Fixture::empty();
    let rule = r"
facts:
  - name: Two blocks
    source: {file: sample.md, take: '(?m)^a(?:\nb)?|^b'}
    evidence: {file: sample.md, take: 'role:'}
  - name: Lines with endings
    source: {file: sample.md, take: '(?m)^text [^\n]+\n'}
  - name: Shared source and evidence
    source: {file: sample.md, take: '(?m)^role: [a-z]+'}
    evidence: {file: sample.md, take: '(?m)^role: [a-z]+'}
";
    fixture.commit(
        &[("rulebook/facts.yaml", rule), ("sample.md", "a\nskip\nb\ntext kept\ntext retired\nrole: old\n")],
        "select distinct blocks, lines, and citation roles",
    );
    assert_eq!(at(&fixture, &["accept", "--all"]).code, Some(0));
    fixture.commit(&[("sample.md", "a\nb\ntext kept\nrole: new\n")], "join blocks and remove a line");
    let joined = at(&fixture, &["diff", "Two blocks"]);
    assert_eq!(joined.code, Some(0), "{}", joined.err);
    assert!(joined.out.contains("+b") && joined.out.contains("-b"), "{}", joined.out);
    let review = at(&fixture, &["review", "Two blocks", "--json"]);
    assert_eq!(review.code, Some(0), "{}", review.err);
    assert!(
        review.out.contains(" changed"),
        "a change in match boundaries should reopen review: {}",
        review.out
    );
    let lock_path = fixture.project().join("rulebook/review.lock");
    let mut legacy = json(&fs::read_to_string(&lock_path).expect("lock"));
    legacy_place(
        &mut legacy,
        "Two blocks",
        r"source sample.md (?m)^a(?:\nb)?|^b",
        tessera_review::fingerprint("a\nb"),
    );
    fs::write(&lock_path, serde_json::to_string(&legacy).expect("legacy JSON")).expect("legacy lock");
    let review = at(&fixture, &["review", "Two blocks", "--json"]);
    assert_eq!(review.code, Some(0), "{}", review.err);
    assert!(
        review.out.contains(" changed") && !review.out.contains("could not be recovered"),
        "{}",
        review.out
    );
    assert_eq!(json(&fs::read_to_string(&lock_path).expect("lock")), legacy);

    let line = at(&fixture, &["diff", "Lines with endings"]);
    assert_eq!(line.code, Some(0), "{}", line.err);
    assert!(line.out.contains("-text retired\n"), "{}", line.out);
    assert!(
        !line.out.contains("text kept") && !line.out.lines().any(|line| line == "-" || line == "+"),
        "{}",
        line.out
    );
    let roles = at(&fixture, &["diff", "Shared source and evidence"]);
    assert_eq!(roles.code, Some(0), "{}", roles.err);
    assert_eq!(roles.out.matches("-role: old").count(), 2, "{}", roles.out);
    assert_eq!(roles.out.matches("+role: new").count(), 2, "{}", roles.out);
}

fn legacy_place(lock: &mut Value, fact: &str, label: &str, digest: String) {
    let places = lock
        .pointer_mut(&format!("/facts/{fact}/places"))
        .and_then(Value::as_object_mut)
        .expect("fact selectors");
    places.retain(|key, _| !key.starts_with(&format!("{label} [selector:")));
    places.insert(label.to_owned(), Value::String(digest));
}

fn has_match_aware_evidence(lock: &Value) -> bool {
    lock.pointer("/facts/Node answers/places")
        .and_then(Value::as_object)
        .expect("fact selectors")
        .iter()
        .any(|(key, digest)| key.starts_with("evidence src/lib.rs answer [selector:") && digest.as_str().is_some_and(|hash| hash.starts_with("matches:")))
}

#[test]
fn check_keeps_existing_lock_fingerprints_and_accept_writes_match_aware_ones() {
    let fixture = project();
    let original = "fn answer() {}";
    fixture.commit(&[("src/lib.rs", original)], "simplify the accepted function");
    assert_eq!(at(&fixture, &["accept", "--all"]).code, Some(0));
    let path = fixture.project().join("rulebook/review.lock");
    let mut lock = json(&fs::read_to_string(&path).expect("lock"));
    legacy_place(&mut lock, "Node answers", "evidence src/lib.rs answer", tessera_review::fingerprint(original));
    fs::write(&path, serde_json::to_string(&lock).expect("legacy lock JSON")).expect("legacy lock");
    let unchanged = at(&fixture, &["check", "--json"]);
    assert_eq!(unchanged.code, Some(0), "{} {}", unchanged.err, unchanged.out);
    let accepted = at(&fixture, &["accept", "Node answers", "--json"]);
    assert_eq!(accepted.code, Some(0), "{} {}", accepted.err, accepted.out);
    let updated = json(&fs::read_to_string(&path).expect("lock"));
    assert_eq!(updated["facts"]["Node answers"]["rev"], lock["facts"]["Node answers"]["rev"]);
    assert!(has_match_aware_evidence(&updated));

    let rev = fixture.commit(&[("src/lib.rs", "fn answer() -> u8 { 1 }")], "change the accepted function");
    let accepted = at(&fixture, &["accept", "Node answers", "--json"]);
    assert_eq!(accepted.code, Some(0), "{} {}", accepted.err, accepted.out);
    let updated = json(&fs::read_to_string(&path).expect("lock"));
    assert_eq!(updated["facts"]["Node answers"]["rev"], rev);
    assert!(has_match_aware_evidence(&updated));
}

#[test]
fn check_reopens_a_legacy_fact_whose_accepted_revision_is_missing() {
    let fixture = project();
    assert_eq!(at(&fixture, &["accept", "--all"]).code, Some(0));
    let path = fixture.project().join("rulebook/review.lock");
    let mut lock = json(&fs::read_to_string(&path).expect("lock"));
    legacy_place(&mut lock, "Node answers", "evidence src/lib.rs answer", "deadbeef".to_owned());
    for revision in [fixture.head(), "missing-revision".to_owned()] {
        *lock.pointer_mut("/facts/Node answers/rev").expect("revision") = Value::String(revision);
        fs::write(&path, serde_json::to_string(&lock).expect("legacy lock JSON")).expect("legacy lock");
        let checked = at(&fixture, &["check", "--json"]);
        assert_eq!(checked.code, Some(1), "{} {}", checked.err, checked.out);
        assert!(checked.out.contains("accepted matches could not be recovered from Git"), "{}", checked.out);
    }
    assert_eq!(at(&fixture, &["accept", "Node answers"]).code, Some(0));
    let checked = at(&fixture, &["check", "--json"]);
    assert_eq!(checked.code, Some(0), "{} {}", checked.err, checked.out);
}

#[test]
fn review_and_diff_distinguish_selectors_with_the_same_item_label() {
    let fixture = Fixture::empty();
    let rule = r#"
facts:
  - name: Two selectors on one item
    source:
      - file: sample.md
        item: Shared
        take: '^A (?<value>[a-z]+)'
        give: "$value"
      - file: sample.md
        item: Shared
        take: '^B (?<value>[a-z]+)'
        give: "$value"
"#;
    fixture.commit(
        &[("rulebook/facts.yaml", rule), ("sample.md", "## Shared\n\nA a\nB b\nB c\n")],
        "distribute text across two selectors",
    );
    assert_eq!(at(&fixture, &["accept", "--all"]).code, Some(0));
    fixture.commit(
        &[("sample.md", "## Shared\n\nA a\nA b\nB c\n")],
        "move one selection without changing the combined text",
    );
    let review = at(&fixture, &["review", "Two selectors on one item", "--json"]);
    assert_eq!(review.code, Some(0), "{}", review.err);
    assert_eq!(json(&review.out)["changed"].as_array().expect("changes").len(), 2);
    let diff = at(&fixture, &["diff", "Two selectors on one item"]);
    assert_eq!(diff.code, Some(0), "{}", diff.err);
    assert!(diff.out.contains("+b") && diff.out.contains("-b"), "{}", diff.out);
}

#[test]
fn diff_shows_only_yaml_when_a_selector_edit_keeps_the_same_matches() {
    let fixture = project();
    let place = "{file: src/lib.rs, query: '(function_item) @function'}";
    let original = RULE.replace("{file: src/lib.rs, item: answer}", place);
    fixture.commit(&[("rulebook/answer.yaml", &original)], "cite a function with a query");
    assert_eq!(at(&fixture, &["accept", "--all"]).code, Some(0));
    let list = original.replace(place, "{file: src/lib.rs, query: ['(function_item) @function']}");
    fixture.commit(&[("rulebook/answer.yaml", &list)], "write an equivalent query as a list");
    let diff = at(&fixture, &["diff", "Node answers"]);
    assert_eq!(diff.code, Some(0), "{}", diff.err);
    assert!(diff.out.contains("--- rulebook/answer.yaml"), "{}", diff.out);
    assert!(!diff.out.contains("--- src/lib.rs"), "{}", diff.out);
}

#[test]
fn diff_shows_no_code_changes_when_two_selectors_become_identical() {
    let fixture = project();
    let original = RULE.replace(
        "    evidence: {file: src/lib.rs, item: answer}",
        "    evidence:\n      - {file: src/lib.rs, item: answer}\n      - {file: src/lib.rs, query: '(function_item) @function'}",
    );
    fixture.commit(
        &[("rulebook/answer.yaml", &original), ("src/lib.rs", "fn answer() {}\n")],
        "cite one function two ways",
    );
    assert_eq!(at(&fixture, &["accept", "--all"]).code, Some(0));
    let repeated = original.replace("{file: src/lib.rs, query: '(function_item) @function'}", "{file: src/lib.rs, item: answer}");
    fixture.commit(&[("rulebook/answer.yaml", &repeated)], "replace the query with the same item");
    let diff = at(&fixture, &["diff", "Node answers"]);
    assert_eq!(diff.code, Some(0), "{}", diff.err);
    assert!(diff.out.contains("--- rulebook/answer.yaml"), "{}", diff.out);
    assert!(!diff.out.contains("--- src/lib.rs"), "{}", diff.out);
}

#[test]
fn check_does_not_accept_additional_places_recovered_from_git() {
    let fixture = project();
    let rule = RULE.replace("{file: src/lib.rs, item: answer}", "{files: 'src/*.rs', query: '(function_item) @function'}");
    fixture.commit(
        &[
            ("rulebook/answer.yaml", &rule),
            ("src/lib.rs", "fn answer() {}"),
            ("src/retry.rs", "fn retry() {}"),
        ],
        "match two evidence files in the accepted commit",
    );
    assert_eq!(at(&fixture, &["accept", "--all"]).code, Some(0));
    let path = fixture.project().join("rulebook/review.lock");
    let mut lock = json(&fs::read_to_string(&path).expect("lock"));
    let places = lock
        .pointer_mut("/facts/Node answers/places")
        .and_then(Value::as_object_mut)
        .expect("evidence fingerprints");
    places.retain(|key, _| !key.starts_with("evidence src/retry.rs "));
    legacy_place(
        &mut lock,
        "Node answers",
        "evidence src/lib.rs (function_item) @function",
        tessera_review::fingerprint("fn answer() {}"),
    );
    fs::write(&path, serde_json::to_string(&lock).expect("legacy JSON")).expect("legacy lock");
    let checked = at(&fixture, &["check", "--json"]);
    assert_eq!(checked.code, Some(1), "{} {}", checked.err, checked.out);
    assert!(checked.out.contains("accepted matches could not be recovered from Git"), "{}", checked.out);
    assert_eq!(json(&fs::read_to_string(&path).expect("lock")), lock);
}

#[test]
fn diff_reports_inserted_and_removed_empty_matches() {
    let fixture = Fixture::empty();
    let rule = "facts:\n  - name: Positions\n    source: {file: sample.md, take: '(?=marker)'}\n";
    fixture.commit(&[("rulebook/facts.yaml", rule), ("sample.md", "marker marker")], "select two empty matches");
    assert_eq!(at(&fixture, &["accept", "--all"]).code, Some(0));
    fixture.commit(&[("sample.md", "marker")], "remove a match");
    let fewer = at(&fixture, &["diff", "Positions"]);
    assert_eq!(fewer.code, Some(0), "{}", fewer.err);
    assert!(fewer.err.contains("sample.md: removed an empty match"), "{}", fewer.err);
    fixture.commit(&[("sample.md", "marker marker marker")], "add a match above the accepted count");
    let more = at(&fixture, &["diff", "Positions"]);
    assert_eq!(more.code, Some(0), "{}", more.err);
    assert!(more.err.contains("sample.md: added an empty match"), "{}", more.err);
}
