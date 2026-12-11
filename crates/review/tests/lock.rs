use std::collections::BTreeMap;

use tessera_review::{Accepted, LOCK_VERSION, Lock, LockError, fingerprint, fingerprint_of};

fn accepted() -> Accepted {
    Accepted {
        identity: "abc".to_owned(),
        rev: None,
        points: BTreeMap::from([("1 spec.md".to_owned(), "111".to_owned())]),
    }
}

#[test]
fn lock_of_no_text_has_accepted_nothing() {
    assert_eq!(Lock::parse("").expect("an empty lock"), Lock::default());
    assert_eq!(Lock::parse(" \n").expect("an empty lock"), Lock::default());
    assert_eq!(Lock::default().version, LOCK_VERSION);
}

#[test]
fn lock_text_reads_back_as_written() {
    let mut lock = Lock::default();
    lock.accepted.insert("C".to_owned(), accepted());
    lock.accepted.insert(
        "D".to_owned(),
        Accepted {
            rev: Some("deadbeef".to_owned()),
            ..accepted()
        },
    );
    let text = lock.to_text();
    assert!(text.ends_with("}\n") && !text.contains("\"rev\": null"), "{text}");
    assert_eq!(Lock::parse(&text).expect("a lock"), lock);
}

#[test]
fn lock_refuses_text_that_is_not_a_lock_and_a_version_it_does_not_know() {
    assert!(matches!(Lock::parse("not json"), Err(LockError::Invalid(_))));
    assert!(matches!(Lock::parse("{\"version\": 99, \"accepted\": {}}"), Err(LockError::Version(99))));
    assert!(LockError::Version(99).to_string().contains("version 99"));
}

#[test]
fn fingerprint_is_twelve_hexadecimal_digits_of_the_lines_joined_by_newlines() {
    let print = fingerprint_of(["one"]);
    assert_eq!(print.len(), 12);
    assert!(print.chars().all(|digit| digit.is_ascii_hexdigit()));
    assert_ne!(print, fingerprint_of(["two"]));
    assert_eq!(fingerprint_of(["a", "b"]), fingerprint_of(["a\nb"]));
    assert_ne!(fingerprint_of(["a", "b"]), fingerprint_of(["ab"]));
}

#[test]
fn accepted_keeps_a_point_only_while_its_text_has_the_accepted_fingerprint() {
    let accepted = Accepted {
        points: BTreeMap::from([("p".to_owned(), fingerprint("one"))]),
        ..accepted()
    };
    assert!(accepted.keeps("p", "one"));
    assert!(!accepted.keeps("p", "two"));
    assert!(!accepted.keeps("other", "one"));
}

#[test]
fn fingerprint_of_one_text_is_the_fingerprint_of_that_text() {
    assert_eq!(fingerprint("one"), fingerprint_of(["one"]));
}
