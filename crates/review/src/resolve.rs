//! The text a reference points at, and what is watched of it.

use std::fmt::Write as _;
use tessera_cite::{items_in, whole_file};
use tessera_corpus::Source;
use tessera_tidy::{count_occurrences, split_lines, tidy};

/// The text a reference points at: `path`, `path#item`, or `path#item@@line` to watch a long item only along the way to one of its lines. A
/// name that stands for several items is refused rather than guessed.
///
/// # Errors
/// What is wrong with the reference, as the reviewer reads it.
pub fn resolve(source: &dyn Source, reference: &str) -> Result<String, String> {
    let (target, line) = match reference.split_once("@@") {
        Some((target, rest)) => (target, Some(rest.split("@@").next().unwrap_or(rest))),
        None => (reference, None),
    };
    let (path, name) = match target.split_once('#') {
        Some((path, name)) => (path, Some(name)),
        None => (target, None),
    };
    let Some(text) = source.read(path) else {
        return Err(format!("no file {path}"));
    };
    let Some(name) = name else {
        return Ok(whole_file(path, &text).unwrap_or_else(|| tidy(&text)));
    };
    let Some(mut found) = items_in(path, &text, name, line) else {
        return Err(format!("cannot look inside {path}"));
    };
    if found.len() != 1 {
        return Err(if found.is_empty() {
            format!("no {name} in {path}")
        } else {
            format!("{name} is {} items in {path}", found.len())
        });
    }
    let Some(only) = found.pop() else {
        return Err(format!("no {name} in {path}"));
    };
    let Some(line) = line else { return Ok(only.text) };
    let places = count_occurrences(&only.text, line);
    if places != 1 {
        return Err(format!("\"{line}\" is {places} times in {name}"));
    }
    only.way.ok_or_else(|| format!("cannot follow \"{line}\" through {name}"))
}

/// A row that only closes brackets: `}`, `);`, `]`.
fn closes_only(row: &str) -> bool {
    let trimmed = row.trim();
    let closing = trimmed.strip_suffix([';', ',']).unwrap_or(trimmed);
    !closing.is_empty() && closing.chars().all(|character| matches!(character, '}' | ')' | ']'))
}

/// A row that says nothing of what an item is: an attribute, or a line that only closes a bracket.
fn is_noise(row: &str) -> bool {
    let trimmed = row.trim_start();
    trimmed.starts_with("#[") || trimmed.starts_with("#![") || closes_only(row)
}

/// What is watched of an item when the whole of it is: its declaration, to the opening brace or the semicolon, and how many lines follow.
#[must_use]
pub fn watches(source: &dyn Source, at: &str) -> Option<String> {
    let text = resolve(source, at).ok()?;
    let rows: Vec<&str> = split_lines(&text).into_iter().filter(|row| !is_noise(row)).collect();
    let mut end = 0;
    while end + 1 < rows.len() && !rows.get(end).is_some_and(|row| row.trim_end().ends_with(['{', ';', '='])) {
        end += 1;
    }
    let mut head = String::new();
    for row in rows.iter().take(end + 1) {
        for word in row.split_whitespace() {
            if !head.is_empty() {
                head.push(' ');
            }
            head.push_str(word);
        }
    }
    if head.chars().count() > 200 {
        head = head.chars().take(200).collect::<String>();
        head.push_str(" …");
    }
    let more = rows.len().saturating_sub(end + 1);
    if more > 0 {
        write!(head, "  (+{more} lines)").expect("writing to a String cannot fail");
    }
    Some(head)
}
