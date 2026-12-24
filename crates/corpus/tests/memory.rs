use tessera_corpus::{MemorySource, Source};

fn project() -> MemorySource {
    MemorySource::new([("a/one.rs", "one"), ("a/two.md", "two"), ("b/three.rs", "three")])
}

#[test]
fn memory_source_reads_a_file_by_its_path() {
    let project = project();
    assert_eq!(project.read("a/one.rs").as_deref(), Some("one"));
    assert_eq!(project.read("a/missing.rs"), None);
}

#[test]
fn memory_source_lists_the_files_a_glob_names_with_their_text() {
    let project = project();
    let found = project.files(&["**/*.rs".to_owned()]).expect("a valid glob");
    let paths: Vec<&str> = found.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(paths, ["a/one.rs", "b/three.rs"]);
    assert_eq!(found.first().map(|(_, text)| text.as_ref()), Some("one"));
}

#[test]
fn memory_source_refuses_a_glob_that_is_not_valid() {
    let error = project().files(&["[".to_owned()]).expect_err("an invalid glob");
    assert!(error.to_string().starts_with("[: not a glob"));
}
