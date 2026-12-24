use tessera::{GitRevision, Project};
use tessera_corpus::{Revisions as _, Source as _};

use crate::support::{Fixture, LIB};

#[test]
fn revision_reads_the_files_of_a_commit_and_nothing_of_a_file_that_is_not_there() {
    let fixture = Fixture::standard();
    let first = fixture.head();
    fixture.commit(&[("src/lib.rs", "pub fn other() {}\n")], "second");
    let revision = GitRevision::new(&fixture.project(), &first);
    assert_eq!(revision.read("src/lib.rs").as_deref(), Some(LIB));
    assert_eq!(revision.read("src/lib.rs").as_deref(), Some(LIB));
    assert_eq!(revision.read("src/none.rs"), None);
    assert_eq!(revision.read("src/none.rs"), None);
    assert_eq!(revision.read("src"), None);
}

#[test]
fn revision_lists_no_files_because_it_reads_only_what_it_is_asked_for() {
    let fixture = Fixture::standard();
    let revision = GitRevision::new(&fixture.project(), "HEAD");
    assert_eq!(revision.files(&["**/*.rs".to_owned()]).expect("a listing").len(), 0);
}

#[test]
fn revision_reads_the_files_of_the_commit_it_names() {
    let fixture = Fixture::standard();
    fixture.commit(&[("src/lib.rs", "pub fn other() {}\n")], "second");
    let (head, full) = GitRevision::resolve(&fixture.project(), "HEAD").expect("a commit");
    assert_eq!(full, fixture.head());
    assert_eq!(head.read("src/lib.rs").as_deref(), Some("pub fn other() {}\n"));
    assert_eq!(head.at("HEAD~1").read("src/lib.rs").as_deref(), Some(LIB));
}

#[test]
fn revision_names_the_commit_that_does_not_exist() {
    let fixture = Fixture::standard();
    let error = GitRevision::resolve(&fixture.project(), "nowhere").err().expect("an error");
    assert!(error.to_string().contains("rev-parse"), "{error}");
}

#[test]
fn revision_of_a_directory_that_is_no_repository_reads_nothing() {
    let fixture = Fixture::empty();
    let revision = GitRevision::new(&fixture.rulebook(), "HEAD");
    assert_eq!(revision.read("anything"), None);
}

#[test]
fn project_reads_every_file_of_a_commit_and_the_files_that_match() {
    let fixture = Fixture::standard();
    let project = Project::open(&fixture.project(), "HEAD").expect("a project");
    assert_eq!(project.read("a.txt").as_deref(), Some("one two"));
    assert_eq!(project.read("none.txt"), None);
    let listed = project.files(&["*.txt".to_owned()]).expect("a listing");
    let names: Vec<&str> = listed.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(names, ["a.txt", "b.txt"]);
    assert_eq!(project.files(&["*.txt".to_owned()]).expect("the same listing again"), listed);
}

#[test]
fn project_reads_the_files_of_the_commit_it_opens() {
    let fixture = Fixture::standard();
    fixture.commit(&[("a.txt", "changed")], "second");
    let project = Project::open(&fixture.project(), "HEAD").expect("a project");
    assert_eq!(project.read("a.txt").as_deref(), Some("changed"));
}

#[test]
fn project_names_the_revision_that_does_not_exist() {
    let fixture = Fixture::standard();
    let error = Project::open(&fixture.project(), "nowhere").err().expect("an error");
    assert!(error.to_string().contains("nowhere"), "{error}");
}
