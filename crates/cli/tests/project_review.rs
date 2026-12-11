use std::fs;

use serde_json::Value;

use crate::support::{Fixture, LIB, SPEC as PUBLIC_ANSWER, run};

mod selector_diff;

const RULE: &str = r#"
requirements:
  - id: answer
    file: spec.md
    query: '((section) @req (#match? @req "^## Requirement: Answer"))'
    except:
      - query: '((section) @scenario (#match? @scenario "^### Scenario: "))'
        reason: The answer scenario is not part of this statement.
  - files: spec.md
    query: '((section) @req (#match? @req "^## Requirement: "))'
facts:
  - name: Node answers
    requirement: answer
    statements: "`node` must `answer`"
    evidence: {file: src/lib.rs, item: answer}
"#;

fn at(fixture: &Fixture, args: &[&str]) -> crate::support::Run {
    let project = fixture.project();
    let rulebook = project.join("rulebook");
    let mut args = args.to_vec();
    if matches!(args.first(), Some(&("check" | "mutants"))) && !args.contains(&"--cache") {
        args.push("--no-cache");
    }
    args.extend([
        "--project",
        project.to_str().expect("project path"),
        "--rulebook",
        rulebook.to_str().expect("rulebook path"),
    ]);
    run(&args)
}

fn project() -> Fixture {
    let fixture = Fixture::empty();
    fixture.commit(&[("spec.md", PUBLIC_ANSWER), ("src/lib.rs", LIB), ("rulebook/answer.yaml", RULE)], "baseline");
    fixture
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).expect("command printed JSON")
}

fn cached_blobs(cache: &std::path::Path) -> Vec<String> {
    let version = fs::read_dir(cache).expect("cache").next().expect("tool cache").expect("tool cache entry");
    let mut keys: Vec<String> = fs::read_dir(version.path().join("bl"))
        .expect("blob cache")
        .map(|entry| entry.expect("cached blob").file_name().to_string_lossy().into_owned())
        .collect();
    keys.sort();
    keys
}

#[test]
fn check_and_review_reuse_the_blobs_seeded_by_acceptance() {
    let fixture = project();
    let dir = fixture.cache();
    let cache = dir.to_str().expect("cache path");
    assert_eq!(at(&fixture, &["accept", "--all", "--cache", cache]).code, Some(0));
    let accepted = cached_blobs(&dir);
    assert_eq!(accepted.len(), 3, "{accepted:?}");
    fixture.commit(&[("unrelated.md", "An unrelated document.\n")], "add unrelated document");
    assert_eq!(at(&fixture, &["check", "--cache", cache]).code, Some(0));
    assert_eq!(cached_blobs(&dir), accepted);
    fixture.commit(&[("src/lib.rs", &LIB.replace("x + 41", "x + 42"))], "change the answer");
    let review = at(&fixture, &["review", "--json", "--cache", cache]);
    assert_eq!(review.code, Some(0), "{}", review.err);
    assert!(review.out.contains("evidence src/lib.rs answer changed"), "{}", review.out);
    assert_eq!(cached_blobs(&dir).len(), accepted.len() + 1);
}

#[test]
fn check_reports_each_missing_fact_source_and_evidence_place() {
    let fixture = project();
    let rule = r#"
facts:
  - name: Node answers
    source:
      - file: missing.md
      - files: spec.md
        take: 'never written'
    evidence:
      - file: src/lib.rs
        item: missing_function
      - file: src/lib.rs
        query: '((function_item name: (identifier) @n) (#eq? @n "absent"))'
"#;
    fixture.commit(&[("rulebook/answer.yaml", rule)], "declare unresolved fact places");
    let result = at(&fixture, &["check", "--json"]);
    assert_eq!(result.code, Some(1), "{} {}", result.err, result.out);
    let report = json(&result.out);
    let missing: Vec<_> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["kind"] == "gone")
        .map(|finding| finding["message"].as_str().expect("message"))
        .collect();
    assert_eq!(missing.len(), 4, "{missing:?}");
    assert!(missing.contains(&"Node answers: the file matched nothing in missing.md"));
    assert!(missing.contains(&"Node answers: never written matched nothing in the selected files"));
    assert!(missing.contains(&"Node answers: missing_function matched nothing in src/lib.rs"));
    assert!(
        missing
            .iter()
            .any(|message| message.contains("absent") && message.ends_with("matched nothing in src/lib.rs"))
    );
}

