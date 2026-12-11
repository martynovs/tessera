use tessera_corpus::Source;
use tessera_review::{
    ClaimFinding, ClaimKind, ConfigError, Lock, Setup, check_claims, claim_refs, fingerprint, hash_of, hash_of_claim, moved_claims, review_claim, snapshot,
    stamp_claims,
};

use crate::support::{History, changed_code, changed_spec, project, sections};

const CLAIM: &str = "claims:\n  - {claim: Answers, book: [Answer, 'Answer / Quick', 'p.md / intro / Intro text.'], code: ['src/lib.rs#answer']}\n";

fn of_kind(findings: &[ClaimFinding], kind: ClaimKind) -> Vec<(ClaimKind, &str, &str)> {
    found(findings).into_iter().filter(|(found, _, _)| *found == kind).collect()
}

fn found(findings: &[ClaimFinding]) -> Vec<(ClaimKind, &str, &str)> {
    findings
        .iter()
        .map(|finding| (finding.kind, finding.claim.as_str(), finding.why.as_str()))
        .collect()
}

#[test]
fn claim_kind_is_said_in_one_word() {
    let words: Vec<&str> = [ClaimKind::Untied, ClaimKind::Gone, ClaimKind::Broken, ClaimKind::Unreviewed, ClaimKind::Moved]
        .into_iter()
        .map(ClaimKind::as_str)
        .collect();
    assert_eq!(words, ["untied", "gone", "broken", "unreviewed", "moved"]);
}

#[test]
fn setup_of_a_directory_has_its_spec_pages_and_claims() {
    let sections = sections(CLAIM);
    let setup = Setup::of(&sections).expect("a capability");
    assert_eq!((setup.spec, setup.pages.len(), setup.claims.len()), ("spec.md", 1, 1));
}

#[test]
fn setup_needs_exactly_one_capability() {
    let mut none = tessera_manifest::Sections::default();
    none.add(CLAIM, "d/one.yaml").expect("a valid file");
    assert!(matches!(Setup::of(&none).err(), Some(ConfigError::None("claims"))));
    let mut several = tessera_manifest::Sections::default();
    for file in ["a/one.yaml", "b/one.yaml"] {
        several.add("capability: {spec: s.md, pages: []}\n", file).expect("a valid file");
    }
    assert!(matches!(Setup::of(&several).err(), Some(ConfigError::Several)));
}

#[test]
fn claim_refs_gathers_code_model_and_test() {
    let sections = sections("claims:\n  - {claim: C, book: [A], code: [a], model: [b], test: [c]}\n");
    assert_eq!(claim_refs(&sections.claims[0]), ["a", "b", "c"]);
}

#[test]
fn hash_of_claim_covers_the_book_points_the_references_and_the_reason() {
    let sections = sections(CLAIM);
    let claim = &sections.claims[0];
    let parts = ["book:Answer", "book:Answer / Quick", "book:p.md / intro / Intro text.", "src/lib.rs#answer"];
    assert_eq!(hash_of_claim(claim), hash_of(&parts, None));
    let reasoned = self::sections("claims:\n  - {claim: C, book: [A], none: why}\n");
    assert_eq!(hash_of_claim(&reasoned.claims[0]), hash_of(&["book:A"], Some("why")));
}

#[test]
fn snapshot_has_the_text_of_each_point_and_the_points_it_cannot_find() {
    let sections = sections("claims:\n  - {claim: C, book: [Answer, Nothing], code: ['src/lib.rs#answer', 'src/lib.rs#gone']}\n");
    let setup = Setup::of(&sections).expect("a capability");
    let (now, errors) = snapshot(&project(), &setup, &sections.claims[0]);
    assert_eq!(now.book, [("Answer".to_owned(), "The node SHALL answer.".to_owned())]);
    assert_eq!(now.refs.len(), 1);
    assert_eq!(errors, ["no book point \"Nothing\"", "no gone in src/lib.rs"]);
}

#[test]
fn check_says_what_is_in_no_claim_and_what_was_never_accepted() {
    let sections = sections("claims:\n  - {claim: Answers, book: [Answer], code: ['src/lib.rs#answer']}\n");
    let setup = Setup::of(&sections).expect("a capability");
    let findings = check_claims(&project(), &setup, &Lock::default());
    assert_eq!(
        found(&findings),
        [
            (ClaimKind::Untied, "Answer / Quick", "in no claim"),
            (ClaimKind::Untied, "p.md / intro / Intro text.", "in no claim"),
            (ClaimKind::Unreviewed, "Answers", "never accepted"),
        ]
    );
}

