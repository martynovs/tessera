//! What evidence says now and what it said when it was accepted, and what moved between two versions.

use tessera_corpus::{Revisions, Source};
use tessera_manifest::Evidence;

use crate::config::{Config, refs_of};
use crate::resolve::resolve;
use crate::units::Unit;

/// What the statement and the references of evidence said: the text of each, or `None` where there was none.
#[derive(Debug, Default)]
pub struct Entry {
    /// The statement's text.
    pub text: Option<String>,
    /// Each reference, with the text behind it.
    pub refs: Vec<(String, Option<String>)>,
}

/// What evidence looks like in a project: its statement and the text behind each reference, and the references that do not resolve.
#[must_use]
pub fn current(source: &dyn Source, unit: &Unit, evidence: &Evidence) -> (Entry, Vec<String>) {
    let mut entry = Entry {
        text: Some(unit.text.clone()),
        refs: Vec::new(),
    };
    let mut errors = Vec::new();
    for reference in refs_of(evidence) {
        match resolve(source, &reference) {
            Ok(text) => entry.refs.push((reference.into_owned(), Some(text))),
            Err(error) => errors.push(error),
        }
    }
    (entry, errors)
}

/// What evidence said when it was accepted: its statement and its references, read at the commit it records.
#[must_use]
pub fn accepted(revisions: &dyn Revisions, config: &Config<'_>, id: &str, evidence: &Evidence) -> Entry {
    let Some(reviewed) = &evidence.reviewed else { return Entry::default() };
    let then = revisions.at(&reviewed.rev);
    let text = config.units(&*then).into_iter().find(|unit| unit.id == id).map(|unit| unit.text);
    let refs = refs_of(evidence)
        .into_iter()
        .map(|reference| (reference.to_string(), resolve(&*then, &reference).ok()))
        .collect();
    Entry { text, refs }
}

/// What moved under one piece of evidence.
#[derive(Debug)]
pub struct Moved {
    /// The statement.
    pub id: String,
    /// Whether the statement itself changed.
    pub statement: bool,
    /// The references whose text changed.
    pub refs: Vec<String>,
}

/// Between two versions of the sources: the evidence a reviewer would be asked about, and which side moved.
#[must_use]
pub fn moved(before: &dyn Source, after: &dyn Source, config: &Config<'_>) -> Vec<Moved> {
    let was = config.units(before);
    let is = config.units(after);
    let text_of = |units: &[Unit], id: &str| units.iter().find(|unit| unit.id == id).map(|unit| unit.text.clone());
    let value = |source: &dyn Source, reference: &str| resolve(source, reference).unwrap_or_default();
    config
        .evidence
        .iter()
        .filter_map(|evidence| {
            let statement = text_of(&was, &evidence.statement) != text_of(&is, &evidence.statement);
            let refs: Vec<String> = refs_of(evidence)
                .into_iter()
                .filter(|reference| value(before, reference) != value(after, reference))
                .map(String::from)
                .collect();
            (statement || !refs.is_empty()).then(|| Moved {
                id: evidence.statement.clone(),
                statement,
                refs,
            })
        })
        .collect()
}
