use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use fancy_regex::Regex;

use crate::GraphError;

thread_local! {
    static REGEXES: RefCell<HashMap<String, Rc<Regex>>> = RefCell::new(HashMap::new());
}

/// A rule's regex, compiled once: multi-line, with named groups and the look-around that the rules write.
pub fn regex(source: &str) -> Result<Rc<Regex>, GraphError> {
    if let Some(known) = REGEXES.with(|regexes| regexes.borrow().get(source).cloned()) {
        return Ok(known);
    }
    let compiled = Rc::new(
        Regex::new(&format!("(?m){}", source.replace("[^]", r"[\s\S]"))).map_err(|error| GraphError::Regex {
            pattern: source.to_owned(),
            message: error.to_string(),
        })?,
    );
    REGEXES.with(|regexes| regexes.borrow_mut().insert(source.to_owned(), Rc::clone(&compiled)));
    Ok(compiled)
}

/// The named groups of a match, by name. A group that took no part is empty, and so hides a query capture of the same name.
pub fn named_groups(regex: &Regex, captures: &fancy_regex::Captures<'_, str>) -> HashMap<String, String> {
    regex
        .capture_names()
        .flatten()
        .map(|name| (name.to_owned(), captures.name(name).map_or_else(String::new, |found| found.as_str().to_owned())))
        .collect()
}

/// A match: where it starts, its text, and its named groups.
pub type Found<'text> = (usize, &'text str, HashMap<String, String>);

/// Each match of the regex in the text, with what its named groups caught.
pub fn matches<'text>(regex: &Regex, text: &'text str) -> Result<Vec<Found<'text>>, GraphError> {
    let mut found = Vec::new();
    for captures in regex.captures_iter(text) {
        let captures = captures.map_err(|error| GraphError::Regex {
            pattern: regex.as_str().to_owned(),
            message: error.to_string(),
        })?;
        if let Some(whole) = captures.get(0) {
            found.push((whole.start(), whole.as_str(), named_groups(regex, &captures)));
        }
    }
    Ok(found)
}
