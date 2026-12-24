use std::collections::HashMap;

use tessera_manifest::Reviewed;
use tessera_review::{Config, annotate, hash_of, patch_reviewed, refs_of, stamp};

use crate::support::{project, sections};

const EVIDENCE: &str = concat!(
    "evidence:\n",
    "  - statement: Answer\n",
    "    code: ['src/lib.rs#answer']\n",
    "  - statement: Answer / Quick\n",
    "    none: nothing to point at\n",
    "  - statement: Answer / Gone\n",
    "    says: an old excerpt\n",
    "    test: [{at: 'src/lib.rs#answer', shows: 'x + 41'}]\n",
);

#[test]
fn annotate_writes_what_the_book_and_the_code_say() {
    let sections = sections(EVIDENCE);
    let config = Config::of(&sections, "evidence").expect("a capability");
    let expected = concat!(
        "# head\n",
        "capability:\n  spec: spec.md\n  pages: [handbook/p.md]\n\n",
        "evidence:\n",
        "  - statement: \"Answer\"\n",
        "    says: \"The node SHALL answer.\"\n",
        "    code:\n",
        "      - at: \"src/lib.rs#answer\"\n",
        "        watches: \"pub fn answer() -> u32 {  (+2 lines)\"\n",
        "\n",
        "  - statement: \"Answer / Quick\"\n",
        "    says: \"WHEN asked THEN answered\"\n",
        "    none: \"nothing to point at\"\n",
        "\n",
        "  - statement: \"Answer / Gone\"\n",
        "    says: \"an old excerpt\"\n",
        "    test:\n",
        "      - at: \"src/lib.rs#answer\"\n",
        "        shows: \"x + 41\"\n",
    );
    assert_eq!(annotate(&project(), &config, "# head\n\n"), expected);
}

#[test]
fn annotate_without_a_head_starts_at_the_capability() {
    let sections = sections("evidence:\n  - {statement: Answer, none: x, reviewed: {rev: abc, hash: def}}\n");
    let config = Config::of(&sections, "evidence").expect("a capability");
    let text = annotate(&project(), &config, "");
    assert!(text.starts_with("capability:\n"));
    assert!(text.contains("    reviewed: {rev: \"abc\", hash: \"def\"}\n"));
}

#[test]
fn stamp_accepts_evidence_that_resolves_with_the_hash_of_what_it_points_at() {
    let sections = sections(EVIDENCE);
    let config = Config::of(&sections, "evidence").expect("a capability");
    let ids = ["Answer".to_owned(), "Answer / Quick".to_owned()];
    let (marks, refused) = stamp(&project(), &config, &ids, "abc123");
    assert_eq!(refused.len(), 0);
    let evidence = &config.evidence[0];
    assert_eq!(
        marks.get("Answer"),
        Some(&Reviewed {
            rev: "abc123".to_owned(),
            hash: hash_of(&refs_of(evidence), None)
        })
    );
    assert_eq!(
        marks.get("Answer / Quick").map(|mark| mark.hash.clone()),
        Some(hash_of::<&str>(&[], Some("nothing to point at")))
    );
}

#[test]
fn stamp_refuses_a_statement_that_is_unknown_or_whose_reference_does_not_resolve() {
    let sections = sections("evidence:\n  - {statement: Answer, code: ['src/lib.rs#gone']}\n");
    let config = Config::of(&sections, "evidence").expect("a capability");
    let ids = ["Answer".to_owned(), "Nothing".to_owned()];
    let (marks, refused) = stamp(&project(), &config, &ids, "abc123");
    assert_eq!(marks.len(), 0);
    assert_eq!(refused, ids);
}

fn marks(entries: &[(&str, &str)]) -> HashMap<String, Reviewed> {
    entries
        .iter()
        .map(|(name, hash)| {
            (
                (*name).to_owned(),
                Reviewed {
                    rev: "r1".to_owned(),
                    hash: (*hash).to_owned(),
                },
            )
        })
        .collect()
}

#[test]
fn patch_reviewed_writes_a_mark_under_the_entry_and_changes_nothing_else() {
    let text = "# top\nevidence:\n  - statement: one\n    code: [a]\n\n  # about two\n  - statement: two\n    none: x\n";
    let patched = patch_reviewed(text, "statement", &marks(&[("one", "h1")]));
    let expected =
        "# top\nevidence:\n  - statement: one\n    reviewed: {rev: \"r1\", hash: \"h1\"}\n    code: [a]\n\n  # about two\n  - statement: two\n    none: x\n";
    assert_eq!(patched, expected);
}

#[test]
fn patch_reviewed_replaces_an_old_mark_and_keeps_one_it_has_no_new_mark_for() {
    let text = concat!(
        "  - statement: one\n    reviewed: {rev: \"old\", hash: \"h0\"}\n    code: [a]\n",
        "  - statement: two\n    reviewed: {rev: \"old\", hash: \"h2\"}\n    none: x\n"
    );
    let patched = patch_reviewed(text, "statement", &marks(&[("one", "h1")]));
    let expected = concat!(
        "  - statement: one\n    reviewed: {rev: \"r1\", hash: \"h1\"}\n    code: [a]\n",
        "  - statement: two\n    reviewed: {rev: \"old\", hash: \"h2\"}\n    none: x\n"
    );
    assert_eq!(patched, expected);
}

#[test]
fn patch_reviewed_reads_a_quoted_name_and_a_claim_key() {
    let text = "claims:\n  - claim: \"a: b\"\n    book: [x]\n";
    let patched = patch_reviewed(text, "claim", &marks(&[("a: b", "h")]));
    assert_eq!(
        patched,
        "claims:\n  - claim: \"a: b\"\n    reviewed: {rev: \"r1\", hash: \"h\"}\n    book: [x]\n"
    );
}

#[test]
fn patch_reviewed_leaves_a_file_alone_that_names_none_of_the_marks() {
    let text = "evidence:\n  - statement: one\n    code: [a]\n";
    assert_eq!(patch_reviewed(text, "statement", &marks(&[("other", "h")])), text);
    assert_eq!(patch_reviewed(text, "statement", &HashMap::new()), text);
}

#[test]
fn patch_reviewed_keeps_the_comments_after_the_last_field_out_of_the_entry() {
    let text = "  - statement: one\n    code: [a]\n    # trailing\n\n# next section\n  - statement: two\n    none: x\n";
    let patched = patch_reviewed(text, "statement", &marks(&[("two", "h2")]));
    assert_eq!(
        patched,
        "  - statement: one\n    code: [a]\n    # trailing\n\n# next section\n  - statement: two\n    reviewed: {rev: \"r1\", hash: \"h2\"}\n    none: x\n"
    );
}
