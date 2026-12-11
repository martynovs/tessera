use std::borrow::Cow;
use std::collections::HashMap;

use tessera_cite::{Region, query_in, regions_in, supports_items};
use tessera_corpus::Source;
use tessera_manifest::{OneOrList, Place};

use crate::GraphError;
use crate::regexes::{matches, regex};
use crate::values::{fill, names};

/// One span selected in a project file, and the query captures in it.
#[derive(Debug)]
pub struct Block {
    /// Byte positions in the original file.
    pub range: Region,
    /// Query captures, by name.
    pub groups: HashMap<String, String>,
}

/// The files named by a selector.
///
/// # Errors
/// When the selector does not specify exactly one of `file` and `files` or a glob is invalid.
pub fn files<'a>(source: &'a dyn Source, place: &Place) -> Result<Vec<(String, Cow<'a, str>)>, GraphError> {
    match (&place.file, &place.files) {
        (Some(file), None) => Ok(source.read(file).map(|text| (file.clone(), text)).into_iter().collect()),
        (None, Some(paths)) => Ok(source.files(paths.as_slice())?),
        _ => Err(GraphError::Selector("specify exactly one of `file` and `files`".to_owned())),
    }
}

/// Finds the original spans of the query or item. A regex-only selector starts with the whole window.
///
/// # Errors
/// When the query is invalid, an item has no grammar, or the selector combines a query with an item.
pub fn blocks(path: &str, text: &str, place: &Place, within: Region) -> Result<Vec<Block>, GraphError> {
    match (&place.item, &place.query) {
        (Some(item), None) => Ok(regions_in(path, text, item)
            .filter(|_| supports_items(path))
            .ok_or_else(|| GraphError::Selector(format!("{path}: named items are not supported; use `query`")))?
            .into_iter()
            .filter(|range| range.start >= within.start && range.end <= within.end)
            .map(|range| Block { range, groups: names(path) })
            .collect()),
        (None, Some(queries)) => query_blocks(path, text, queries, within, place.inline.unwrap_or_default()),
        (None, None) => Ok(vec![Block {
            range: within,
            groups: names(path),
        }]),
        (Some(_), Some(_)) => Err(GraphError::Selector("specify `query` or `item`, not both".to_owned())),
    }
}

fn query_blocks(path: &str, text: &str, queries: &OneOrList<String>, within: Region, inline: bool) -> Result<Vec<Block>, GraphError> {
    let mut out = Vec::new();
    for query in queries.as_slice() {
        let captured = query_in(path, text, query, Some(within), inline)?.ok_or_else(|| GraphError::NoGrammar {
            path: path.to_owned(),
            what: "query".to_owned(),
        })?;
        let mut blocks = Vec::new();
        for capture in captured {
            let range = capture
                .region
                .ok_or_else(|| GraphError::Selector(format!("{path}: query must capture the text to read")))?;
            let mut groups = names(path);
            groups.extend(capture.captures);
            blocks.push(Block { range, groups });
        }
        if blocks.is_empty() {
            return Ok(Vec::new());
        }
        out.extend(blocks);
    }
    Ok(out)
}

/// One match of `take`, with its projected text and captures.
#[derive(Debug)]
pub struct Taken<'a> {
    /// The start within the input text.
    pub start: usize,
    /// The actual text matched by the regex, before `give`.
    pub matched: &'a str,
    /// The text after `give`, if one was supplied.
    pub given: Option<String>,
    /// Named regex captures.
    pub groups: HashMap<String, String>,
}

/// Applies `take` and `give` to block text, preserving the original text by default.
///
/// # Errors
/// When the regex is invalid or fails to run.
pub fn take<'a>(place: &Place, text: &'a str, block: &Block) -> Result<Vec<Taken<'a>>, GraphError> {
    let captures = &block.groups;
    if let Some(pattern) = &place.take {
        return Ok(matches(&*regex(pattern)?, text)?
            .into_iter()
            .map(|(start, matched, groups)| {
                let mut all = captures.clone();
                all.extend(groups);
                Taken {
                    start,
                    matched,
                    given: place.give.as_ref().map(|template| fill(template, &all)),
                    groups: all,
                }
            })
            .collect());
    }
    Ok(vec![Taken {
        start: 0,
        matched: text,
        given: place.give.as_ref().map(|template| fill(template, captures)),
        groups: captures.clone(),
    }])
}
