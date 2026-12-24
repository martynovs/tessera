use tessera_corpus::{Injected, MemorySource, Source};

fn project() -> MemorySource {
    MemorySource::new([("a.rs", "old a"), ("b.rs", "old b")])
}

#[test]
fn injected_reads_the_changed_file_and_leaves_the_others() {
    let project = project();
    let injected = Injected::new(&project, "a.rs", "new a".to_owned());
    assert_eq!(injected.read("a.rs").as_deref(), Some("new a"));
    assert_eq!(injected.read("b.rs").as_deref(), Some("old b"));
    assert_eq!(injected.read("c.rs"), None);
}

#[test]
fn injected_lists_the_changed_file_with_its_new_text() {
    let project = project();
    let injected = Injected::new(&project, "b.rs", "new b".to_owned());
    let found = injected.files(&["*.rs".to_owned()]).expect("a valid glob");
    let texts: Vec<(&str, &str)> = found.iter().map(|(path, text)| (path.as_str(), text.as_ref())).collect();
    assert_eq!(texts, [("a.rs", "old a"), ("b.rs", "new b")]);
}

#[test]
fn injected_passes_on_an_invalid_glob() {
    let project = project();
    Injected::new(&project, "a.rs", String::new())
        .files(&["[".to_owned()])
        .expect_err("an invalid glob");
}
