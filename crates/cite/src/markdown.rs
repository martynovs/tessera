//! A Markdown heading's section.

use tessera_tidy::{blocks, count_occurrences, from_offset, line_starts, same_plain, slice};

use crate::Found;

fn is_fence(row: &str) -> bool {
    let trimmed = row.trim_start();
    trimmed.starts_with("```") || trimmed.starts_with("~~~")
}

/// The heading a row is, as its level and its words: `#`s, white space, the words, and optional closing `#`s.
fn heading_of(row: &str) -> Option<(usize, &str)> {
    let level = row.chars().take_while(|character| *character == '#').count();
    if !(1..=6).contains(&level) || !row.chars().nth(level).is_some_and(char::is_whitespace) {
        return None;
    }
    let words = from_offset(row, level).trim_start().trim_end().trim_end_matches('#').trim_end();
    Some((level, words))
}

/// A Markdown heading's section: up to the next heading of its level or above.
pub(crate) fn markdown_items(source: &str, name: &str, line: Option<&str>) -> Vec<Found> {
    let starts = line_starts(source);
    // the row at an index, without its line break: the rows `source.split('\n')` gives
    let row = |index: usize| -> &str {
        let start = starts.get(index).copied().unwrap_or(source.len());
        let end = starts.get(index + 1).map_or(source.len(), |next| next - 1);
        slice(source, start, end)
    };
    let mut found = Vec::new();
    let mut fence = false;
    for index in 0..starts.len() {
        if is_fence(row(index)) {
            fence = !fence;
        }
        if fence {
            continue;
        }
        let Some((level, words)) = heading_of(row(index)) else { continue };
        if !same_plain(words, name) {
            continue;
        }
        let mut end = starts.len();
        let mut inside = false;
        for at in index + 1..starts.len() {
            if is_fence(row(at)) {
                inside = !inside;
            }
            if !inside && heading_of(row(at)).is_some_and(|(next_level, _)| next_level <= level) {
                end = at;
                break;
            }
        }
        let mut text = String::new();
        for at in index..end {
            let trimmed = row(at).trim_end();
            if !trimmed.is_empty() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(trimmed);
            }
        }
        // the heading and the paragraphs of the section that hold the line
        let way = line.and_then(|line| {
            let body_start = starts.get(index + 1).copied().unwrap_or(source.len());
            let body_end = if end < starts.len() {
                starts.get(end).map_or(source.len(), |next| next - 1)
            } else {
                source.len()
            };
            let body = slice(source, body_start, body_end.max(body_start));
            let mut way = String::new();
            for range in blocks(body) {
                let block = slice(body, range.start, range.end);
                if count_occurrences(block, line) > 0 {
                    if way.is_empty() {
                        way.push_str(row(index));
                    }
                    way.push('\n');
                    way.push_str(block.trim());
                }
            }
            (!way.is_empty()).then_some(way)
        });
        found.push(Found { text, way });
    }
    found
}
