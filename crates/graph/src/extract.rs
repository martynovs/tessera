use std::collections::HashMap;

use tessera_cite::{Region, query_in, regions_in};
use tessera_corpus::Source;
use tessera_manifest::Side;
use tessera_tidy::{from_offset, slice};

use crate::GraphError;
use crate::regexes::{matches, regex};
use crate::values::{Item, Lines, give, names, shown};

/// The parts of a file a side reads: the whole, the items it names, or what lies between its `from` and `to`.
fn parts<'text>(path: &str, text: &'text str, side: &Side) -> Result<Vec<(usize, &'text str)>, GraphError> {
    if let Some(item) = &side.item {
        let regions = regions_in(path, text, item).ok_or_else(|| GraphError::NoGrammar {
            path: path.to_owned(),
            what: format!("item: {item}"),
        })?;
        return Ok(regions
            .into_iter()
            .map(|region| (region.start, slice(text, region.start, region.end)))
            .collect());
    }
    if side.from.is_some() || side.to.is_some() {
        if !std::path::Path::new(path)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
            && regions_in(path, "", "").is_some()
        {
            return Err(GraphError::CutByGrammar(path.to_owned()));
        }
        let mut start = 0;
        if let Some(from) = &side.from {
            let Some(found) = regex(from)?.find(text).map_err(|error| GraphError::Regex {
                pattern: from.clone(),
                message: error.to_string(),
            })?
            else {
                return Ok(Vec::new());
            };
            start = found.end();
        }
        let mut part = from_offset(text, start);
        if let Some(to) = &side.to
            && let Some(found) = regex(to)?.find(part).map_err(|error| GraphError::Regex {
                pattern: to.clone(),
                message: error.to_string(),
            })?
        {
            part = slice(part, 0, found.start());
        }
        return Ok(vec![(start, part)]);
    }
    Ok(vec![(0, text)])
}

/// What a tree-sitter query finds in one file, over the whole file or the items `item` names.
fn queried(path: &str, text: &str, side: &Side, query: &str, plain: bool) -> Result<Vec<Item>, GraphError> {
    let regions: Vec<Option<Region>> = match &side.item {
        Some(item) => regions_in(path, text, item)
            .ok_or_else(|| GraphError::NoGrammar {
                path: path.to_owned(),
                what: format!("item: {item}"),
            })?
            .into_iter()
            .map(Some)
            .collect(),
        None => vec![None],
    };
    let lines = Lines::of(text);
    let mut found = Vec::new();
    for region in regions {
        let matched = query_in(path, text, query, region, side.inline == Some(true))?.ok_or_else(|| GraphError::NoGrammar {
            path: path.to_owned(),
            what: "query".to_owned(),
        })?;
        for captured in matched {
            let at = format!("{path}:{}", lines.at(captured.at));
            let Some(take) = &side.take else {
                let mut groups = names(path);
                groups.extend(captured.captures);
                found.push(Item {
                    value: shown(&give(side, &groups), side, plain),
                    at,
                    groups,
                });
                continue;
            };
            let inside = side
                .within
                .as_ref()
                .and_then(|name| captured.captures.get(name))
                .ok_or_else(|| GraphError::TakeNeedsIn(path.to_owned()))?;
            for (_, _, groups) in matches(&*regex(take)?, inside)? {
                let mut all: HashMap<String, String> = names(path);
                all.extend(captured.captures.clone());
                all.extend(groups);
                found.push(Item {
                    value: shown(&give(side, &all), side, plain),
                    at: at.clone(),
                    groups: all,
                });
            }
        }
    }
    Ok(found)
}

/// What a side reads in one file.
///
/// # Errors
/// When the side cannot be read from this file: no grammar, a regex that is not valid, a query the grammar rejects.
pub fn extract_file(path: &str, text: &str, side: &Side) -> Result<Vec<Item>, GraphError> {
    extract_file_as(path, text, side, true)
}

/// What a side reads in one file, as the lists compare it (`plain`), or exactly as it is written: what a person reviews.
///
/// # Errors
/// When the side cannot be read from this file: no grammar, a regex that is not valid, a query the grammar rejects.
pub fn extract_file_as(path: &str, text: &str, side: &Side, plain: bool) -> Result<Vec<Item>, GraphError> {
    if let Some(query) = &side.query {
        return queried(path, text, side, query, plain);
    }
    let lines = Lines::of(text);
    let mut found = Vec::new();
    for (start, part) in parts(path, text, side)? {
        let cuts: Vec<usize> = match &side.block {
            Some(block) => matches(&*regex(block)?, part)?.into_iter().map(|(at, _, _)| at).collect(),
            None => vec![0],
        };
        for (index, &cut) in cuts.iter().enumerate() {
            let block = slice(part, cut, cuts.get(index + 1).copied().unwrap_or(part.len()));
            if let Some(has) = &side.has
                && !regex(has)?.is_match(block).map_err(|error| GraphError::Regex {
                    pattern: has.clone(),
                    message: error.to_string(),
                })?
            {
                continue;
            }
            let take = side.take.as_deref().unwrap_or("(?!)");
            for (at, _, groups) in matches(&*regex(take)?, block)? {
                let mut all = names(path);
                all.extend(groups);
                found.push(Item {
                    value: shown(&give(side, &all), side, plain),
                    at: format!("{path}:{}", lines.at(start + cut + at)),
                    groups: all,
                });
            }
        }
    }
    Ok(found)
}

/// What a side reads in the files it names.
///
/// # Errors
/// When a glob is not valid or a file cannot be read by the side.
pub fn extract(source: &dyn Source, side: &Side) -> Result<Vec<Item>, GraphError> {
    let mut items = Vec::new();
    for (path, text) in source.files(&side.files)? {
        items.extend(extract_file(&path, &text, side)?);
    }
    Ok(items)
}
