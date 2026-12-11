//! The outline of a file, as the `tree` command shows it.

use tessera_cite::{Options, OutlineError, outline};

const RUST: &str = "/// a doc\npub fn place(id: u32) -> bool {\n    seen(id)\n}\n";

#[test]
fn a_rust_file_shows_each_named_node_with_its_line_and_field() {
    let shown = outline("a.rs", RUST, Options::default()).expect("outline");
    assert!(shown.contains("    1  (source_file)"), "{shown}");
    assert!(shown.contains("    2    (function_item)"), "{shown}");
    assert!(shown.contains("name: (identifier) \"place\""), "{shown}");
}

#[test]
fn anonymous_nodes_are_shown_only_when_asked_for() {
    let plain = outline("a.rs", RUST, Options::default()).expect("outline");
    let all = outline(
        "a.rs",
        RUST,
        Options {
            anonymous: true,
            ..Options::default()
        },
    )
    .expect("outline");
    assert!(!plain.contains("\"fn\""));
    assert!(all.contains("(\"fn\") \"fn\""), "{all}");
}

#[test]
fn lines_narrow_what_is_shown() {
    let shown = outline(
        "a.rs",
        RUST,
        Options {
            from: Some(3),
            to: Some(3),
            ..Options::default()
        },
    )
    .expect("outline");
    assert!(shown.contains("(call_expression)"), "{shown}");
    assert!(!shown.contains("\"place\""), "{shown}");
}

#[test]
fn whitespace_runs_become_one_space_and_the_ends_are_kept() {
    let shown = outline("a.rs", "///   a   doc\nfn f() {}\n", Options::default()).expect("outline");
    assert!(shown.contains("(doc_comment) \" a doc \""), "{shown}");
}

#[test]
fn a_long_text_is_cut() {
    let source = format!("/// {}\n", "word ".repeat(40));
    let shown = outline("a.rs", &source, Options::default()).expect("outline");
    assert!(shown.contains("...\""), "{shown}");
}

#[test]
fn markdown_inline_shows_code_spans() {
    let shown = outline(
        "a.md",
        "An order is kept, see `place`.\n",
        Options {
            inline: true,
            ..Options::default()
        },
    )
    .expect("outline");
    assert!(shown.contains("(code_span)"), "{shown}");
}

#[test]
fn markdown_block_shows_sections() {
    let shown = outline("a.md", "# Shop\n\ntext\n", Options::default()).expect("outline");
    assert!(shown.contains("(atx_heading)"), "{shown}");
}

#[test]
fn a_file_no_grammar_reads_has_no_outline() {
    assert!(matches!(outline("image.png", "", Options::default()), Err(OutlineError::NoGrammar(_))));
}

#[test]
fn only_markdown_has_an_inline_layer() {
    assert!(matches!(
        outline(
            "a.rs",
            RUST,
            Options {
                inline: true,
                ..Options::default()
            }
        ),
        Err(OutlineError::NoInlineLayer(_))
    ));
}