#[test]
fn requirements_lists_the_exact_text_after_exceptions() {
    let fixture = project();
    let listed = at(&fixture, &["requirements", "answer", "--json"]);
    assert_eq!(listed.code, Some(0), "{}", listed.err);
    assert_eq!(
        json(&listed.out)["requirements"][0]["text"],
        "## Requirement: Answer\nThe node SHALL answer.\n\n"
    );
    let toon = at(&fixture, &["requirements"]);
    assert_eq!(toon.code, Some(0));
    assert!(toon.out.contains("requirements[1]"), "{}", toon.out);
}

#[test]
fn check_review_and_diff_distinguish_accepted_and_changed_content() {
    let fixture = project();
    let first = fixture.head();
    let accepted = at(&fixture, &["accept", "--all", "--json"]);
    assert_eq!(accepted.code, Some(0), "{} {}", accepted.err, accepted.out);
    assert_eq!(json(&accepted.out)["accepted"], serde_json::json!(["answer", "Node answers"]));
    let unchanged = at(&fixture, &["check", "--json"]);
    assert_eq!(unchanged.code, Some(0), "{} {}", unchanged.err, unchanged.out);
    fixture.commit(
        &[
            ("spec.md", &PUBLIC_ANSWER.replace("node SHALL answer", "node SHALL answer promptly")),
            ("src/lib.rs", &LIB.replace("x + 41", "x + 42")),
        ],
        "update answer",
    );
    let review = at(&fixture, &["review", "--json"]);
    assert_eq!(review.code, Some(0), "{}", review.err);
    assert!(review.out.contains("requirement text changed"), "{}", review.out);
    assert!(review.out.contains("evidence src/lib.rs answer changed"), "{}", review.out);
    assert!(!review.out.contains("@@"));
    let req_diff = at(&fixture, &["diff", "answer"]);
    assert_eq!(req_diff.code, Some(0), "{}", req_diff.err);
    assert!(req_diff.out.contains("+The node SHALL answer promptly."), "{}", req_diff.out);
    let code_diff = at(&fixture, &["diff", "Node answers"]);
    assert_eq!(code_diff.code, Some(0), "{}", code_diff.err);
    assert!(code_diff.out.contains("+    x + 42"), "{}", code_diff.out);
    let partial = at(&fixture, &["accept", "answer", "--json"]);
    assert_eq!(partial.code, Some(0), "{}", partial.err);
    let lock = json(&fs::read_to_string(fixture.project().join("rulebook/review.lock")).expect("lock"));
    assert_eq!(lock["latest_accepted_rev"], first);
    assert_eq!(lock["requirements"]["answer"]["rev"], fixture.head());
    assert_eq!(lock["facts"]["Node answers"]["rev"], first);
}

#[test]
fn accept_skips_dirty_evidence_but_accepts_the_unaffected_requirement() {
    let fixture = project();
    fs::write(fixture.project().join("src/lib.rs"), LIB.replace("x + 41", "x + 42")).expect("working-tree edit");
    let accepted = at(&fixture, &["accept", "--all", "--json"]);
    assert_eq!(accepted.code, Some(1), "{} {}", accepted.err, accepted.out);
    let report = json(&accepted.out);
    assert_eq!(report["accepted"], serde_json::json!(["answer"]));
    assert_eq!(report["skipped"][0]["place"], "src/lib.rs");
}

const GRAPH: &str = r"
entities:
  - entity: Recipe
    files: justfile
    query: '(recipe_header name: (identifier) @recipe)'
    give: '$recipe'
    set: {name: '$recipe'}
links:
  - files: justfile
    query: '(recipe_header name: (identifier) @recipe (dependencies (dependency name: (identifier) @dependency)))'
    statements: '`Recipe:$recipe` `depends on` `Recipe:$dependency`'
constraints:
  - name: RecipeDependenciesAreAcyclic
    entities: Recipe
    props: name
    must:
      - acyclic: depends on
        message: a recipe depends on itself
mutants:
  - checks: [RecipeDependenciesAreAcyclic]
    file: justfile
    find: 'crap:'
    replace: 'crap: coverage'
