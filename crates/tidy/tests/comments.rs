use tessera_tidy::{tidy, without_comments};

#[test]
fn without_comments_drops_line_comments() {
    assert_eq!(without_comments("a // note\nb"), "a \nb");
}

#[test]
fn without_comments_drops_block_comments() {
    assert_eq!(without_comments("a /* note */ b"), "a  b");
}

#[test]
fn without_comments_keeps_what_a_string_holds() {
    assert_eq!(without_comments("let s = \"a // b\";"), "let s = \"a // b\";");
    assert_eq!(without_comments("let s = \"a /* b */\";"), "let s = \"a /* b */\";");
}

#[test]
fn without_comments_drops_a_comment_that_holds_a_quote() {
    assert_eq!(without_comments("a // \"b\nc"), "a \nc");
}

#[test]
fn without_comments_keeps_raw_strings_and_characters_whole() {
    assert_eq!(without_comments("r#\"a // b\"# x"), "r#\"a // b\"# x");
    assert_eq!(without_comments("let c = '\"'; // end"), "let c = '\"'; ");
}

#[test]
fn tidy_drops_comments_blank_lines_and_trailing_space() {
    assert_eq!(tidy("a  // note\n\n// all comment\nb   \n"), "a\nb");
}

#[test]
fn tidy_of_only_comments_is_empty() {
    assert_eq!(tidy("// one\n/* two */\n"), "");
}

#[test]
fn without_comments_keeps_an_escaped_quote_inside_a_string() {
    assert_eq!(without_comments(r#"let s = "a\"// b"; // end"#), r#"let s = "a\"// b"; "#);
}

#[test]
fn without_comments_keeps_an_escaped_character_literal() {
    assert_eq!(without_comments(r"let c = '\n'; // end"), r"let c = '\n'; ");
    assert_eq!(without_comments(r"let c = '\''; // end"), r"let c = '\''; ");
}

#[test]
fn without_comments_reads_a_lifetime_as_text() {
    assert_eq!(without_comments("fn f<'a>(x: &'a str) {} // end"), "fn f<'a>(x: &'a str) {} ");
}

#[test]
fn without_comments_does_not_read_a_word_ending_in_r_as_a_raw_string() {
    assert_eq!(without_comments("for_r\"x\" // end"), "for_r\"x\" ");
    assert_eq!(without_comments("r + 1 // end"), "r + 1 ");
}

#[test]
fn without_comments_keeps_a_raw_string_without_hashes() {
    assert_eq!(without_comments("r\"a // b\" // end"), "r\"a // b\" ");
}

#[test]
fn without_comments_keeps_what_follows_an_unterminated_string_or_raw_string() {
    assert_eq!(without_comments("a \"b // c"), "a \"b ");
    assert_eq!(without_comments("a r#\"b // c"), "a r#\"b ");
}

#[test]
fn without_comments_keeps_an_unclosed_block_comment() {
    assert_eq!(without_comments("a /* b"), "a /* b");
}

#[test]
fn without_comments_keeps_an_unterminated_character_literal() {
    assert_eq!(without_comments("a '"), "a '");
    assert_eq!(without_comments("a ''"), "a ''");
}
