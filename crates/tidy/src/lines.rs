//! Lines, offsets and whitespace.

/// The text between two byte offsets, or nothing where they are not a range of whole characters.
#[must_use]
pub fn slice(text: &str, from: usize, to: usize) -> &str {
    text.get(from..to).unwrap_or_default()
}

/// The text from a byte offset on.
#[must_use]
pub fn from_offset(text: &str, from: usize) -> &str {
    text.get(from..).unwrap_or_default()
}

/// Like Python's `str.splitlines`: no trailing empty line.
#[must_use]
pub fn split_lines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, character)) = chars.next() {
        if matches!(character, '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{2028}' | '\u{2029}' | '\u{85}') {
            lines.push(slice(text, start, at));
            start = at + character.len_utf8();
            if character == '\r' && matches!(chars.peek(), Some((_, '\n'))) {
                chars.next();
                start += 1;
            }
        }
    }
    lines.push(from_offset(text, start));
    if lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    lines
}

/// Each run of whitespace as one space, and the ends trimmed.
#[must_use]
pub fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A letter, a digit or an underscore.
#[must_use]
pub fn is_word(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// The byte offset of the start of each line.
#[must_use]
pub fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0];
    starts.extend(text.match_indices('\n').map(|(at, _)| at + 1));
    starts
}

/// The characters of a text with the Markdown emphasis marks (`` ` ``, `*`, `_`) left out and each run of white space as one space, the ends trimmed.
fn plain_chars(text: &str) -> impl Iterator<Item = char> {
    let mut pending_space = false;
    let mut started = false;
    text.chars()
        .filter(|character| !matches!(character, '`' | '*' | '_'))
        .flat_map(move |character| {
            if character.is_whitespace() {
                pending_space = started;
                return [None, None];
            }
            let spaced = std::mem::take(&mut pending_space);
            started = true;
            [spaced.then_some(' '), Some(character)]
        })
        .flatten()
}

/// Whether two texts are the same words, once emphasis marks are left out and white space is squeezed: how Markdown names are compared.
#[must_use]
pub fn same_plain(a: &str, b: &str) -> bool {
    plain_chars(a).eq(plain_chars(b))
}
