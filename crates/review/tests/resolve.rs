use tessera_corpus::MemorySource;
use tessera_review::{resolve, watches};

use crate::support::{LIB, project};

#[test]
fn resolve_a_path_gives_the_file_without_its_comments() {
    assert_eq!(
        resolve(&project(), "src/lib.rs"),
        Ok("pub fn answer() -> u32 {\nlet x = 1;\nx + 41\n}".to_owned())
    );
}

#[test]
fn resolve_a_path_with_an_item_gives_the_item() {
    assert_eq!(
        resolve(&project(), "src/lib.rs#answer"),
        Ok("pub fn answer() -> u32 {\nlet x = 1;\nx + 41\n}".to_owned())
    );
}

#[test]
fn resolve_follows_a_line_through_the_item() {
    assert_eq!(
        resolve(&project(), "src/lib.rs#answer@@x + 41"),
        Ok("pub fn answer() -> u32\nx + 41".to_owned())
    );
    assert_eq!(
        resolve(&project(), "src/lib.rs#answer@@let"),
        Ok("pub fn answer() -> u32\nlet x = 1;".to_owned())
    );
}

#[test]
fn resolve_refuses_a_line_that_is_not_there() {
    assert_eq!(
        resolve(&project(), "src/lib.rs#answer@@nothing"),
        Err("\"nothing\" is 0 times in answer".to_owned())
    );
}

#[test]
fn resolve_refuses_a_line_that_is_there_twice() {
    let project = MemorySource::new([("a.rs", "fn f() {\n    g();\n    g();\n}\n")]);
    assert_eq!(resolve(&project, "a.rs#f@@g();"), Err("\"g();\" is 2 times in f".to_owned()));
}

#[test]
fn resolve_refuses_a_name_that_stands_for_several_items() {
    let project = MemorySource::new([("a.rs", format!("{LIB}\n{LIB}").as_str())]);
    assert_eq!(resolve(&project, "a.rs#answer"), Err("answer is 2 items in a.rs".to_owned()));
}

#[test]
fn resolve_refuses_a_name_that_is_not_there() {
    assert_eq!(resolve(&project(), "src/lib.rs#missing"), Err("no missing in src/lib.rs".to_owned()));
}

#[test]
fn resolve_refuses_a_file_that_is_not_there() {
    assert_eq!(resolve(&project(), "gone.rs#x"), Err("no file gone.rs".to_owned()));
}

#[test]
fn resolve_refuses_to_look_inside_a_file_the_tool_has_no_grammar_for() {
    let project = MemorySource::new([("notes.txt", "a  b\n")]);
    assert_eq!(resolve(&project, "notes.txt#x"), Err("cannot look inside notes.txt".to_owned()));
    assert_eq!(resolve(&project, "notes.txt"), Ok("a  b".to_owned()));
}

#[test]
fn resolve_a_markdown_section_gives_its_heading_and_text() {
    let project = MemorySource::new([("page.md", "# T\n\n## Sec\n\nText here.\n")]);
    assert_eq!(resolve(&project, "page.md#Sec"), Ok("## Sec\nText here.".to_owned()));
}

#[test]
fn watches_is_the_declaration_and_how_many_lines_follow() {
    assert_eq!(
        watches(&project(), "src/lib.rs#answer"),
        Some("pub fn answer() -> u32 {  (+2 lines)".to_owned())
    );
}

#[test]
fn watches_leaves_out_attributes_and_closing_rows() {
    let project = MemorySource::new([("a.rs", "#[inline]\npub fn f() {\n}\n")]);
    assert_eq!(watches(&project, "a.rs#f"), Some("pub fn f() {".to_owned()));
}

#[test]
fn watches_joins_a_declaration_over_several_rows() {
    let project = MemorySource::new([("a.rs", "pub fn f(\n    a: u32,\n    b: u32,\n) -> u32 {\n    a + b\n}\n")]);
    assert_eq!(watches(&project, "a.rs#f"), Some("pub fn f( a: u32, b: u32, ) -> u32 {  (+1 lines)".to_owned()));
}

#[test]
fn watches_cuts_a_long_declaration() {
    let mut parameters = String::new();
    for index in 0..40 {
        parameters.push_str("    parameter_");
        parameters.push_str(&index.to_string());
        parameters.push_str(": u32,\n");
    }
    let project = MemorySource::new([("a.rs", format!("pub fn f(\n{parameters}) -> u32 {{\n    0\n}}\n").as_str())]);
    let watched = watches(&project, "a.rs#f").expect("a declaration");
    assert!(watched.contains(" …"));
    assert!(watched.chars().count() < 260);
}

#[test]
fn watches_nothing_of_a_reference_that_does_not_resolve() {
    assert_eq!(watches(&project(), "gone.rs#x"), None);
}
