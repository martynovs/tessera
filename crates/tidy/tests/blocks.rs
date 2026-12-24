use tessera_tidy::{blocks, slice};

fn texts(page: &str) -> Vec<&str> {
    blocks(page).into_iter().map(|range| slice(page, range.start, range.end)).collect()
}

#[test]
fn blocks_cuts_a_page_at_blank_lines() {
    assert_eq!(texts("one\ntwo\n\nthree"), ["one\ntwo", "three"]);
}

#[test]
fn blocks_keeps_a_fenced_block_whole_with_its_blank_lines() {
    let page = "before\n\n```\ncode\n\nmore\n```\n\nafter";
    assert_eq!(texts(page), ["before", "```\ncode\n\nmore\n```", "after"]);
}

#[test]
fn blocks_of_a_blank_page_is_empty() {
    assert_eq!(blocks("").len(), 0);
    assert_eq!(blocks("\n\n \n").len(), 0);
}

#[test]
fn blocks_reads_an_unclosed_fence_as_text() {
    assert_eq!(texts("a\n\n```\nb"), ["a", "```\nb"]);
}
