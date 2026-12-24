use std::collections::HashSet;

use tessera_corpus::{Injected, Source};
use tessera_manifest::{Entity, Fault, Must, On, Shape};

use crate::GraphError;
use crate::entities::{FactSource, build};
use crate::memory::Memory;
use crate::shapes::{Violation, validate};

/// What a run of the shapes over a project found.
pub struct Verdict {
    /// What the shapes found wrong.
    pub found: Vec<Violation>,
    /// The entries that read nothing.
    pub empty: Vec<String>,
    /// How many entities the graph holds.
    pub entities: usize,
}

/// Reads the project into a graph and asks the shapes of it.
///
/// # Errors
/// When a side cannot be read or a shape's query fails.
pub fn judge(
    source: &dyn Source,
    entries: &[&Entity],
    shapes: &[&Shape],
    facts: &[&dyn FactSource],
    memory: Option<&dyn Memory>,
) -> Result<Verdict, GraphError> {
    let (graph, empty) = build(source, entries, facts, memory)?;
    Ok(Verdict {
        found: validate(&graph, shapes)?,
        empty,
        entities: graph.entities()?,
    })
}

/// The identifiers after `rx:` in a query.
fn properties_in(query: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = query;
    while let Some(at) = rest.find("rx:") {
        let before_is_word = rest
            .get(..at)
            .and_then(|head| head.chars().next_back())
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        let after = rest.get(at + 3..).unwrap_or_default();
        let word: String = after.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        if !before_is_word && !word.is_empty() {
            found.push(word);
        }
        rest = after;
    }
    found
}

/// One shape alone, with only the entries that can matter to it: those giving a class or a property that it names. Another entry would add
/// facts the shape never reads, so what the shape reports is the same.
fn only<'a>(entries: &'a [Entity], shapes: &'a [Shape], name: &str) -> (Vec<&'a Entity>, Vec<&'a Shape>) {
    let mine: Vec<&Shape> = shapes.iter().filter(|shape| shape.shape == name).collect();
    let mut named: HashSet<String> = HashSet::new();
    for shape in &mine {
        named.insert(match &shape.on {
            On::Class { class } => class.clone(),
            On::SubjectsOf { subjects_of } => subjects_of.clone(),
        });
        for must in &shape.must {
            match must {
                Must::Has { has, .. } => {
                    named.insert(has.clone());
                }
                Must::Select { select, .. } => named.extend(properties_in(select)),
            }
        }
    }
    let kept = entries
        .iter()
        .filter(|entry| named.contains(&entry.entity) || entry.set.iter().flatten().any(|(property, _)| named.contains(property)))
        .collect();
    (kept, mine)
}

fn key(violation: &Violation) -> String {
    format!(
        "{}|{}|{}|{}",
        violation.shape,
        violation.entity,
        violation.value.as_deref().unwrap_or(""),
        violation.message
    )
}

/// The shapes that do not report anything new when their injected fault is in place, and the shapes with no fault at all.
///
/// # Errors
/// When the project cannot be read at all; a fault that cannot be injected is a problem in the answer.
pub fn unproven(
    source: &dyn Source,
    entries: &[Entity],
    shapes: &[Shape],
    faults: &[Fault],
    facts: &[&dyn FactSource],
    memory: Option<&dyn Memory>,
) -> Result<Vec<String>, GraphError> {
    let mut problems: Vec<String> = shapes
        .iter()
        .filter(|shape| !faults.iter().any(|fault| fault.shape() == shape.shape))
        .map(|shape| format!("{}: no injected fault", shape.shape))
        .collect();
    for fault in faults {
        let Fault::Edit { shape, file, find, replace } = fault else { continue };
        let (rule_entries, rule_shapes) = only(entries, shapes, shape);
        let attempt = || -> Result<bool, GraphError> {
            let before: HashSet<String> = judge(source, &rule_entries, &rule_shapes, facts, memory)?.found.iter().map(key).collect();
            let Some(text) = source.read(file) else {
                return Err(GraphError::Store(format!("{file} does not hold \"{find}\"")));
            };
            if !text.contains(find.as_str()) {
                return Err(GraphError::Store(format!("{file} does not hold \"{find}\"")));
            }
            let injected = Injected::new(source, file, text.replacen(find.as_str(), replace, 1));
            let after = judge(&injected, &rule_entries, &rule_shapes, facts, memory)?.found;
            Ok(after.iter().any(|violation| violation.shape == *shape && !before.contains(&key(violation))))
        };
        match attempt() {
            Ok(true) => {}
            Ok(false) => problems.push(format!("{shape}: its injected fault goes unnoticed")),
            Err(error) => problems.push(format!("{shape}: {error}")),
        }
    }
    Ok(problems)
}