";

#[test]
fn check_and_mutants_follow_links_and_find_recipe_cycles() {
    let fixture = Fixture::empty();
    fixture.commit(
        &[("justfile", "crap:\n  true\n\ncoverage: crap\n"), ("rulebook/recipes.yaml", GRAPH)],
        "recipes",
    );
    let baseline = at(&fixture, &["check", "--json"]);
    assert_eq!(baseline.code, Some(0), "{} {}", baseline.err, baseline.out);
    let mutant = at(&fixture, &["mutants", "--json"]);
    assert_eq!(mutant.code, Some(0), "{} {}", mutant.err, mutant.out);
    assert_eq!(json(&mutant.out)["mutants"][0]["caught"], serde_json::json!(["RecipeDependenciesAreAcyclic"]));
    assert_eq!(
        fs::read_to_string(fixture.project().join("justfile")).expect("project stays unchanged"),
        "crap:\n  true\n\ncoverage: crap\n"
    );
    fixture.commit(&[("justfile", "crap:\n  true\n\ncoverage: crapp\n")], "typo");
    let dangling = at(&fixture, &["check", "--json"]);
    assert_eq!(dangling.code, Some(1), "{} {}", dangling.err, dangling.out);
    assert!(dangling.out.contains("missing Recipe:crapp"), "{}", dangling.out);
    for (statement, expected) in [
        ("no relationship", "two endpoints"),
        ("`Recipe:$recipe` `$missing` `Recipe:$dependency`", "missing link action"),
    ] {
        let invalid = GRAPH.replace("`Recipe:$recipe` `depends on` `Recipe:$dependency`", statement);
        fs::write(fixture.project().join("rulebook/recipes.yaml"), invalid).expect("rulebook");
        let check = at(&fixture, &["check", "--json"]);
        assert_eq!(check.code, Some(2), "{}", check.err);
        assert!(check.err.contains(expected), "{}", check.err);
    }
}

#[test]
fn replay_finds_the_commit_that_changes_what_a_fact_watches() {
    let fixture = project();
    let rev = fixture.commit(&[("src/lib.rs", &LIB.replace("x + 41", "x + 42"))], "update the function");
    let replayed = at(&fixture, &["replay", "--count", "2", "--json"]);
    assert_eq!(replayed.code, Some(0), "{}", replayed.err);
    let report = json(&replayed.out);
    assert_eq!(report["scanned"], 2);
    assert_eq!(report["commits_with_changes"], 1);
    assert_eq!(report["commits"][0]["rev"], rev);
    assert!(!fixture.project().join("rulebook/review.lock").exists());
}

#[test]
fn check_reports_a_contradiction_inherited_through_two_class_links() {
    let fixture = Fixture::empty();
    let source =
        "Ledger must deposit to Account. Ledger must not deposit to fee account. A fee account is a special account; a special account is an Account.\n";
    fixture.commit(
        &[
            ("spec.md", source),
            (
                "rulebook/facts.yaml",
                r#"
facts:
  - name: Fund accounts
    source: {file: spec.md, take: 'Ledger must deposit to Account'}
    statements: "`Ledger` must `deposit` `Account`"
  - name: Leave fees alone
    source: {file: spec.md, take: 'Ledger must not deposit to fee account'}
    statements: "`Ledger` must not `deposit` `fee account`"
  - name: Account classes
    source: {file: spec.md, take: 'A fee account is.*'}
    statements:
      - "`fee account` is `special account`"
      - "`special account` is `Account`"
      - "`Account` is `Account`"
"#,
            ),
        ],
        "account requirements",
    );
    let checked = at(&fixture, &["check", "--json"]);
    assert_eq!(checked.code, Some(1), "{} {}", checked.err, checked.out);
    let report = json(&checked.out);
    let findings = report["findings"].as_array().expect("findings");
    let contradiction = findings.iter().find(|f| f["kind"] == "contradiction").expect("contradiction");
    let message = contradiction["message"].as_str().expect("message");
    assert!(message.contains("Fund accounts") && message.contains("Leave fees alone"), "{message}");
}

