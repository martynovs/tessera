use tessera_review::{Config, accepted, current, moved, spec_units};

use crate::support::{History, changed_code, changed_spec, project, sections};

const EVIDENCE: &str = "evidence:\n  - {statement: Answer, code: ['src/lib.rs#answer', 'src/lib.rs#gone']}\n";

#[test]
fn current_has_the_statement_and_each_reference_that_resolves() {
    let sections = sections(EVIDENCE);
    let config = Config::of(&sections, "evidence").expect("a capability");
    let unit = spec_units("spec.md", crate::support::SPEC).remove(0);
    let (entry, errors) = current(&project(), &unit, &config.evidence[0]);
    assert_eq!(entry.text.as_deref(), Some("The node SHALL answer."));
    assert_eq!(entry.refs.len(), 1);
    assert_eq!(entry.refs[0].0, "src/lib.rs#answer");
    assert_eq!(errors, ["no gone in src/lib.rs"]);
}

#[test]
fn accepted_of_evidence_never_accepted_is_empty() {
    let sections = sections(EVIDENCE);
    let config = Config::of(&sections, "evidence").expect("a capability");
    let entry = accepted(&History::default(), &config, "Answer", &config.evidence[0]);
    assert!(entry.text.is_none());
    assert_eq!(entry.refs.len(), 0);
}

#[test]
fn accepted_reads_the_statement_and_references_at_the_commit() {
    let sections = sections("evidence:\n  - {statement: Answer, code: ['src/lib.rs#answer'], reviewed: {rev: old, hash: abc}}\n");
    let config = Config::of(&sections, "evidence").expect("a capability");
    let history = History::default().with("old", changed_spec());
    let entry = accepted(&history, &config, "Answer", &config.evidence[0]);
    assert_eq!(entry.text.as_deref(), Some("The node SHALL reply."));
    assert_eq!(entry.refs.len(), 1);
    assert!(entry.refs[0].1.is_some());
}

#[test]
fn accepted_keeps_a_reference_that_did_not_resolve_then_without_text() {
    let sections = sections("evidence:\n  - {statement: Answer, code: ['src/lib.rs#answer'], reviewed: {rev: nowhere, hash: abc}}\n");
    let config = Config::of(&sections, "evidence").expect("a capability");
    let entry = accepted(&History::default(), &config, "Answer", &config.evidence[0]);
    assert!(entry.text.is_none());
    assert_eq!(entry.refs, [("src/lib.rs#answer".to_owned(), None)]);
}

#[test]
fn moved_names_the_statement_and_the_references_that_changed() {
    let sections = sections("evidence:\n  - {statement: Answer, code: ['src/lib.rs#answer']}\n  - {statement: 'Answer / Quick', none: no code}\n");
    let config = Config::of(&sections, "evidence").expect("a capability");
    let code = moved(&project(), &changed_code(), &config);
    assert_eq!(code.len(), 1);
    assert_eq!(
        (code[0].id.as_str(), code[0].statement, code[0].refs.as_slice()),
        ("Answer", false, ["src/lib.rs#answer".to_owned()].as_slice())
    );
    let spec = moved(&project(), &changed_spec(), &config);
    assert_eq!(spec.len(), 1);
    assert!(spec[0].statement);
    assert_eq!(spec[0].refs.len(), 0);
}

#[test]
fn moved_is_empty_when_nothing_changed() {
    let sections = sections(EVIDENCE);
    let config = Config::of(&sections, "evidence").expect("a capability");
    assert_eq!(moved(&project(), &project(), &config).len(), 0);
}
