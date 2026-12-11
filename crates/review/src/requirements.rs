use std::collections::{BTreeMap, HashMap};

use serde::Serialize;
use tessera_cite::Region;
use tessera_corpus::Source;
use tessera_graph::{GraphError, Lines, blocks, selected_files, take};
use tessera_manifest::{Exception, Located, OneOrList, Place, Requirement, Sections};
use tessera_tidy::slice;

/// One actionable finding from requirement or fact verification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    /// A finding kind or the name of the check it failed.
    pub kind: String,
    /// The file and, when known, the line to inspect.
    pub place: String,
    /// What did not agree.
    pub message: String,
}

impl Problem {
    pub(crate) fn new(kind: &str, place: &str, message: impl Into<String>) -> Self {
        Self {
            kind: kind.to_owned(),
            place: place.to_owned(),
            message: message.into(),
        }
    }
}

/// The exact text of a requirement, with enough context to review it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RequirementText {
    /// The project-wide id from the rulebook.
    pub id: String,
    /// The project file containing the text.
    pub file: String,
    /// The line where the selected block begins.
    pub line: usize,
    /// The text after the selector and exceptions, without whitespace normalization.
    pub text: String,
    /// How many facts name this requirement.
    pub facts: usize,
}

/// The resolved requirements and any automatic findings in their declarations or coverage.
#[derive(Debug, Default)]
pub struct Requirements {
    /// The exact text of each resolved requirement, by id.
    pub items: BTreeMap<String, RequirementText>,
    /// Findings, in declaration order followed by discovery order.
    pub problems: Vec<Problem>,
}

/// Reads the declared requirements and compares them with the discovered requirement blocks.
///
/// # Errors
/// When a selector cannot be run or a declaration has an invalid shape.
pub fn read_requirements(source: &dyn Source, sections: &Sections) -> Result<Requirements, GraphError> {
    let mut result = Requirements::default();
    let mut declared: HashMap<String, Vec<Region>> = HashMap::new();
    let mut facts = HashMap::new();
    for id in sections.facts.iter().filter_map(|fact| fact.entry.requirement.as_deref()) {
        *facts.entry(id).or_insert(0) += 1;
    }
    for Located { file, entry } in &sections.requirements {
        let Some(id) = &entry.id else { continue };
        let Some((path, line, range, text)) = read_one(source, entry, id)? else {
            result.problems.push(Problem::new("gone", file, format!("{id}: no requirement text matched")));
            continue;
        };
        declared.entry(path.clone()).or_default().push(range);
        let count = facts.get(id.as_str()).copied().unwrap_or_default();
        if count == 0 {
            result.problems.push(Problem::new("untied", file, format!("{id}: no fact names it")));
        }
        result.items.insert(
            id.clone(),
            RequirementText {
                id: id.clone(),
                file: path,
                line,
                text,
                facts: count,
            },
        );
    }
    for entry in sections.requirements.iter().filter(|entry| entry.entry.id.is_none()) {
        discover(source, entry, &declared, &mut result.problems)?;
    }
    Ok(result)
}

type ReadRequirement = (String, usize, Region, String);

fn read_one(source: &dyn Source, entry: &Requirement, id: &str) -> Result<Option<ReadRequirement>, GraphError> {
    let mut files = selected_files(source, &entry.place)?.into_iter();
    let Some((path, full)) = files.next() else { return Ok(None) };
    if files.next().is_some() {
        return Err(GraphError::Selector(format!("{id}: a requirement must pick text in one file")));
    }
    let window = Region { start: 0, end: full.len() };
    let mut selections = blocks(&path, &full, &entry.place, window)?.into_iter();
    let Some(block) = selections.next() else { return Ok(None) };
    if selections.next().is_some() {
        return Err(GraphError::Selector(format!("{id}: a requirement must pick one block")));
    }
    let text = without_exceptions(&path, &full, block.range, &entry.except)?;
    let mut picked = take(&entry.place, &text, &block)?.into_iter();
    let Some(piece) = picked.next() else { return Ok(None) };
    if picked.next().is_some() {
        return Err(GraphError::Selector(format!("{id}: `take` must pick one requirement text")));
    }
    let line = Lines::of(&full).at(block.range.start);
    Ok(Some((path, line, block.range, piece.given.unwrap_or_else(|| piece.matched.to_owned()))))
}

