use std::fs;
use std::path::{Path, PathBuf};

use crate::support::Fixture;

fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).expect("a directory") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            files.extend(files_under(&path));
        } else {
            files.push(path);
        }
    }
    files
}

#[test]
fn cache_keeps_what_was_read_and_answers_the_same_from_it() {
    let fixture = Fixture::standard();
    let cache = fixture.cache();
    let cache = cache.to_str().expect("text");
    let first = fixture.judge(&["checks", "--cache", cache]);
    let kept = files_under(&fixture.cache());
    assert_ne!(kept.len(), 0);
    let second = fixture.judge(&["checks", "--cache", cache]);
    assert_eq!(second.out, first.out);
    assert_eq!(first.code, Some(1));
    assert_eq!(files_under(&fixture.cache()), kept);
}

#[test]
fn cache_keeps_nothing_with_no_cache() {
    let fixture = Fixture::standard();
    let cache = fixture.cache();
    fixture.judge(&["checks", "--no-cache", "--cache", cache.to_str().expect("text")]);
    assert!(!cache.exists());
}

#[test]
fn cache_is_ignored_when_it_cannot_be_written() {
    let fixture = Fixture::standard();
    let blocked = fixture.cache();
    fs::write(&blocked, "a file where the directory should be").expect("a file");
    let run = fixture.judge(&["checks", "--cache", blocked.to_str().expect("text")]);
    assert_eq!(run.code, Some(1));
    assert!(run.out.contains("  2  words"), "{}", run.out);
}

#[test]
fn cache_leaves_no_partial_file_when_a_reading_cannot_be_put_in_place() {
    let fixture = Fixture::standard();
    let cache = fixture.cache();
    let cache = cache.to_str().expect("text");
    let first = fixture.judge(&["checks", "--cache", cache]);
    let kept = files_under(&fixture.cache());
    for file in &kept {
        fs::remove_file(file).expect("a kept reading");
        fs::create_dir(file).expect("a directory in its place");
        fs::write(file.join("in-the-way"), "x").expect("a file in the way");
    }
    let second = fixture.judge(&["checks", "--cache", cache]);
    assert_eq!(second.out, first.out);
    let left: Vec<PathBuf> = files_under(&fixture.cache()).into_iter().filter(|file| !file.ends_with("in-the-way")).collect();
    assert_eq!(left, Vec::<PathBuf>::new());
}
