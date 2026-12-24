use tessera_manifest::{Check, Sections, YamlError};

const CAPABILITY: &str = "capability:\n  spec: spec.md\n  pages: [a.md, b.md]\n";

fn added(texts: &[(&str, &str)]) -> Result<Sections, YamlError> {
    let mut sections = Sections::default();
    for (text, file) in texts {
        sections.add(text, file)?;
    }
    Ok(sections)
}

#[test]
fn add_reads_each_kind_of_section() {
    let text = concat!(
        "about: what this holds\n",
        "evidence:\n  - {statement: s1, none: no code}\n",
        "claims:\n  - {claim: c1, book: [s1]}\n",
        "checks:\n  - name: k1\n    same:\n      - {files: [a], give: x}\n      - {files: [b], give: x}\n",
        "shapes:\n  - shape: Sh1\n    on: {class: Thing}\n    must:\n      - {has: name, message: needs a name}\n",
        "entities:\n  - entity: Thing\n    from: {files: [a], take: x, give: x}\n",
        "faults:\n  - {shape: Sh1, none: exempt}\n",
    );
    let sections = added(&[(text, "d/one.yaml")]).expect("a valid file");
    assert_eq!(sections.about, ["what this holds"]);
    assert_eq!(sections.evidence.len(), 1);
    assert_eq!(sections.claims.len(), 1);
    assert_eq!(sections.checks.len(), 1);
    assert_eq!(sections.shapes.len(), 1);
    assert_eq!(sections.entities.len(), 1);
    assert_eq!(sections.faults.len(), 1);
    assert_eq!(sections.files, ["d/one.yaml"]);
}

#[test]
fn add_remembers_which_file_each_statement_and_claim_came_from() {
    let sections = added(&[
        ("evidence:\n  - {statement: s1, none: x}\n", "d/one.yaml"),
        ("claims:\n  - {claim: c1, book: [s1]}\n", "d/two.yaml"),
    ])
    .expect("valid files");
    assert_eq!(sections.evidence_origin.get("s1").map(String::as_str), Some("d/one.yaml"));
    assert_eq!(sections.claims_origin.get("c1").map(String::as_str), Some("d/two.yaml"));
}

#[test]
fn add_puts_the_sections_of_many_files_together() {
    let sections = added(&[
        ("evidence:\n  - {statement: s1, none: x}\n", "one.yaml"),
        ("evidence:\n  - {statement: s2, none: x}\n", "two.yaml"),
    ])
    .expect("valid files");
    assert_eq!(sections.evidence.len(), 2);
}

#[test]
fn add_ignores_an_empty_file() {
    let sections = added(&[("", "empty.yaml"), ("# only a comment\n", "comment.yaml")]).expect("empty files");
    assert_eq!(sections.files.len(), 0);
}

#[test]
fn add_leaves_out_an_empty_about() {
    let sections = added(&[("about: \"\"\n", "one.yaml")]).expect("a valid file");
    assert_eq!(sections.about.len(), 0);
    assert_eq!(sections.files, ["one.yaml"]);
}

#[test]
fn add_refuses_what_is_not_a_mapping() {
    let error = added(&[("- a\n- b\n", "list.yaml")]).expect_err("a list is not sections");
    assert!(matches!(error, YamlError::NotMapping(file) if file == "list.yaml"));
}

#[test]
fn add_refuses_what_does_not_follow_the_schema() {
    let error = added(&[("nonsense: 1\n", "bad.yaml")]).expect_err("an unknown key");
    assert!(matches!(&error, YamlError::Schema { file, .. } if file == "bad.yaml"));
    assert!(error.to_string().starts_with("bad.yaml: does not follow the schema"));
}

#[test]
fn add_refuses_text_that_is_not_yaml() {
    let error = added(&[("a: [1\n", "broken.yaml")]).expect_err("broken yaml");
    assert!(matches!(error, YamlError::Schema { .. }));
}

