//! The statements of a spec and of handbook pages: what evidence is evidence for.

use std::collections::HashMap;

use tessera_corpus::Source;
use tessera_tidy::{split_lines, squash};

use crate::config::Config;

/// A statement of a spec or a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    /// Its name: how evidence and claims point at it.
    pub id: String,
    /// What it says, with the white space squeezed.
    pub text: String,
    /// `path:line` where it starts.
    pub at: String,
}

/// Adds the words of a line to a squeezed text.
fn push_words(text: &mut String, line: &str) {
    for word in line.split_whitespace() {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(word);
    }
}

/// A heading of two to four `#`s, then one space: its optional `Requirement:` or `Scenario:` kind, and its title.
fn spec_heading(line: &str) -> Option<(Option<&str>, &str)> {
    let hashes = line.chars().take_while(|character| *character == '#').count();
    let rest = line.get(hashes..)?.strip_prefix(' ').filter(|_| (2..=4).contains(&hashes))?;
    for kind in ["Requirement", "Scenario"] {
        if let Some(title) = rest.strip_prefix(kind).and_then(|after| after.strip_prefix(": ")) {
            return Some((Some(kind), title));
        }
    }
    Some((None, rest))
}

/// Requirements and scenarios of an openspec spec. A requirement's text is what stands before its first scenario.
#[must_use]
pub fn spec_units(path: &str, text: &str) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    let mut requirement = String::new();
    let mut open = false;
    for (index, line) in split_lines(text).into_iter().enumerate() {
        let Some((kind, title)) = spec_heading(line) else {
            if open && let Some(unit) = units.last_mut() {
                push_words(&mut unit.text, line);
            }
            continue;
        };
        open = false;
        if kind == Some("Requirement") {
            title.trim().clone_into(&mut requirement);
        }
        let Some(kind) = kind else { continue };
        let id = if kind == "Requirement" {
            requirement.clone()
        } else {
            format!("{requirement} / {}", title.trim())
        };
        units.push(Unit {
            id,
            text: String::new(),
            at: format!("{path}:{}", index + 1),
        });
        open = true;
    }
    units
}

/// The language of a fenced block's opening line, when it is one: three or more backticks, white space, and the word after.
fn fence_language(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("```")?.trim_start_matches('`').trim_start();
    let end = rest
        .find(|character: char| !(character.is_alphanumeric() || character == '_'))
        .unwrap_or(rest.len());
    rest.get(..end)
}

/// A list item's marker: `-`, `*`, or digits and a dot, then white space.
fn list_marker_length(line: &str) -> Option<usize> {
    let trimmed = line.trim_start();
    let indent = line.len() - trimmed.len();
    let marker = if trimmed.starts_with(['-', '*']) {
        1
    } else {
        let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
        if digits > 0 && trimmed.get(digits..)?.starts_with('.') {
            digits + 1
        } else {
            return None;
        }
    };
    trimmed.get(marker..)?.starts_with(char::is_whitespace).then_some(indent + marker)
}

/// Whether a line is a list item from its first character: a marker, then white space.
fn starts_list(line: &str) -> bool {
    !line.starts_with(char::is_whitespace) && list_marker_length(line).is_some()
}

/// A heading's level and title: `#`s (one to six), white space, the rest.
fn page_heading(line: &str) -> Option<(usize, &str)> {
    let level = line.chars().take_while(|character| *character == '#').count();
    if !(1..=6).contains(&level) || !line.get(level..)?.starts_with(char::is_whitespace) {
        return None;
    }
    Some((level, line.get(level..)?.trim_start()))
}

/// A handbook page as paragraphs, list items, tables and fenced blocks, named by section and first words.
#[must_use]
pub fn page_units(path: &str, text: &str) -> Vec<Unit> {
    let name_of_page = path.rsplit('/').next().unwrap_or(path);
    let mut units = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut section = "intro";
    let mut block: Vec<&str> = Vec::new();
    let mut from = 0;
    let mut fence = false;
    let mut flush = |block: &mut Vec<&str>, section: &str, from: usize| {
        let Some(first) = block.first() else { return };
        let mut words = String::new();
        if let Some(language) = fence_language(first) {
            words.push_str(if language.is_empty() { "code" } else { language });
            words.push_str(" block ");
            words.push_str(&squash(block.get(1).copied().unwrap_or_default()));
        } else {
            let item = list_marker_length(first).and_then(|length| first.get(length..)).unwrap_or(first);
            for word in item.split_whitespace().take(6) {
                if !words.is_empty() {
                    words.push(' ');
                }
                words.push_str(word);
            }
        }
        let name = format!("{name_of_page} / {section} / {words}");
        let count = seen.entry(name.clone()).and_modify(|count| *count += 1).or_insert(1);
        let id = if *count > 1 { format!("{name} ({count})") } else { name };
        let mut said = String::new();
        for line in block.iter() {
            push_words(&mut said, line);
        }
        units.push(Unit {
            id,
            text: said,
            at: format!("{path}:{}", from + 1),
        });
        block.clear();
    };
    for (index, line) in split_lines(text).into_iter().enumerate() {
        if fence {
            block.push(line);
            if line.starts_with("```") {
                fence = false;
                flush(&mut block, section, from);
            }
            continue;
        }
        if let Some((level, title)) = page_heading(line) {
            flush(&mut block, section, from);
            if level > 1 {
                section = title.trim();
            }
            continue;
        }
        if line.trim().is_empty() {
            flush(&mut block, section, from);
            continue;
        }
        if line.starts_with("```") || starts_list(line) {
            flush(&mut block, section, from);
        }
        if block.is_empty() {
            from = index;
        }
        block.push(line);
        if line.starts_with("```") {
            fence = true;
        }
    }
    flush(&mut block, section, from);
    units
}

/// The statements of a capability: those of its spec, then those of its pages.
#[must_use]
pub fn units(source: &dyn Source, spec: &str, pages: &[String]) -> Vec<Unit> {
    let mut found = Vec::new();
    if let Some(text) = source.read(spec) {
        found.extend(spec_units(spec, &text));
    }
    for page in pages {
        if let Some(text) = source.read(page) {
            found.extend(page_units(page, &text));
        }
    }
    found
}

impl Config<'_> {
    /// The statements of the capability in a project.
    #[must_use]
    pub fn units(&self, source: &dyn Source) -> Vec<Unit> {
        units(source, self.spec, self.pages)
    }
}
