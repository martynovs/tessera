use tessera_tidy::{from_offset, is_word, line_starts, same_plain, slice, split_lines, squash};

#[test]
fn slice_cuts_between_two_offsets() {
    assert_eq!(slice("hello world", 6, 11), "world");
}

#[test]
fn slice_is_empty_where_the_offsets_are_not_a_range_of_whole_characters() {
    assert_eq!(slice("héllo", 1, 2), "");
    assert_eq!(slice("abc", 2, 9), "");
    assert_eq!(slice("abc", 2, 1), "");
}

#[test]
fn from_offset_cuts_from_an_offset_on() {
    assert_eq!(from_offset("hello world", 6), "world");
    assert_eq!(from_offset("hello", 9), "");
    assert_eq!(from_offset("héllo", 2), "");
}

#[test]
fn split_lines_has_no_trailing_empty_line() {
    assert_eq!(split_lines("a\nb\n"), ["a", "b"]);
    assert_eq!(split_lines("a\n\nb"), ["a", "", "b"]);
    assert_eq!(split_lines("").len(), 0);
}

#[test]
fn split_lines_reads_a_carriage_return_and_a_line_feed_as_one_break() {
    assert_eq!(split_lines("a\r\nb\rc"), ["a", "b", "c"]);
}

#[test]
fn split_lines_reads_the_unicode_breaks() {
    assert_eq!(split_lines("a\u{2028}b\u{85}c"), ["a", "b", "c"]);
}

#[test]
fn squash_makes_each_run_of_whitespace_one_space() {
    assert_eq!(squash("  a \t b\n\nc  "), "a b c");
    assert_eq!(squash(" \n "), "");
}

#[test]
fn is_word_takes_letters_digits_and_underscores() {
    assert!(is_word('a') && is_word('Z') && is_word('7') && is_word('_') && is_word('é'));
    assert!(!is_word('-') && !is_word(' ') && !is_word('('));
}

#[test]
fn line_starts_has_the_offset_of_each_line() {
    assert_eq!(line_starts("ab\ncd\n\nef"), [0, 3, 6, 7]);
    assert_eq!(line_starts(""), [0]);
}

#[test]
fn same_plain_ignores_emphasis_marks_and_spacing() {
    assert!(same_plain("a **bold**  `name`", "a bold name"));
    assert!(same_plain("snake_case", "snakecase"));
    assert!(same_plain("  x\n y ", "x y"));
}

#[test]
fn same_plain_tells_different_words_apart() {
    assert!(!same_plain("a b", "ab"));
    assert!(!same_plain("a b", "a c"));
    assert!(!same_plain("a", "a b"));
}
