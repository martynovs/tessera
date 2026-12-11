use heck::{ToKebabCase, ToLowerCamelCase, ToSnakeCase, ToUpperCamelCase};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use tessera_tidy::{line_starts, slice};

use tessera_manifest::Side;

/// One value a side read, where, and what its groups caught.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Item {
    /// The value.
    pub value: String,
    /// `path:line` where it was read.
    pub at: String,
    /// The named groups of the match, and the captures of the query.
    pub groups: HashMap<String, String>,
}

/// The line a byte offset is on, found by bisection over the line starts of a text.
pub struct Lines(Vec<usize>);

impl Lines {
    /// The line starts of a text.
    #[must_use]
    pub fn of(text: &str) -> Self {
        Self(line_starts(text))
    }

    /// The line (counted from 1) that a byte offset is on.
    #[must_use]
    pub fn at(&self, offset: usize) -> usize {
        self.0.partition_point(|&start| start <= offset)
    }
}

/// The directory and the stem of a path.
pub fn names(path: &str) -> HashMap<String, String> {
    let (directory, file) = path.rsplit_once('/').unwrap_or(("", path));
    let directory = directory.rsplit('/').next().unwrap_or_default();
    let stem = file.rfind('.').map_or(file, |dot| slice(file, 0, dot));
    HashMap::from([("dir".to_owned(), directory.to_owned()), ("stem".to_owned(), stem.to_owned())])
}

/// The value a side gives: `$name`, `$NAME` upper-cased, `$dir` and `$stem` of the file.
pub fn give(side: &Side, groups: &HashMap<String, String>) -> String {
    fill_with(&side.give, |key| {
        groups
            .get(key)
            .cloned()
            .unwrap_or_else(|| groups.get(&key.to_lowercase()).map_or_else(String::new, |value| value.to_uppercase()))
    })
}

/// A template with `$name` replaced by what the groups hold, or nothing.
pub fn fill(template: &str, groups: &HashMap<String, String>) -> String {
    fill_with(template, |key| groups.get(key).cloned().unwrap_or_default())
}

fn fill_with(template: &str, value_of: impl Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(template.len());
    let mut chars = template.char_indices().peekable();
    while let Some((at, character)) = chars.next() {
        if character != '$' {
            out.push(character);
            continue;
        }
        if let Some((end, name, casing)) = conversion(template, at + 1) {
            let value = value_of(name);
            let converted = match casing {
                "snake" => value.to_snake_case(),
                "camel" => value.to_lower_camel_case(),
                "pascal" => value.to_upper_camel_case(),
                "kebab" => value.to_kebab_case(),
                _ => value,
            };
            out.push_str(&converted);
            while chars.peek().is_some_and(|(next, _)| *next < end) {
                chars.next();
            }
            continue;
        }
        let mut end = at + 1;
        while let Some(&(next, word)) = chars.peek() {
            if !(word.is_ascii_alphanumeric() || word == '_') {
                break;
            }
            end = next + word.len_utf8();
            chars.next();
        }
        if end == at + 1 {
            out.push('$');
        } else {
            out.push_str(&value_of(slice(template, at + 1, end)));
        }
    }
    out
}

fn conversion(template: &str, at: usize) -> Option<(usize, &str, &str)> {
    let body = template.get(at..)?.strip_prefix('{')?;
    let end = body.find('}')?;
    let (name, format) = body.get(..end)?.split_once(':')?;
    if name.is_empty() || !name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_') {
        return None;
    }
    Some((at + end + 2, name, format))
}

/// A value as the lists compare it: a path parameter's name is the writer's choice, and prose wraps anywhere.
pub fn plainly(value: &str, side: &Side) -> String {
    let mut braced = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(open) = rest.find('{') {
        match rest.get(open..).and_then(|from| from.find('}')) {
            Some(close) => {
                braced.push_str(slice(rest, 0, open));
                braced.push_str("{}");
                rest = rest.get(open + close + 1..).unwrap_or_default();
            }
            None => break,
        }
    }
    braced.push_str(rest);
    let plain = braced.split_whitespace().collect::<Vec<_>>().join(" ");
    if side.dashes == Some(true) { plain.replace('_', "-") } else { plain }
}

/// A value as a side gives it: as the lists compare it, or as it is written.
pub fn shown(value: &str, side: &Side, plain: bool) -> String {
    if plain { plainly(value, side) } else { value.to_owned() }
}
