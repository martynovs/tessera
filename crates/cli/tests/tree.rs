use std::fs;

use crate::support::{Fixture, run};

#[derive(serde::Deserialize)]
struct Outline {
    tree: Vec<String>,
}

#[test]
fn tree_shows_the_syntax_of_a_file_of_the_project_from_the_line_asked() {
    let fixture = Fixture::standard();
    let project = fixture.project();
    let run = run(&["tree", "src/lib.rs", "--project", project.to_str().expect("text"), "--from", "5"]);
    assert_eq!(run.code, Some(0), "{}", run.err);
    assert!(run.out.contains("(function_item)"), "{}", run.out);
    assert!(run.out.contains("5        (binary_expression)"), "{}", run.out);
    assert!(!run.out.contains("(line_comment)"), "{}", run.out);
    assert!(!run.out.contains("return_type"), "{}", run.out);
}

#[test]
fn tree_shows_the_lines_from_one_to_another_with_the_anonymous_nodes() {
    let fixture = Fixture::standard();
    let project = fixture.project();
    let plain = run(&["tree", "src/lib.rs", "--project", project.to_str().expect("text"), "--from", "2", "--to", "4"]);
    let anonymous = run(&[
        "tree",
        "src/lib.rs",
        "--project",
        project.to_str().expect("text"),
        "--from",
        "2",
        "--to",
        "4",
        "--anonymous",
    ]);
    assert_eq!(anonymous.code, Some(0), "{}", anonymous.err);
    let decoded: Outline = serde_toon::from_str(&anonymous.out).expect("structured tree");
    let named: Outline = serde_toon::from_str(&plain.out).expect("structured tree");
    assert!(decoded.tree.len() > named.tree.len());
    assert!(decoded.tree.iter().any(|line| line.contains("\"fn\"")), "{}", anonymous.out);
}

#[test]
fn tree_shows_the_inline_grammar_of_markdown() {
    let fixture = Fixture::standard();
    fixture.commit(&[("note.md", "Some `code` here.\n")], "note");
    let project = fixture.project();
    let run = run(&["tree", "note.md", "--project", project.to_str().expect("text"), "--inline"]);
    assert_eq!(run.code, Some(0), "{}", run.err);
    assert!(run.out.contains("code_span"), "{}", run.out);
}

#[test]
fn tree_reads_a_file_on_disk_without_a_project() {
    let fixture = Fixture::empty();
    let file = fixture.cache().with_extension("rs");
    fs::write(&file, "fn main() {}\n").expect("a file");
    let run = run(&["tree", file.to_str().expect("text")]);
    assert_eq!(run.code, Some(0), "{}", run.err);
    assert!(run.out.contains("(function_item)"), "{}", run.out);
}

#[test]
fn tree_names_a_file_the_project_does_not_have() {
    let fixture = Fixture::standard();
    let project = fixture.project();
    let run = run(&["tree", "src/none.rs", "--project", project.to_str().expect("text"), "--rev", "HEAD"]);
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("src/none.rs is not in "), "{}", run.err);
    assert!(run.err.contains(" at HEAD"), "{}", run.err);
}

#[test]
fn tree_reads_a_file_of_the_project_as_it_is_on_disk_uncommitted_changes_included() {
    let fixture = Fixture::standard();
    let project = fixture.project();
    fs::write(project.join("src/lib.rs"), "pub fn changed() {}\n").expect("a changed file");
    let disk = run(&["tree", "src/lib.rs", "--project", project.to_str().expect("text")]);
    assert_eq!(disk.code, Some(0), "{}", disk.err);
    assert!(disk.out.contains("changed"), "{}", disk.out);
    let commit = run(&["tree", "src/lib.rs", "--project", project.to_str().expect("text"), "--rev", "HEAD"]);
    assert!(commit.out.contains("answer") && !commit.out.contains("changed"), "{}", commit.out);
    let missing = run(&["tree", "src/none.rs", "--project", project.to_str().expect("text")]);
    assert_eq!(missing.code, Some(2));
    assert!(
        missing.err.contains("src/none.rs is not in ") && !missing.err.contains(" at HEAD"),
        "{}",
        missing.err
    );
}

#[test]
fn tree_names_a_file_on_disk_that_cannot_be_read() {
    let run = run(&["tree", "/nonexistent/file.rs"]);
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("reading /nonexistent/file.rs"), "{}", run.err);
}

#[test]
fn tree_names_a_file_with_no_grammar() {
    let fixture = Fixture::standard();
    fixture.commit(&[("data.unknownext", "text")], "data");
    let project = fixture.project();
    let run = run(&["tree", "data.unknownext", "--project", project.to_str().expect("text")]);
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("data.unknownext"), "{}", run.err);
}
