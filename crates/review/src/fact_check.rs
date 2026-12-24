use std::collections::BTreeMap;
use std::path::Path;

use tessera_cite::Region;
use tessera_corpus::Source;
use tessera_graph::{GraphError, Lines, blocks, selected_files, take};
use tessera_manifest::{Fact, Located, OneOrList, Place, Sections};
use tessera_tidy::slice;

use crate::requirements::{Problem, Requirements};
use crate::statements::{Statement, Written, check_rules, contradictions};

/// The exact text from one resolved source or evidence selector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactPlace {
    /// Whether this is supporting evidence rather than document text.
    pub evidence: bool,
    /// Project-relative path.
    pub file: String,
    /// The start line of the selection.
    pub line: usize,
    /// A description of the selector.
    pub selector: String,
    /// A fingerprint of the complete selector, independent of its display label.
    pub selector_id: String,
    /// What it matched, without whitespace normalization.
    pub text: String,
}

/// A fact and its resolved review places.
#[derive(Debug)]
pub struct ReadFact<'a> {
    /// The YAML file that declares the fact.
    pub file: &'a str,
    /// The fact as it was written.
    pub fact: &'a Fact,
    /// The selected source and evidence, in rulebook order.
    pub places: Vec<FactPlace>,
}

/// Resolved facts and findings independent of acceptance.
#[derive(Debug, Default)]
pub struct Facts<'a> {
    /// Facts by their names.
    pub items: BTreeMap<&'a str, ReadFact<'a>>,
    /// Missing references, unsupported terms and broken rules.
    pub problems: Vec<Problem>,
}

/// Checks that facts resolve to source and evidence and that their statements agree.
///
/// # Errors
/// When a selector or statement is invalid, or the project cannot be read.
pub fn read_facts<'a>(source: &dyn Source, sections: &'a Sections, requirements: &Requirements) -> Result<Facts<'a>, GraphError> {
    let mut result = Facts::default();
    let mut statements = Vec::new();
    for Located { file, entry } in &sections.facts {
        let requirement_text = entry.requirement.as_ref().and_then(|id| requirements.items.get(id));
        let places = read_places(source, file, entry, &mut result.problems)?;
        if let Some(id) = &entry.requirement {
            if requirement_text.is_none() {
                result
                    .problems
                    .push(Problem::new("gone", file, format!("{}: requirement {id} did not resolve", entry.name)));
            }
            if entry.evidence.as_ref().is_none_or(|places| places.as_slice().is_empty()) {
                result
                    .problems
                    .push(Problem::new("no evidence", file, format!("{}: supports {id} but has no evidence", entry.name)));
            }
        } else if entry.source.as_ref().is_none_or(|places| places.as_slice().is_empty()) {
            return Err(GraphError::Selector(format!("{file}: fact {} needs `requirement` or `source`", entry.name)));
        }
        for text in entry.statements.as_ref().map_or_default(OneOrList::as_slice) {
            let statement = Statement::parse(text)?;
            let missing: Vec<_> = statement
                .terms()
                .filter(|term| {
                    !requirement_text.is_some_and(|req| req.text.contains(term)) && !places.iter().any(|place| !place.evidence && place.text.contains(term))
                })
                .collect();
            if missing.is_empty() {
                statements.push(Written {
                    fact: &entry.name,
                    file,
                    statement,
                });
            } else {
                for term in missing {
                    result
                        .problems
                        .push(Problem::new("not in text", file, format!("{}: `{term}` is not in its source text", entry.name)));
                }
            }
        }
        result.items.insert(&entry.name, ReadFact { file, fact: entry, places });
    }
    contradictions(&statements, &mut result.problems);
    check_rules(&statements, &sections.rules, &mut result.problems)?;
    Ok(result)
}

/// Reads only the selected places of one fact, without evaluating other facts or rules.
/// # Errors
/// When a selector cannot be run.
pub fn read_fact_places<'a>(source: &dyn Source, entry: &'a Located<Fact>) -> Result<ReadFact<'a>, GraphError> {
    let places = read_places(source, &entry.file, &entry.entry, &mut Vec::new())?;
    Ok(ReadFact {
        file: &entry.file,
        fact: &entry.entry,
        places,
    })
}

fn read_places(source: &dyn Source, origin: &str, fact: &Fact, problems: &mut Vec<Problem>) -> Result<Vec<FactPlace>, GraphError> {
    let mut points = Vec::new();
    for (evidence, places) in [(false, &fact.source), (true, &fact.evidence)] {
        let mut occurrences = BTreeMap::<_, usize>::new();
        for place in places.as_ref().map_or_default(OneOrList::as_slice) {
            let identity = crate::fingerprint(&serde_json::to_string(place).unwrap_or_default());
            let occurrence = occurrences.entry(identity.clone()).or_default();
            let selector_id = if *occurrence == 0 { identity } else { format!("{identity}.{occurrence}") };
            *occurrence += 1;
            let mut selected = select(source, place, evidence, &selector_id)?;
            if selected.is_empty() {
                let file = place.file.as_deref().unwrap_or("the selected files");
                let selector = description(place);
                problems.push(Problem::new("gone", origin, format!("{}: {selector} matched nothing in {file}", fact.name)));
            }
            points.append(&mut selected);
        }
    }
    Ok(points)
}

fn description(place: &Place) -> String {
    if let Some(item) = &place.item {
        return item.clone();
    }
    if let Some(query) = &place.query {
        return query.as_slice().join("; ");
    }
    place.take.clone().unwrap_or_else(|| "the file".to_owned())
}

fn select(source: &dyn Source, place: &Place, evidence: bool, selector_id: &str) -> Result<Vec<FactPlace>, GraphError> {
    let mut out = Vec::new();
    for (file, full) in selected_files(source, place)? {
        if !evidence && !Path::new(&file).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("md")) {
            return Err(GraphError::Selector(format!(
                "{file}: a fact source must be Markdown; use `evidence` for code, tests or models"
            )));
        }
        let lines = Lines::of(&full);
        let selector = description(place);
        for block in blocks(&file, &full, place, Region { start: 0, end: full.len() })? {
            for picked in take(place, slice(&full, block.range.start, block.range.end), &block)? {
                let line = lines.at(block.range.start + picked.start);
                let text = picked.given.unwrap_or_else(|| picked.matched.to_owned());
                out.push(FactPlace {
                    evidence,
                    file: file.clone(),
                    selector: selector.clone(),
                    selector_id: selector_id.to_owned(),
                    line,
                    text,
                });
            }
        }
    }
    Ok(out)
}