#[test]
fn check_says_what_is_incomplete_gone_or_broken() {
    let sections = sections(concat!(
        "claims:\n",
        "  - {claim: Empty, book: [], none: why}\n",
        "  - {claim: Bare, book: [Answer]}\n",
        "  - {claim: Both, book: [Answer], code: ['src/lib.rs#answer'], none: why}\n",
        "  - {claim: Lost, book: [Nothing], none: why}\n",
        "  - {claim: Dangling, book: [Answer], code: ['src/lib.rs#gone']}\n",
    ));
    let setup = Setup::of(&sections).expect("a capability");
    let findings = check_claims(&project(), &setup, &Lock::default());
    let broken: Vec<(ClaimKind, &str, &str)> = found(&findings)
        .into_iter()
        .filter(|(kind, _, _)| *kind != ClaimKind::Untied && *kind != ClaimKind::Unreviewed)
        .collect();
    assert_eq!(
        broken,
        [
            (ClaimKind::Broken, "Empty", "no book point"),
            (ClaimKind::Broken, "Bare", "no code, model or test, and no reason"),
            (ClaimKind::Broken, "Both", "has references and says it has none"),
            (ClaimKind::Gone, "Lost", "no book point \"Nothing\""),
            (ClaimKind::Broken, "Dangling", "no gone in src/lib.rs"),
        ]
    );
}

/// The lock of a project in which every claim of the setup was accepted, as `old` had it.
fn accepted_in(old: &dyn Source, setup: &Setup<'_>) -> Lock {
    let names: Vec<String> = setup.claims.iter().map(|claim| claim.claim.clone()).collect();
    let (accepted, refused) = stamp_claims(old, setup, &names, Some("old"));
    assert!(refused.is_empty(), "{refused:?}");
    Lock {
        accepted: accepted.into_iter().collect(),
        ..Lock::default()
    }
}

const ONE: &str = "claims:\n  - {claim: C, book: [Answer], code: ['src/lib.rs#answer']}\n";

#[test]
fn check_finds_nothing_in_a_claim_accepted_as_it_stands() {
    let sections = sections(ONE);
    let setup = Setup::of(&sections).expect("a capability");
    let findings = check_claims(&project(), &setup, &accepted_in(&project(), &setup));
    assert!(
        of_kind(&findings, ClaimKind::Unreviewed).is_empty() && of_kind(&findings, ClaimKind::Moved).is_empty(),
        "{findings:?}"
    );
}

#[test]
fn check_says_a_claim_was_edited_after_it_was_accepted() {
    let sections = sections(ONE);
    let setup = Setup::of(&sections).expect("a capability");
    let mut lock = accepted_in(&project(), &setup);
    lock.accepted.get_mut("C").expect("accepted").identity = "stale".to_owned();
    let findings = check_claims(&project(), &setup, &lock);
    assert!(found(&findings).contains(&(
        ClaimKind::Unreviewed,
        "C",
        "its book points, references or reason were edited after it was accepted"
    )));
}

#[test]
fn check_says_which_points_moved_since_the_claim_was_accepted() {
    let sections = sections(ONE);
    let setup = Setup::of(&sections).expect("a capability");
    let findings = check_claims(&project(), &setup, &accepted_in(&changed_code(), &setup));
    assert_eq!(of_kind(&findings, ClaimKind::Moved), [(ClaimKind::Moved, "C", "src/lib.rs#answer")]);
    let findings = check_claims(&project(), &setup, &accepted_in(&changed_spec(), &setup));
    assert_eq!(of_kind(&findings, ClaimKind::Moved), [(ClaimKind::Moved, "C", "book: Answer")]);
}

