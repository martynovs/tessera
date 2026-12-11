//! Text without the comments a Rust-like language has.

use crate::lines::{from_offset, is_word, slice, split_lines};

/// The text without the comments a Rust-like language has, and with its strings and characters whole: `"a // b"` is a string, `// "a` a comment.
#[must_use]
pub fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let rest = from_offset(text, at);
        if let Some(length) = literal_length(text, at) {
            out.push_str(slice(text, at, at + length));
            at += length;
        } else if let Some(length) = comment_length(rest) {
            at += length;
        } else if let Some(character) = rest.chars().next() {
            out.push(character);
            at += character.len_utf8();
        } else {
            break;
        }
    }
    out
}

/// The length of the raw string, string or character literal that starts at `at`.
pub fn literal_length(text: &str, at: usize) -> Option<usize> {
    let rest = from_offset(text, at);
    let first = rest.chars().next()?;
    let previous_is_word = text.get(..at).and_then(|before| before.chars().next_back()).is_some_and(is_word);
    if first == 'r' && !previous_is_word {
        let hashes = rest.chars().skip(1).take_while(|character| *character == '#').count();
        if rest.chars().nth(1 + hashes) == Some('"') {
            let closing = format!("\"{}", "#".repeat(hashes));
            let body = from_offset(rest, 2 + hashes);
            return body.find(&closing).map(|end| 2 + hashes + end + closing.len());
        }
        return None;
    }
    if first == '"' {
        let mut chars = rest.char_indices().skip(1);
        while let Some((index, character)) = chars.next() {
            match character {
                '\\' => {
                    chars.next()?;
                }
                '"' => return Some(index + 1),
                _ => {}
            }
        }
        return None;
    }
    if first == '\'' {
        let mut chars = rest.char_indices().skip(1);
        let (_, body) = chars.next()?;
        let (end, close) = if body == '\\' {
            chars.next()?;
            chars.next()?
        } else if body == '\'' || body == '\n' {
            return None;
        } else {
            chars.next()?
        };
        return (close == '\'').then_some(end + 1);
    }
    None
}

/// The length of the comment that starts the text, `//` to the end of the line or `/* … */`.
fn comment_length(rest: &str) -> Option<usize> {
    if rest.starts_with("//") {
        return Some(rest.find('\n').unwrap_or(rest.len()));
    }
    if rest.starts_with("/*") {
        return from_offset(rest, 2).find("*/").map(|end| end + 4);
    }
    None
}

/// Drop comments, blank lines and trailing space, so that only a change of substance calls for review.
#[must_use]
pub fn tidy(text: &str) -> String {
    split_lines(&without_comments(text))
        .into_iter()
        .filter(|line| !line.trim().is_empty())
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}