#[test]
fn check_tracks_coverage_and_reports_a_drop_but_not_an_increase() {
    let fixture = project();
    let additional = "\n  - name: The response stays available\n    requirement: answer\n    evidence: {file: src/lib.rs, item: answer}\n";
    at(&fixture, &["accept", "--all", "--json"]);
    fixture.commit(&[("rulebook/answer.yaml", &format!("{RULE}{additional}"))], "add a second fact");
    let larger = at(&fixture, &["check", "--json"]);
    assert!(!larger.out.contains("fewer facts"), "{}", larger.out);
    assert_eq!(at(&fixture, &["accept", "--all", "--json"]).code, Some(0));
    fixture.commit(&[("rulebook/answer.yaml", RULE)], "remove a fact");
    let fewer = at(&fixture, &["check", "--json"]);
    assert_eq!(fewer.code, Some(1), "{} {}", fewer.err, fewer.out);
    assert!(fewer.out.contains("fewer facts") && fewer.out.contains("1 fact, 2 accepted"), "{}", fewer.out);
}

#[test]
fn check_applies_discovery_exceptions_and_reports_unlisted_blocks() {
    let fixture = Fixture::empty();
    fixture.commit(
        &[
            (
                "spec.md",
                "## Requirement: Explanation\nNo requirement here.\n\n## Requirement: Answer\nThe node SHALL answer.\n",
            ),
            (
                "rulebook/collect.yaml",
                r#"
requirements:
  - files: spec.md
    query: '((section) @req (#match? @req "^## Requirement: "))'
    except:
      - take: No requirement here
        reason: Example text
"#,
            ),
        ],
        "discovery",
    );
    let report = at(&fixture, &["check", "--json"]);
    assert_eq!(report.code, Some(1), "{} {}", report.err, report.out);
    let findings = json(&report.out);
    assert_eq!(findings["findings"].as_array().expect("findings").len(), 1);
    assert_eq!(findings["findings"][0]["kind"], "unlisted");
    assert_eq!(findings["findings"][0]["place"], "spec.md:4");
    let rule = r#"
requirements:
  - files: spec.md
    query: '((section) @req (#match? @req "^## Requirement: "))'
    except:
      - query: '((section) @req (#match? @req "^## Requirement: Explanation"))'
        reason: Example text
"#;
    fs::write(fixture.project().join("rulebook/collect.yaml"), rule).expect("rulebook");
    let queried = at(&fixture, &["check", "--json"]);
    assert_eq!(queried.code, Some(1), "{} {}", queried.err, queried.out);
    assert_eq!(json(&queried.out), findings);
}

#[test]
fn check_joins_link_captures_by_name_across_files() {
    let fixture = Fixture::empty();
    fixture.commit(
        &[
            ("README.md", "Generated by `just notices`.\n"),
            ("justfile", "notices:\n  true\n"),
            (
                "rulebook/links.yaml",
                r#"
entities:
  - entity: Document
    files: README.md
    query: '(document) @page'
    give: '$stem'
  - entity: Recipe
    files: justfile
    query: '(recipe_header name: (identifier) @recipe)'
    give: '$recipe'
links:
  - source:
      - file: README.md
        take: 'Generated by `just (?<recipe>[a-z-]+)`'
      - file: justfile
        query: '((recipe_header name: (identifier) @recipe) (#eq? @recipe "notices"))'
    statements: '`Document:README` `mentions` `Recipe:$recipe`'
"#,
            ),
        ],
        "recipe reference",
    );
    let both = at(&fixture, &["check", "--json"]);
    assert_eq!(both.code, Some(0), "{} {}", both.err, both.out);
    fixture.commit(&[("README.md", "Generated by `just notice`.\n")], "misspelled reference");
    let different = at(&fixture, &["check", "--json"]);
    assert_eq!(different.code, Some(2), "{} {}", different.err, different.out);
    assert!(different.err.contains("capture recipe disagrees across sources"), "{}", different.err);
}

