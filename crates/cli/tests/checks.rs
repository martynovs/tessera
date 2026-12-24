use std::fmt::Write as _;

use crate::support::{Fixture, run};

#[test]
fn checks_report_each_list_that_disagrees_and_fail() {
    let fixture = Fixture::standard();
    let run = fixture.judge(&["checks", "--no-cache"]);
    assert_eq!(run.code, Some(1));
    assert_eq!(
        run.out,
        "  2  words\n       a.txt:1  two  — not in b.txt\n       b.txt:1  three  — not in a.txt\n ok  agree\n"
    );
}

#[test]
fn checks_succeed_when_every_list_agrees() {
    let fixture = Fixture::standard();
    fixture.commit(&[("b.txt", "one two")], "agree");
    let run = fixture.judge(&["checks", "--no-cache"]);
    assert_eq!(run.code, Some(0));
    assert_eq!(run.out, " ok  words\n ok  agree\n");
}

#[test]
fn checks_show_the_first_fifteen_findings_and_count_the_rest() {
    let fixture = Fixture::standard();
    let mut words = String::from("one");
    for letter in "bcdefghijklmnopqrst".chars() {
        write!(words, " {letter}{letter}").expect("writing to a String cannot fail");
    }
    fixture.commit(&[("a.txt", &words)], "many");
    let run = fixture.judge(&["checks", "--no-cache"]);
    assert_eq!(run.code, Some(1));
    assert!(run.out.starts_with(" 20  words\n"), "{}", run.out);
    assert!(run.out.contains("       and 5 more\n"), "{}", run.out);
    assert_eq!(run.out.lines().filter(|line| line.contains("— not in")).count(), 15);
}

#[test]
fn checks_name_the_revision_that_does_not_exist() {
    let fixture = Fixture::standard();
    let run = fixture.judge(&["checks", "--no-cache", "--rev", "nowhere"]);
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("opening"), "{}", run.err);
    assert!(run.err.contains("nowhere"), "{}", run.err);
}

#[test]
fn checks_name_the_rulebook_that_cannot_be_read() {
    let fixture = Fixture::standard();
    let run = run(&[
        "checks",
        "--no-cache",
        "--project",
        fixture.project().to_str().expect("text"),
        "--rulebook",
        "/nonexistent/rulebook",
    ]);
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("reading /nonexistent/rulebook"), "{}", run.err);
}

#[test]
fn checks_name_the_rulebook_file_that_does_not_follow_the_schema() {
    let fixture = Fixture::standard();
    fixture.rule("broken.yaml", "checks: 3\n");
    let run = fixture.judge(&["checks", "--no-cache"]);
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("broken.yaml"), "{}", run.err);
}

#[test]
fn checks_read_a_rulebook_that_is_one_file_and_ignore_other_extensions() {
    let fixture = Fixture::standard();
    let single = fixture.rulebook().join("checks.yaml");
    let run = run(&[
        "checks",
        "--no-cache",
        "--project",
        fixture.project().to_str().expect("text"),
        "--rulebook",
        single.to_str().expect("text"),
    ]);
    assert_eq!(run.code, Some(1));
    assert!(run.out.contains("  2  words\n"), "{}", run.out);
}

#[test]
fn checks_read_the_yaml_files_of_nested_directories_only() {
    let fixture = Fixture::empty();
    fixture.commit(&[("a.txt", "one"), ("b.txt", "one")], "lists");
    let nested = fixture.rulebook().join("nested");
    std::fs::create_dir_all(&nested).expect("a directory");
    let rule =
        "checks:\n  - name: nested\n    same:\n      - {files: [a.txt], take: '(?<w>o)', give: '$w'}\n      - {files: [b.txt], take: '(?<w>o)', give: '$w'}\n";
    std::fs::write(nested.join("deep.yml"), rule).expect("a nested rule");
    std::fs::write(fixture.rulebook().join("notes.txt"), "checks: 3\n").expect("a note");
    std::fs::write(fixture.rulebook().join("empty.yaml"), "").expect("an empty file");
    let run = fixture.judge(&["checks", "--no-cache"]);
    assert_eq!(run.code, Some(0), "{}", run.err);
    assert_eq!(run.out, " ok  nested\n");
}
