use std::fs;

use crate::support::{Fixture, run};

#[test]
fn schema_is_printed_when_no_file_is_named() {
    let printed = run(&["schema"]);
    assert_eq!(printed.code, Some(0));
    assert!(printed.out.contains("\"title\": \"SectionsFile\""), "{}", printed.out);
}

#[test]
fn schema_is_written_to_the_file_named() {
    let printed = run(&["schema"]);
    let fixture = Fixture::empty();
    let file = fixture.cache().with_extension("json");
    let written = run(&["schema", "--out", file.to_str().expect("text")]);
    assert_eq!(written.code, Some(0));
    assert_eq!(written.out, "");
    assert_eq!(fs::read_to_string(&file).expect("the schema"), printed.out);
}
