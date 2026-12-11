use std::fs;

use tempfile::TempDir;
use tessera::{Project, Worktree, listed};
use tessera_corpus::Source;

use crate::support::{Fixture, run};

fn plain_directory() -> TempDir {
    let dir = TempDir::new().expect("a temporary directory");
    fs::create_dir_all(dir.path().join("docs/deep")).expect("directories");
    fs::create_dir_all(dir.path().join(".git/objects")).expect("a .git directory");
    fs::write(dir.path().join("b.txt"), "b").expect("a file");
    fs::write(dir.path().join("a.txt"), "a").expect("a file");
    fs::write(dir.path().join("docs/deep/c.md"), "c").expect("a file");
    fs::write(dir.path().join(".git/objects/x"), "not a project file").expect("a file");
    dir
}

#[test]
fn listed_in_a_repository_has_what_is_tracked_and_what_is_not_ignored() {
    let fixture = Fixture::empty();
    fixture.commit(&[("kept.txt", "k"), ("gone.txt", "g"), (".gitignore", "ignored.txt\n")], "first");
    fs::write(fixture.project().join("untracked.txt"), "u").expect("an untracked file");
    fs::write(fixture.project().join("ignored.txt"), "i").expect("an ignored file");
    fs::remove_file(fixture.project().join("gone.txt")).expect("a deleted file");
    assert_eq!(listed(&fixture.project()).expect("a listing"), [".gitignore", "kept.txt", "untracked.txt"]);
}

#[test]
fn listed_in_a_directory_without_git_has_every_file_but_those_of_git_sorted() {
    let dir = plain_directory();
    assert_eq!(listed(dir.path()).expect("a listing"), ["a.txt", "b.txt", "docs/deep/c.md"]);
}

#[test]
fn listed_refuses_a_directory_that_is_not_there() {
    listed(&std::env::temp_dir().join("no-such-directory-for-tessera")).expect_err("a missing directory");
}

#[test]
fn worktree_reads_a_file_as_it_is_on_disk_and_remembers_it() {
    let dir = plain_directory();
    let disk = Worktree::new(dir.path());
    assert_eq!(disk.read("a.txt").as_deref(), Some("a"));
    fs::write(dir.path().join("a.txt"), "changed").expect("a changed file");
    assert_eq!(disk.read("a.txt").as_deref(), Some("a"));
    assert_eq!(Worktree::new(dir.path()).read("a.txt").as_deref(), Some("changed"));
    assert_eq!(disk.read("none.txt"), None);
    assert_eq!(disk.files(&["*.txt".to_owned()]).expect("no globs are asked of it").len(), 0);
}

#[test]
fn worktree_refuses_a_path_that_leaves_the_project() {
    let dir = plain_directory();
    fs::create_dir_all(dir.path().join("inner")).expect("a directory");
    fs::write(dir.path().join("outside.txt"), "outside").expect("a file");
    let disk = Worktree::new(&dir.path().join("inner"));
    assert_eq!(disk.read("../outside.txt"), None);
    assert_eq!(disk.read(dir.path().join("outside.txt").to_str().expect("text")), None);
}

#[test]
fn project_from_a_directory_has_its_files_by_glob_and_by_path() {
    let dir = plain_directory();
    fs::write(dir.path().join("binary.bin"), [0xff_u8, 0xfe, 0x00]).expect("a binary file");
    let project = Project::from_dir(dir.path()).expect("a project");
    assert_eq!(project.read("docs/deep/c.md").as_deref(), Some("c"));
    assert_eq!(project.read("binary.bin"), None);
    let found = project.files(&["*.txt".to_owned()]).expect("a glob");
    let paths: Vec<&str> = found.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(paths, ["a.txt", "b.txt"]);
    assert_eq!(project.files(&["*.txt".to_owned()]).expect("a glob again").len(), 2);
    let from_a_file = Project::from_dir(&dir.path().join("a.txt")).err();
    assert!(from_a_file.is_some(), "a file is not a project directory");
}

#[test]
fn tessera_judges_a_directory_that_is_not_a_repository() {
    let dir = TempDir::new().expect("a temporary directory");
    fs::write(dir.path().join("a.txt"), "one two").expect("a file");
    fs::write(dir.path().join("b.txt"), "one two").expect("a file");
    fs::create_dir_all(dir.path().join("rulebook")).expect("a rulebook directory");
    fs::write(
        dir.path().join("rulebook/checks.yaml"),
        concat!(
            "checks:\n  - name: words\n    same:\n",
            "      - {files: [a.txt], take: '(?<w>[a-z]+)', give: '$w'}\n",
            "      - {files: [b.txt], take: '(?<w>[a-z]+)', give: '$w'}\n"
        ),
    )
    .expect("a rule");
    let (project, rulebook) = (dir.path().to_str().expect("text"), dir.path().join("rulebook"));
    let checked = run(&["checks", "--project", project, "--rulebook", rulebook.to_str().expect("text"), "--no-cache"]);
    assert_eq!(checked.code, Some(0), "{}{}", checked.out, checked.err);
    assert_eq!(checked.out, " ok  words\n");
}

#[test]
fn tessera_accepts_a_reviewed_check_outside_a_repository_and_says_the_old_text_is_unavailable() {
    let dir = TempDir::new().expect("a temporary directory");
    fs::write(dir.path().join("spec.md"), "The node says this.\n").expect("a spec");
    fs::create_dir_all(dir.path().join("rulebook")).expect("a rulebook directory");
    fs::write(
        dir.path().join("rulebook/review.yaml"),
        "checks:\n  - name: C\n    reviewed:\n      - {files: [spec.md], take: 'says (?<what>\\w+)', give: '$what'}\n",
    )
    .expect("a rule");
    let (project, rulebook) = (dir.path().to_str().expect("text"), dir.path().join("rulebook"));
    let flags = ["--project", project, "--rulebook", rulebook.to_str().expect("text")];
    let judge = |command: &[&str]| run(&[command, &flags].concat());
    let accepted = judge(&["accept", "--all"]);
    assert_eq!(accepted.code, Some(0), "{}{}", accepted.out, accepted.err);
    assert!(!fs::read_to_string(rulebook.join("review.lock")).expect("a lock").contains("\"rev\""));
    assert_eq!(judge(&["checks", "--no-cache"]).code, Some(0));
    fs::write(dir.path().join("spec.md"), "The node says that.\n").expect("an edited spec");
    let review = judge(&["review"]);
    assert!(
        review
            .out
            .contains("-- 1 spec.md\n   moved since it was accepted; its old text is not available"),
        "{}",
        review.out
    );
}