#[test]
fn stamp_accepts_a_claim_whose_points_are_all_found() {
    let sections = sections("claims:\n  - {claim: Good, book: [Answer], code: ['src/lib.rs#answer']}\n  - {claim: Bad, book: [Nothing], none: why}\n");
    let setup = Setup::of(&sections).expect("a capability");
    let names = ["Good".to_owned(), "Bad".to_owned(), "Unknown".to_owned()];
    let (accepted, refused) = stamp_claims(&project(), &setup, &names, Some("abc123"));
    let good = accepted.get("Good").expect("accepted");
    assert_eq!(good.rev.as_deref(), Some("abc123"));
    assert_eq!(good.identity, hash_of_claim(&sections.claims[0]));
    assert_eq!(good.points.keys().map(String::as_str).collect::<Vec<_>>(), ["book:Answer", "src/lib.rs#answer"]);
    assert_eq!(good.points.get("book:Answer"), Some(&fingerprint("The node SHALL answer.")));
    assert_eq!(refused, ["Bad", "Unknown"]);
}

#[test]
fn review_shows_the_book_points_whole_and_only_what_moved() {
    let sections = sections(ONE);
    let setup = Setup::of(&sections).expect("a capability");
    let lock = accepted_in(&changed_code(), &setup);
    let history = History::default().with("old", changed_code());
    let read = review_claim(&project(), Some(&history), &setup, &sections.claims[0], &lock);
    assert_eq!(
        read,
        "## C\nbook: Answer\n   The node SHALL answer.\n-- src/lib.rs#answer\n   - x + 42\n   + x + 41"
    );
}

#[test]
fn review_says_the_old_text_is_not_available_without_the_commit_it_was_accepted_at() {
    let sections = sections(ONE);
    let setup = Setup::of(&sections).expect("a capability");
    let lock = accepted_in(&changed_code(), &setup);
    let read = review_claim(&project(), None, &setup, &sections.claims[0], &lock);
    assert!(
        read.ends_with("-- src/lib.rs#answer\n   moved since it was accepted; its old text is not available"),
        "{read}"
    );
    let elsewhere = History::default().with("old", project());
    let read = review_claim(&project(), Some(&elsewhere), &setup, &sections.claims[0], &lock);
    assert!(
        read.contains("its old text is not available"),
        "a commit that does not hold the accepted text: {read}"
    );
}

#[test]
fn review_of_a_claim_never_accepted_has_no_changes() {
    let sections = sections(CLAIM);
    let setup = Setup::of(&sections).expect("a capability");
    let read = review_claim(&project(), None, &setup, &sections.claims[0], &Lock::default());
    assert!(read.starts_with("## Answers\nbook: Answer\n   The node SHALL answer.\nbook: Answer / Quick"));
    assert!(!read.contains("\n-- "));
}

#[test]
fn review_cuts_a_long_book_point() {
    let spec = format!("## Requirement: Long\n{}\n", "word ".repeat(120));
    let mut sections = tessera_manifest::Sections::default();
    sections
        .add(
            "capability: {spec: spec.md, pages: []}\nclaims:\n  - {claim: C, book: [Long], none: why}\n",
            "d/one.yaml",
        )
        .expect("a valid file");
    let setup = Setup::of(&sections).expect("a capability");
    let project = tessera_corpus::MemorySource::new([("spec.md", spec.as_str())]);
    let read = review_claim(&project, None, &setup, &sections.claims[0], &Lock::default());
    assert!(read.ends_with(" …"));
}

#[test]
fn review_shows_the_old_and_new_lines_of_a_book_point_that_moved() {
    let sections = sections(ONE);
    let setup = Setup::of(&sections).expect("a capability");
    let lock = accepted_in(&changed_spec(), &setup);
    let history = History::default().with("old", changed_spec());
    let read = review_claim(&project(), Some(&history), &setup, &sections.claims[0], &lock);
    assert!(read.contains("-- book: Answer\n   - The node SHALL reply.\n   + The node SHALL answer."));
}

#[test]
fn moved_names_the_book_points_and_references_that_changed_between_two_versions() {
    let sections = sections("claims:\n  - {claim: C, book: [Answer], code: ['src/lib.rs#answer']}\n  - {claim: Same, book: ['Answer / Quick'], none: why}\n");
    let setup = Setup::of(&sections).expect("a capability");
    let by_code = moved_claims(&project(), &changed_code(), &setup);
    assert_eq!(by_code, [("C".to_owned(), Vec::new(), vec!["src/lib.rs#answer".to_owned()])]);
    let by_spec = moved_claims(&project(), &changed_spec(), &setup);
    assert_eq!(by_spec, [("C".to_owned(), vec!["Answer".to_owned()], Vec::new())]);
    assert_eq!(moved_claims(&project(), &project(), &setup).len(), 0);
}
