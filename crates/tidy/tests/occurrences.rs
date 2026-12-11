use tessera_tidy::{LARGE, count_occurrences};

#[test]
fn count_occurrences_counts_each_place_a_line_stands() {
    assert_eq!(count_occurrences("send(x);\nsend(x);", "send(x);"), 2);
}

#[test]
fn count_occurrences_takes_whole_words_only() {
    assert_eq!(count_occurrences("resend(x)", "send(x)"), 0);
    assert_eq!(count_occurrences("sender(x)", "send"), 0);
}

#[test]
fn count_occurrences_finds_a_line_however_it_is_wrapped() {
    assert_eq!(count_occurrences("call(\n    a,\n    b\n)", "call(a, b)"), 1);
}

#[test]
fn count_occurrences_needs_a_space_between_two_words() {
    assert_eq!(count_occurrences("letx = 1", "let x"), 0);
    assert_eq!(count_occurrences("let   x = 1", "let x"), 1);
}

#[test]
fn count_occurrences_of_an_empty_line_is_nothing() {
    assert_eq!(count_occurrences("anything", ""), 0);
    assert_eq!(count_occurrences("anything", "// only a comment"), 0);
}

#[test]
fn count_occurrences_counts_places_that_overlap() {
    assert_eq!(count_occurrences("a a a", "a a"), 2);
}

#[test]
fn large_is_sixty_lines() {
    assert_eq!(LARGE, 60);
}