#[test]
fn add_refuses_a_statement_declared_twice() {
    let error = added(&[
        ("evidence:\n  - {statement: s1, none: x}\n", "one.yaml"),
        ("evidence:\n  - {statement: s1, none: y}\n", "two.yaml"),
    ])
    .expect_err("the same statement");
    assert!(matches!(&error, YamlError::Duplicate { file, name, .. } if file == "two.yaml" && name == "s1"));
}

#[test]
fn add_refuses_a_claim_a_check_and_a_shape_declared_twice() {
    let claim = "claims:\n  - {claim: c1, book: [s]}\n";
    let check = "checks:\n  - name: k1\n    same:\n      - {files: [a], give: x}\n      - {files: [b], give: x}\n";
    let shape = "shapes:\n  - shape: S1\n    on: {class: T}\n    must:\n      - {has: p, message: m}\n";
    for text in [claim, check, shape] {
        let error = added(&[(text, "one.yaml"), (text, "two.yaml")]).expect_err("declared again");
        assert!(matches!(error, YamlError::Duplicate { .. }), "{text}");
    }
}

#[test]
fn add_has_the_capability_when_one_directory_declares_it() {
    let sections = added(&[(CAPABILITY, "d/one.yaml")]).expect("a valid file");
    assert_eq!(sections.capability.as_ref().map(|capability| capability.spec.as_str()), Some("spec.md"));
    assert_eq!(sections.capabilities.len(), 1);
    assert_eq!(sections.capabilities.first().map(|(dir, _)| dir.as_str()), Some("d"));
}

#[test]
fn add_has_no_one_capability_when_two_directories_declare_one() {
    let sections = added(&[(CAPABILITY, "d/one.yaml"), (CAPABILITY, "e/one.yaml")]).expect("valid files");
    assert!(sections.capability.is_none());
    assert_eq!(sections.capabilities.len(), 2);
}

#[test]
fn add_refuses_two_capabilities_in_one_directory() {
    let error = added(&[(CAPABILITY, "d/one.yaml"), (CAPABILITY, "d/two.yaml")]).expect_err("one capability to a directory");
    assert!(matches!(&error, YamlError::CapabilityTwice { file, dir } if file == "d/two.yaml" && dir == "d"));
}

#[test]
fn add_keeps_the_entities_and_faults_of_every_file_without_asking_for_names() {
    let entity = "entities:\n  - entity: Thing\n    from: {files: [a], take: x, give: x}\n";
    let sections = added(&[(entity, "one.yaml"), (entity, "two.yaml")]).expect("valid files");
    assert_eq!(sections.entities.len(), 2);
}

const SAME: &str = "checks:\n  - name: k1\n    same:\n      - {files: [a], give: x}\n      - {files: [b], give: x}\n";
const REVIEWED: &str = "checks:\n  - name: r1\n    reviewed:\n      - {files: [a], give: x}\n      - {files: [b], give: x}\n";

#[test]
fn add_reads_a_reviewed_check_like_any_other_check() {
    let sections = added(&[(REVIEWED, "one.yaml")]).expect("a valid file");
    let [rule] = sections.checks.as_slice() else { panic!("one check") };
    assert!(matches!(rule, Check::Reviewed { .. }));
    assert_eq!(rule.name(), "r1");
    assert_eq!(rule.reviewed().map(<[_]>::len), Some(2));
    assert!(added(&[(SAME, "one.yaml")]).expect("a valid file").checks[0].reviewed().is_none());
}

#[test]
fn add_puts_the_checks_of_many_files_together_wherever_each_is_written() {
    let together = added(&[(&format!("{SAME}{}", REVIEWED.trim_start_matches("checks:\n")), "all.yaml")]).expect("one file");
    let apart = added(&[(SAME, "d/one.yaml"), (REVIEWED, "e/f/two.yaml")]).expect("two files");
    let names = |sections: &Sections| sections.checks.iter().map(|rule| rule.name().to_owned()).collect::<Vec<_>>();
    assert_eq!(names(&together), names(&apart));
    assert_eq!(names(&apart), ["k1", "r1"]);
}
