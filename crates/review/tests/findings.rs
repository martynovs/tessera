use tessera_manifest::Shape;
use tessera_review::{Config, Finding, Kind, check_evidence, hash_of};

use crate::support::{History, changed_code, project, sections};

const SHAPES: &str = r#"
shapes:
  - shape: StatementIsTied
    on: {class: Statement}
    must:
      - message: "a statement nothing is evidence for"
        select: |
          SELECT $this WHERE { $this rx:inSpec true . FILTER NOT EXISTS { $this rx:tied true } }
  - shape: EvidenceNamesAStatement
    on: {class: Statement}
    must:
      - message: "evidence for a statement that is not there"
        select: |
          SELECT $this WHERE { $this rx:tied true . FILTER NOT EXISTS { $this rx:inSpec true } }
  - shape: CitedItemResolves
    on: {class: CitedItem}
    must:
      - message: "a reference that does not resolve"
        select: |
          SELECT $this ?value WHERE { $this rx:resolves false ; rx:error ?value }
  - shape: CitedItemUnchanged
    on: {class: CitedItem}
    must:
      - message: "the cited item changed"
        select: |
          SELECT $this WHERE { $this rx:text ?now ; rx:textThen ?then . FILTER(?now != ?then) }
"#;

fn found(findings: &[Finding]) -> Vec<(Kind, &str, &str)> {
    findings
        .iter()
        .map(|finding| (finding.kind, finding.id.as_str(), finding.why.as_str()))
        .collect()
}

fn shapes(sections: &tessera_manifest::Sections) -> Vec<&Shape> {
    sections.shapes.iter().collect()
}

#[test]
fn kind_is_said_in_one_word() {
    let words: Vec<&str> = [
        Kind::Untied,
        Kind::Gone,
        Kind::Broken,
        Kind::Unreviewed,
        Kind::Statement,
        Kind::Reference,
        Kind::Excerpt,
    ]
    .into_iter()
    .map(Kind::as_str)
    .collect();
    assert_eq!(words, ["untied", "gone", "broken", "unreviewed", "statement", "reference", "excerpt"]);
}

#[test]
fn check_says_what_is_untied_gone_and_broken_sorted_by_statement() {
    let sections = sections(&format!(
        "evidence:\n  - {{statement: Answer, code: ['src/lib.rs#answer', 'src/lib.rs#gone']}}\n  - {{statement: Ghost, none: no code}}\n{SHAPES}"
    ));
    let config = Config::of(&sections, "evidence").expect("a capability");
    let findings = check_evidence(&project(), &History::default(), &config, &shapes(&sections)).expect("shapes that run");
    assert_eq!(
        found(&findings),
        [
            (Kind::Broken, "Answer", "no gone in src/lib.rs"),
            (Kind::Untied, "Answer / Quick", "spec.md:4"),
            (Kind::Gone, "Ghost", "evidence for a statement that is not there"),
            (Kind::Untied, "p.md / intro / Intro text.", "handbook/p.md:1"),
        ]
    );
}

#[test]
fn check_says_which_cited_item_changed_since_the_evidence_was_accepted() {
    let hash = hash_of(&["src/lib.rs#answer"], None);
    let sections = sections(&format!(
        "evidence:\n  - {{statement: Answer, code: ['src/lib.rs#answer'], reviewed: {{rev: old, hash: '{hash}'}}}}\n{SHAPES}"
    ));
    let config = Config::of(&sections, "evidence").expect("a capability");
    let history = History::default().with("old", changed_code());
    let findings = check_evidence(&project(), &history, &config, &shapes(&sections)).expect("shapes that run");
    assert!(found(&findings).contains(&(Kind::Reference, "Answer", "src/lib.rs#answer changed")));
}

#[test]
fn check_does_not_compare_with_the_past_once_the_evidence_was_edited() {
    let sections = sections(&format!(
        "evidence:\n  - {{statement: Answer, code: ['src/lib.rs#answer'], reviewed: {{rev: old, hash: stale}}}}\n{SHAPES}"
    ));
    let config = Config::of(&sections, "evidence").expect("a capability");
    let history = History::default().with("old", changed_code());
    let findings = check_evidence(&project(), &history, &config, &shapes(&sections)).expect("shapes that run");
    assert!(found(&findings).iter().all(|(kind, _, _)| *kind != Kind::Reference));
}

#[test]
fn check_reports_a_shape_that_does_not_run() {
    let sections =
        sections("shapes:\n  - shape: Broken\n    on: {class: Statement}\n    must:\n      - {message: m, select: 'SELECT $this WHERE { nonsense'}\n");
    let config = Config::of(&sections, "evidence").expect("a capability");
    check_evidence(&project(), &History::default(), &config, &shapes(&sections)).expect_err("a shape that does not run");
}

const MORE_SHAPES: &str = r#"
shapes:
  - shape: StatementIsAccepted
    on: {class: Statement}
    must:
      - message: "evidence never accepted"
        select: |
          SELECT $this WHERE { $this rx:tied true . FILTER NOT EXISTS { $this rx:accepted ?rev } }
  - shape: ExcerptsAreCurrent
    on: {class: Statement}
    must:
      - message: "the excerpt is out of date"
        select: |
          SELECT $this WHERE { $this rx:saysOk false }
  - shape: WatchedTextIsShown
    on: {class: CitedItem}
    must:
      - message: "the watched text is not shown"
        select: |
          SELECT $this WHERE { $this rx:watchOk false }
  - shape: StatementUnchanged
    on: {class: Statement}
    must:
      - message: "the statement changed"
        select: |
          SELECT $this WHERE { $this rx:text ?now ; rx:textThen ?then . FILTER(?now != ?then) }
"#;

#[test]
fn check_tells_the_other_shapes_apart_by_name() {
    let unaccepted = sections(&format!("evidence:\n  - {{statement: Answer, code: ['src/lib.rs#answer']}}\n{MORE_SHAPES}"));
    let config = Config::of(&unaccepted, "evidence").expect("a capability");
    let findings = check_evidence(&project(), &History::default(), &config, &shapes(&unaccepted)).expect("shapes that run");
    let kinds: Vec<(Kind, &str)> = findings.iter().map(|finding| (finding.kind, finding.id.as_str())).collect();
    assert!(kinds.contains(&(Kind::Unreviewed, "Answer")));
    assert_eq!(kinds.iter().filter(|found| **found == (Kind::Excerpt, "Answer")).count(), 2);

    let hash = hash_of(&["src/lib.rs#answer"], None);
    let accepted = sections(&format!(
        "evidence:\n  - {{statement: Answer, code: ['src/lib.rs#answer'], reviewed: {{rev: old, hash: '{hash}'}}}}\n{MORE_SHAPES}"
    ));
    let config = Config::of(&accepted, "evidence").expect("a capability");
    let history = History::default().with("old", crate::support::changed_spec());
    let findings = check_evidence(&project(), &history, &config, &shapes(&accepted)).expect("shapes that run");
    assert!(findings.iter().any(|finding| finding.kind == Kind::Statement && finding.id == "Answer"));
}
