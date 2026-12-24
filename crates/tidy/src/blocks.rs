//! A page cut into fenced blocks and paragraphs.

use std::ops::Range;

use crate::lines::{from_offset, line_starts, slice};

/// A page cut into fenced blocks (whole) and paragraphs, as the byte ranges of the page that each covers: nothing is copied.
#[must_use]
pub fn blocks(page: &str) -> Vec<Range<usize>> {
    let mut parts: Vec<(bool, usize, usize)> = Vec::new();
    let mut at = 0;
    while let Some((open, close)) = next_fence(page, at) {
        parts.push((false, at, open));
        parts.push((true, open, close));
        at = close;
    }
    parts.push((false, at, page.len()));
    let mut found = Vec::new();
    for (fenced, from, to) in parts {
        if fenced {
            found.push(from..to);
        } else {
            found.extend(paragraphs(slice(page, from, to)).into_iter().map(|piece| from + piece.start..from + piece.end));
        }
    }
    found.retain(|block| !slice(page, block.start, block.end).trim().is_empty());
    found
}

/// The next fenced block from `from`: from a line that starts with three backticks to the end of the next such line.
fn next_fence(page: &str, from: usize) -> Option<(usize, usize)> {
    let mut starts = line_starts(page)
        .into_iter()
        .filter(|&start| start >= from && from_offset(page, start).starts_with("```"));
    let open = starts.next()?;
    let close = starts.next()?;
    let end = from_offset(page, close).find('\n').map_or(page.len(), |newline| close + newline);
    Some((open, end))
}

/// The ranges of a text between the blank lines: where `\n\s*\n` splits it.
fn paragraphs(text: &str) -> Vec<Range<usize>> {
    let mut pieces = Vec::new();
    let mut piece_start = 0;
    let mut at = 0;
    while at < text.len() {
        let rest = from_offset(text, at);
        let run = rest
            .char_indices()
            .find(|(_, character)| !character.is_whitespace())
            .map_or(rest.len(), |(end, _)| end);
        let whitespace = slice(rest, 0, run);
        if let (Some(first), Some(last)) = (whitespace.find('\n'), whitespace.rfind('\n'))
            && last > first
        {
            pieces.push(piece_start..at + first);
            piece_start = at + last + 1;
        }
        at += run.max(rest.chars().next().map_or(1, char::len_utf8));
    }
    pieces.push(piece_start..text.len());
    pieces
}
