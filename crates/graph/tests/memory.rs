use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use tessera_corpus::MemorySource;
use tessera_graph::{GraphError, Item, Memory, Reading, check_all};
use tessera_manifest::Sections;

/// A memory held in a map, that counts what it is asked.
#[derive(Default)]
struct Shelf {
    kept: RefCell<HashMap<String, Vec<u8>>>,
    recalled: Cell<usize>,
}

impl Memory for Shelf {
    fn recall(&self, name: &str) -> Option<Vec<u8>> {
        self.recalled.set(self.recalled.get() + 1);
        self.kept.borrow().get(name).cloned()
    }

    fn keep(&self, name: &str, bytes: &[u8]) {
        self.kept.borrow_mut().insert(name.to_owned(), bytes.to_vec());
    }
}

fn item(value: &str) -> Item {
    Item {
        value: value.to_owned(),
        at: "a.txt:1".to_owned(),
        groups: HashMap::from([("w".to_owned(), value.to_owned())]),
    }
}

fn read_once(memory: Option<&dyn Memory>, text: &str, reads: &Cell<usize>) -> Vec<Item> {
    let mut reading = Reading::of(memory, text);
    let items = reading
        .items("a.txt", "side", || {
            reads.set(reads.get() + 1);
            Ok(vec![item("one")])
        })
        .expect("a reading that works");
    reading.keep();
    items
}

#[test]
fn reading_finds_what_an_earlier_run_kept() {
    let shelf = Shelf::default();
    let reads = Cell::new(0);
    let first = read_once(Some(&shelf), "text", &reads);
    let second = read_once(Some(&shelf), "text", &reads);
    assert_eq!(reads.get(), 1);
    assert_eq!(first[0].value, second[0].value);
    assert_eq!(second[0].groups.get("w").map(String::as_str), Some("one"));
}

#[test]
fn reading_reads_again_when_the_text_changes() {
    let shelf = Shelf::default();
    let reads = Cell::new(0);
    read_once(Some(&shelf), "text", &reads);
    read_once(Some(&shelf), "other text", &reads);
    assert_eq!(reads.get(), 2);
}

#[test]
fn reading_reads_again_for_another_side_or_path() {
    let shelf = Shelf::default();
    let reads = Cell::new(0);
    let mut reading = Reading::of(Some(&shelf), "text");
    for (path, key) in [("a.txt", "side"), ("a.txt", "other"), ("b.txt", "side")] {
        reading
            .items(path, key, || {
                reads.set(reads.get() + 1);
                Ok(Vec::new())
            })
            .expect("a reading that works");
    }
    reading.keep();
    assert_eq!(reads.get(), 3);
}

#[test]
fn reading_without_a_memory_always_reads_and_hashes_nothing() {
    let reads = Cell::new(0);
    read_once(None, "text", &reads);
    read_once(None, "text", &reads);
    assert_eq!(reads.get(), 2);
}

#[test]
fn reading_does_not_keep_a_failure() {
    let shelf = Shelf::default();
    let mut reading = Reading::of(Some(&shelf), "text");
    let failed = reading.items("a.txt", "side", || Err(GraphError::TakeNeedsIn("a.txt".to_owned())));
    failed.expect_err("a read that fails");
    reading.keep();
    assert!(shelf.kept.borrow().is_empty());
}

#[test]
fn reading_ignores_what_it_cannot_make_sense_of() {
    let shelf = Shelf::default();
    let reads = Cell::new(0);
    read_once(Some(&shelf), "text", &reads);
    for bytes in shelf.kept.borrow_mut().values_mut() {
        *bytes = b"not json".to_vec();
    }
    read_once(Some(&shelf), "text", &reads);
    assert_eq!(reads.get(), 2);
}

#[test]
fn check_all_answers_the_same_from_the_memory() {
    let mut sections = Sections::default();
    sections
        .add(
            concat!(
                "checks:\n  - name: words\n    same:\n",
                "      - {files: [a.txt], take: '(?<w>[a-z]+)', give: '$w'}\n",
                "      - {files: [b.txt], take: '(?<w>[a-z]+)', give: '$w'}\n"
            ),
            "checks.yaml",
        )
        .expect("a valid check");
    let project = MemorySource::new([("a.txt", "one two"), ("b.txt", "one three")]);
    let shelf = Shelf::default();
    let first = check_all(&project, &sections.checks, Some(&shelf)).expect("the first run");
    assert!(!shelf.kept.borrow().is_empty());
    let second = check_all(&project, &sections.checks, Some(&shelf)).expect("the second run");
    let bare = check_all(&project, &sections.checks, None).expect("a run without a memory");
    assert_ne!(first[0].len(), 0);
    assert_eq!(first, second);
    assert_eq!(first, bare);
}
