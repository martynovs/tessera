//! Where the items are in a file.

use tessera_cite::regions_in;

#[test]
fn regions_in_give_the_byte_range_of_each_item_as_a_reader_takes_it() {
    let source = "export const total = 1;\nfunction total2() {}\n";
    let regions = regions_in("a.ts", source, "total").expect("typescript");
    assert_eq!(regions.len(), 1);
    let region = regions.first().expect("one region");
    assert_eq!(region.start, 0);
    assert_eq!(&source.as_bytes()[region.start..region.end], b"export const total = 1;");
}

#[test]
fn regions_in_a_markdown_file_are_its_sections_by_heading() {
    let source = "# One\n\ntext\n\n## Two\n\nmore\n";
    let regions = regions_in("a.md", source, "Two").expect("markdown");
    assert_eq!(regions.len(), 1);
    assert_eq!(regions.first().map(|region| region.start), Some(source.find("## Two").expect("heading")));
}

#[test]
fn regions_in_a_format_with_no_items_are_empty() {
    assert_eq!(regions_in("a.json", "{\"a\": 1}", "a").expect("json").len(), 0);
}

#[test]
fn regions_in_a_file_no_grammar_reads_are_none() {
    assert!(regions_in("a.png", "", "a").is_none());
}