#[test]
fn check_binds_the_same_actor_across_a_rule_and_its_required_statement() {
    let fixture = Fixture::empty();
    let rule = include_str!("../../../rulebook/rules.yaml");
    fixture.commit(
        &[("README.md", include_str!("../../../README.md")), ("rulebook/rules.yaml", rule)],
        "Tessera's no-rewrite policy",
    );
    assert_eq!(at(&fixture, &["accept", "--all", "--json"]).code, Some(0));
    let covered = at(&fixture, &["check", "--json"]);
    assert_eq!(covered.code, Some(0), "{} {}", covered.err, covered.out);
    let changed = rule.replace("      - \"`Tessera` must not `rewrite` `project files`\"\n", "");
    assert_ne!(rule, changed);
    fixture.commit(&[("rulebook/rules.yaml", &changed)], "remove one statement");
    let missing = at(&fixture, &["check", "--json"]);
    assert_eq!(missing.code, Some(1), "{} {}", missing.err, missing.out);
    assert!(missing.out.contains("The no-rewrite policy covers YAML and project files"), "{}", missing.out);
}

#[test]
fn check_distinguishes_invalid_selectors_from_missing_references() {
    let fixture = project();
    let yaml = fixture.project().join("rulebook/answer.yaml");
    let cases = [
        ("{id: a}", "specify exactly one"),
        ("{id: a, files: [spec.md, src/lib.rs]}", "one file"),
        ("{id: a, file: spec.md, query: '(section) @s'}", "one block"),
        ("{id: a, file: spec.md, take: '\\w+'}", "one requirement text"),
        ("{id: a, file: spec.md, item: Answer, query: '(section) @s'}", "`query` or `item`"),
        ("{id: a, file: spec.md, query: '(section)'}", "query must capture"),
        ("{id: a, file: spec.md, except: [{reason: Missing selector}]}", "exactly one"),
        (
            "{id: a, file: spec.md, except: [{file: other.md, take: node, reason: Wrong file}]}",
            "same file",
        ),
        (
            "{id: a, file: spec.md, except: [{take: absent, reason: Missing selection}]}",
            "exception matches nothing",
        ),
        (
            "{files: '*.md', query: '(section) @s', except: [{take: node, reason: Missing file}]}",
            "must name `file`",
        ),
        (
            "{files: spec.md, query: '(section) @s', except: [{file: src/lib.rs, take: node, reason: Wrong file}]}",
            "outside",
        ),
        (
            "{files: spec.md, query: '(section) @s', except: [{query: '(paragraph) @s', reason: Not a block}]}",
            "whole discovered block",
        ),
        (
            "{files: spec.md, query: '(section) @s', except: [{take: absent, reason: Missing selection}]}",
            "selector that matches",
        ),
    ];
    for (entry, expected) in cases {
        fs::write(&yaml, format!("requirements:\n  - {entry}\n")).expect("rulebook");
        let invalid = at(&fixture, &["check", "--json"]);
        assert_eq!(invalid.code, Some(2), "{entry}: {} {}", invalid.err, invalid.out);
        assert!(invalid.err.contains(expected), "{entry}: {}", invalid.err);
    }
    fs::write(&yaml, "requirements:\n  - {id: missing, file: absent.md}\n  - {id: untied, file: spec.md}\n").expect("rulebook");
    let missing = at(&fixture, &["check", "--json"]);
    assert_eq!(missing.code, Some(1), "{} {}", missing.err, missing.out);
    assert!(
        missing.out.contains("no requirement text matched") && missing.out.contains("no fact names it"),
        "{}",
        missing.out
    );
}

#[test]
fn accept_reports_unknown_ids_and_declines_invalid_facts() {
    let fixture = project();
    let help = at(&fixture, &["accept"]);
    assert_eq!(help.code, Some(0), "{}", help.err);
    assert!(help.out.contains("Usage:"));
    assert!(!fixture.project().join("rulebook/review.lock").exists());
    let invalid = RULE.replace("    evidence: {file: src/lib.rs, item: answer}\n", "");
    fixture.commit(&[("rulebook/answer.yaml", &invalid)], "remove evidence");
    let refused = at(&fixture, &["accept", "Node answers", "unknown", "--json"]);
    assert_eq!(refused.code, Some(1), "{} {}", refused.err, refused.out);
    assert!(
        refused.out.contains("invalid fact") && refused.out.contains("unknown did not resolve"),
        "{}",
        refused.out
    );
    let no_diff = at(&fixture, &["diff", "unknown"]);
    assert_eq!(no_diff.code, Some(2));
    assert!(no_diff.err.contains("no accepted baseline"));
    fs::write(fixture.project().join("spec.md"), PUBLIC_ANSWER.replace("node", "system")).expect("dirty requirement");
    let dirty = at(&fixture, &["accept", "answer", "--json"]);
    assert_eq!(dirty.code, Some(1), "{} {}", dirty.err, dirty.out);
    assert_eq!(json(&dirty.out)["skipped"][0]["place"], "spec.md");
    fixture.rule("outside.yaml", RULE);
    let external = fixture.judge(&["accept", "--all", "--json"]);
    assert_eq!(external.code, Some(1), "{} {}", external.err, external.out);
    assert!(external.out.contains("outside.yaml"), "{}", external.out);
}