fn exception_ranges(path: &str, text: &str, window: Region, exception: &Exception) -> Result<Vec<Region>, GraphError> {
    let place = &exception.place;
    if place.files.is_some() || place.query.is_some() == place.take.is_some() || exception.reason.trim().is_empty() {
        return Err(GraphError::Selector(format!(
            "{path}: an exception needs a reason and exactly one of `query` and `take`"
        )));
    }
    let mut cuts = Vec::new();
    for block in blocks(path, text, place, window)? {
        let body = slice(text, block.range.start, block.range.end);
        for piece in take(place, body, &block)? {
            let start = block.range.start + piece.start;
            cuts.push(Region {
                start,
                end: start + piece.matched.len(),
            });
        }
    }
    if cuts.is_empty() {
        return Err(GraphError::Selector(format!("{path}: exception matches nothing: {}", exception.reason)));
    }
    Ok(cuts)
}

fn without_exceptions(path: &str, text: &str, window: Region, exceptions: &[Exception]) -> Result<String, GraphError> {
    let mut cuts = Vec::new();
    for exception in exceptions {
        if exception.place.file.as_deref().is_some_and(|file| file != path) {
            return Err(GraphError::Selector(format!("{path}: a requirement exception must read the same file")));
        }
        cuts.extend(exception_ranges(path, text, window, exception)?);
    }
    cuts.sort_unstable_by_key(|cut| cut.start);
    let mut kept = String::new();
    let mut start = window.start;
    for cut in cuts {
        if start < cut.start {
            kept.push_str(slice(text, start, cut.start));
        }
        start = start.max(cut.end);
    }
    kept.push_str(slice(text, start, window.end));
    Ok(kept)
}

fn discovery_exception_file<'a>(place: &'a Place, exception: &'a Exception) -> Result<&'a str, GraphError> {
    let files = place.files.as_ref().map_or_default(OneOrList::as_slice);
    let single = match files {
        [path] => Some(path.as_str()),
        _ => place.file.as_deref(),
    };
    exception
        .place
        .file
        .as_deref()
        .or(single.filter(|path| !path.contains(['*', '?', '[', '{'])))
        .ok_or_else(|| GraphError::Selector("an exception must name `file` unless the discovery selector names one literal path".to_owned()))
}

fn discover(
    source: &dyn Source,
    Located { file, entry }: &Located<Requirement>,
    declared: &HashMap<String, Vec<Region>>,
    problems: &mut Vec<Problem>,
) -> Result<(), GraphError> {
    let files = selected_files(source, &entry.place)?;
    let mut exceptions_by_file: HashMap<&str, Vec<&Exception>> = HashMap::new();
    for exception in &entry.except {
        let path = discovery_exception_file(&entry.place, exception)?;
        if !files.iter().any(|(file, _)| file == path) {
            return Err(GraphError::Selector(format!("{path}: exception is outside its discovery selector")));
        }
        exceptions_by_file.entry(path).or_default().push(exception);
    }
    if files.is_empty() {
        problems.push(Problem::new("gone", file, "requirement discovery matched no files"));
    }
    for (path, text) in files {
        let window = Region { start: 0, end: text.len() };
        let found = blocks(&path, &text, &entry.place, window)?;
        let mut excluded = Vec::new();
        for exception in exceptions_by_file.get(path.as_str()).into_iter().flatten() {
            excluded.extend(discovery_cuts(&path, &text, window, exception, &found)?);
        }
        let lines = Lines::of(&text);
        let known = declared.get(&path).map_or(&[][..], Vec::as_slice);
        for block in found {
            let body = slice(&text, block.range.start, block.range.end);
            if excluded.iter().chain(known).any(|range| same(range, &block.range)) || take(&entry.place, body, &block)?.is_empty() {
                continue;
            }
            problems.push(Problem::new(
                "unlisted",
                &format!("{path}:{}", lines.at(block.range.start)),
                "a requirement block that no entry picks",
            ));
        }
    }
    Ok(())
}

fn discovery_cuts(path: &str, text: &str, window: Region, exception: &Exception, found: &[tessera_graph::Block]) -> Result<Vec<Region>, GraphError> {
    if exception.place.query.is_some() {
        let ranges = exception_ranges(path, text, window, exception)?;
        if ranges.iter().any(|cut| !found.iter().any(|block| same(cut, &block.range))) {
            return Err(GraphError::Selector(format!(
                "{path}: a discovery exception must select a whole discovered block"
            )));
        }
        return Ok(ranges);
    }
    let mut matched = Vec::new();
    if exception.place.take.is_some() && !exception.reason.trim().is_empty() {
        for block in found {
            let body = slice(text, block.range.start, block.range.end);
            if !take(&exception.place, body, block)?.is_empty() {
                matched.push(block.range);
            }
        }
    }
    if matched.is_empty() {
        return Err(GraphError::Selector(format!(
            "{path}: a discovery exception needs a reason and a selector that matches"
        )));
    }
    Ok(matched)
}

fn same(left: &Region, right: &Region) -> bool {
    left.start == right.start && left.end == right.end
}
