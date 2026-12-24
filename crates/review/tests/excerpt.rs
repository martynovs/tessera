use tessera_review::excerpt;

#[test]
fn excerpt_keeps_a_short_statement_whole() {
    assert_eq!(excerpt("It SHALL refuse."), "It SHALL refuse.");
}

#[test]
fn excerpt_keeps_what_is_exactly_the_limit() {
    let text = "a".repeat(220);
    assert_eq!(excerpt(&text), text);
}

#[test]
fn excerpt_cuts_a_long_statement_with_an_ellipsis() {
    let text = format!("{}{}", "a".repeat(219), "bcd");
    assert_eq!(excerpt(&text), format!("{}b …", "a".repeat(219)));
}

#[test]
fn excerpt_drops_the_space_before_the_ellipsis() {
    let text = format!("{} {}", "a".repeat(219), "more words here");
    assert_eq!(excerpt(&text), format!("{} …", "a".repeat(219)));
}

#[test]
fn excerpt_counts_characters_not_bytes() {
    let text = "é".repeat(221);
    assert_eq!(excerpt(&text), format!("{} …", "é".repeat(220)));
}