#[test]
fn replay_reports_a_requirement_that_no_longer_resolves() {
    let fixture = project();
    fixture.commit(&[("spec.md", "An introduction instead of a requirement.\n")], "remove the requirement");
    let replayed = at(&fixture, &["replay", "--count", "2", "--json"]);
    assert_eq!(replayed.code, Some(0), "{}", replayed.err);
    assert!(replayed.out.contains("no longer resolves"), "{}", replayed.out);
}

#[test]
fn check_handles_objectless_statements_and_forbidden_patterns() {
    let fixture = project();
    let yaml = fixture.project().join("rulebook/answer.yaml");
    let rule = r#"
facts:
  - name: No object
    source: {file: spec.md}
    statements:
      - "`node` must `answer`"
      - "`node` must not `answer`"
      - "`node` must `answer` `node`"
rules:
  - name: Forbid an answer back to the node
    for: "`$actor` must not `answer`"
    forbid: "`$actor` must `answer` `$actor`"
"#;
    fs::write(&yaml, rule).expect("rulebook");
    let result = at(&fixture, &["check", "--json"]);
    assert_eq!(result.code, Some(1), "{} {}", result.err, result.out);
    let report = json(&result.out);
    let findings = report["findings"].as_array().expect("findings");
    assert_eq!(findings.iter().filter(|finding| finding["kind"] == "contradiction").count(), 1);
    assert!(result.out.contains("Forbid an answer back to the node"));
    fs::write(&yaml, format!("{rule}    require: '`node` must `answer`'\n")).expect("rulebook");
    let invalid = at(&fixture, &["check", "--json"]);
    assert_eq!(invalid.code, Some(2), "{}", invalid.err);
    assert!(invalid.err.contains("exactly one of `require` and `forbid`"));
}

#[test]
fn check_reports_unknown_requirements_and_unfounded_terms() {
    let fixture = project();
    let invalid = RULE.replace("requirement: answer", "requirement: nonexistent");
    fs::write(fixture.project().join("rulebook/answer.yaml"), invalid).expect("rulebook");
    let findings = at(&fixture, &["check", "--json"]);
    assert_eq!(findings.code, Some(1), "{} {}", findings.err, findings.out);
    assert!(findings.out.contains("requirement nonexistent did not resolve"), "{}", findings.out);
    assert!(findings.out.contains("not in text"), "{}", findings.out);
    let yaml = fixture.project().join("rulebook/answer.yaml");
    fixture.commit(&[("data.unknownext", "Text")], "add a file without a grammar");
    for (entry, expected) in [
        (
            "{name: Unsupported query, source: {file: spec.md}, evidence: {file: data.unknownext, query: '(document) @s'}}",
            "no grammar",
        ),
        ("{name: Missing source}", "needs `requirement` or `source`"),
        ("{name: Code source, source: {file: src/lib.rs, item: answer}}", "must be Markdown"),
        (
            "{name: Both selectors, source: {file: spec.md, item: Answer, query: '(section) @s'}}",
            "`query` or `item`",
        ),
        (
            "{name: Invalid statement, requirement: answer, statements: 'node answers'}",
            "invalid statement",
        ),
        (
            "{name: Wrong modality, requirement: answer, statements: '`node` may `answer`'}",
            "invalid statement",
        ),
    ] {
        fs::write(&yaml, format!("facts:\n  - {entry}\n")).expect("rulebook");
        let invalid = at(&fixture, &["check", "--json"]);
        assert_eq!(invalid.code, Some(2), "{entry}: {} {}", invalid.err, invalid.out);
        assert!(invalid.err.contains(expected), "{entry}: {}", invalid.err);
    }
}
