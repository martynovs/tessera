//! What is wrong with a capability's evidence, said as the shapes of its directory say it over the facts of `facts.rs`. The same shapes run in
//! the graph check; this is the capability alone, in the words of a reviewer.

use tessera_corpus::{Revisions, Source};
use tessera_graph::{FactSource, Graph, GraphError, validate};
use tessera_manifest::Shape;

use crate::config::Config;
use crate::facts::StatementFacts;

/// What kind of thing is wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A statement nothing is evidence for.
    Untied,
    /// Evidence for a statement that is not there.
    Gone,
    /// Evidence that is incomplete or points at nothing.
    Broken,
    /// Evidence that was never accepted, or was edited after it.
    Unreviewed,
    /// The statement changed since the evidence was accepted.
    Statement,
    /// The code, model or test changed since the evidence was accepted.
    Reference,
    /// The excerpt, or what is watched, is missing or out of date.
    Excerpt,
}

impl Kind {
    /// The word the reviewer reads.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Untied => "untied",
            Self::Gone => "gone",
            Self::Broken => "broken",
            Self::Unreviewed => "unreviewed",
            Self::Statement => "statement",
            Self::Reference => "reference",
            Self::Excerpt => "excerpt",
        }
    }

    fn of_shape(shape: &str) -> Self {
        match shape {
            "StatementIsTied" => Self::Untied,
            "EvidenceNamesAStatement" => Self::Gone,
            "ExcerptsAreCurrent" | "WatchedTextIsShown" => Self::Excerpt,
            "StatementIsAccepted" => Self::Unreviewed,
            "StatementUnchanged" => Self::Statement,
            "CitedItemUnchanged" => Self::Reference,
            _ => Self::Broken,
        }
    }
}

/// One thing wrong with evidence.
#[derive(Clone, Debug)]
pub struct Finding {
    /// What kind.
    pub kind: Kind,
    /// The statement.
    pub id: String,
    /// What is wrong.
    pub why: String,
}

/// What is wrong with the evidence of a capability: the shapes asked of the facts of its evidence, sorted.
///
/// # Errors
/// When a shape's query fails.
pub fn check(source: &dyn Source, revisions: &dyn Revisions, config: &Config<'_>, shapes: &[&Shape]) -> Result<Vec<Finding>, GraphError> {
    let graph = Graph::new()?;
    for triple in StatementFacts::new(config, revisions).facts(source) {
        graph.add(&triple)?;
    }
    let mut findings: Vec<Finding> = validate(&graph, shapes)?
        .into_iter()
        .map(|violation| {
            let (id, reference) = violation
                .entity
                .split_once(" <- ")
                .map_or((violation.entity.as_str(), None), |(id, reference)| (id, Some(reference)));
            let kind = Kind::of_shape(&violation.shape);
            let why = match kind {
                Kind::Reference => format!("{} changed", reference.unwrap_or_default()),
                Kind::Untied => violation.at.first().cloned().unwrap_or_else(|| violation.message.clone()),
                _ => violation.value.clone().unwrap_or_else(|| violation.message.clone()),
            };
            Finding { kind, id: id.to_owned(), why }
        })
        .collect();
    findings.sort_by(|a, b| a.id.cmp(&b.id).then(a.kind.as_str().cmp(b.kind.as_str())).then(a.why.cmp(&b.why)));
    Ok(findings)
}
