use std::collections::{BTreeSet, HashMap};

use tessera_graph::GraphError;
use tessera_manifest::{Located, Rule};

use crate::Problem;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Modality {
    Must,
    MustNot,
    Is,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Statement<'a> {
    pub(crate) text: &'a str,
    actor: &'a str,
    modality: Modality,
    action: &'a str,
    object: Option<&'a str>,
}

impl<'a> Statement<'a> {
    pub(crate) fn parse(text: &'a str) -> Result<Self, GraphError> {
        let invalid = || GraphError::Selector(format!("invalid statement: {text}"));
        let parts: Vec<_> = text.split('`').collect();
        match parts.as_slice() {
            [before, actor, " is ", class, after] if empty_ends(before, after) && !actor.is_empty() && !class.is_empty() => Ok(Self {
                text,
                actor,
                modality: Modality::Is,
                action: class,
                object: None,
            }),
            [before, actor, modality, action, after] if empty_ends(before, after) && !actor.is_empty() && !action.is_empty() => Ok(Self {
                text,
                actor,
                modality: modal(modality).ok_or_else(invalid)?,
                action,
                object: None,
            }),
            [before, actor, modality, action, " ", object, after]
                if empty_ends(before, after) && !actor.is_empty() && !action.is_empty() && !object.is_empty() =>
            {
                Ok(Self {
                    text,
                    actor,
                    modality: modal(modality).ok_or_else(invalid)?,
                    action,
                    object: Some(object),
                })
            }
            _ => Err(invalid()),
        }
    }

    pub(crate) fn terms(self) -> impl Iterator<Item = &'a str> {
        [self.actor, self.action].into_iter().chain(self.object)
    }
}

fn empty_ends(before: &str, after: &str) -> bool {
    before.trim().is_empty() && after.trim().is_empty()
}

fn modal(text: &str) -> Option<Modality> {
    match text.trim() {
        "must" => Some(Modality::Must),
        "must not" => Some(Modality::MustNot),
        _ => None,
    }
}

pub(crate) struct Written<'a> {
    pub(crate) fact: &'a str,
    pub(crate) file: &'a str,
    pub(crate) statement: Statement<'a>,
}

pub(crate) fn contradictions(statements: &[Written<'_>], problems: &mut Vec<Problem>) {
    let mut classes: HashMap<&str, BTreeSet<&str>> = HashMap::new();
    for seen in statements.iter().filter(|seen| seen.statement.modality == Modality::Is) {
        let statement = seen.statement;
        classes.entry(statement.actor).or_default().insert(statement.action);
    }
    let inheritance: Vec<_> = classes.keys().map(|child| reach(&classes, child)).collect();
    let mut prohibited: HashMap<&str, Vec<&Written<'_>>> = HashMap::new();
    for seen in statements.iter().filter(|seen| seen.statement.modality == Modality::MustNot) {
        prohibited.entry(seen.statement.action).or_default().push(seen);
    }
    for required in statements.iter().filter(|seen| seen.statement.modality == Modality::Must) {
        let a = required.statement;
        for forbidden in prohibited.get(a.action).into_iter().flatten() {
            let b = forbidden.statement;
            if overlap(a.actor, b.actor, &inheritance) && objects_overlap(a.object, b.object, &inheritance) {
                problems.push(Problem::new(
                    "contradiction",
                    required.file,
                    format!(
                        "{} ({}) contradicts {} ({}) at {}",
                        required.fact, a.text, forbidden.fact, b.text, forbidden.file
                    ),
                ));
            }
        }
    }
}

fn reach<'a>(classes: &HashMap<&'a str, BTreeSet<&'a str>>, child: &'a str) -> BTreeSet<&'a str> {
    let mut todo = vec![child];
    let mut known = BTreeSet::new();
    while let Some(class) = todo.pop() {
        if known.insert(class) {
            todo.extend(classes.get(class).into_iter().flatten().copied());
        }
    }
    known
}

fn overlap(a: &str, b: &str, inheritance: &[BTreeSet<&str>]) -> bool {
    a == b || inheritance.iter().any(|ancestors| ancestors.contains(a) && ancestors.contains(b))
}

fn objects_overlap(a: Option<&str>, b: Option<&str>, inheritance: &[BTreeSet<&str>]) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => overlap(a, b, inheritance),
        (None, None) => true,
        _ => false,
    }
}

fn binds<'a>(pattern: Statement<'a>, value: Statement<'a>, variables: &mut HashMap<&'a str, &'a str>) -> bool {
    pattern.modality == value.modality
        && pattern.object.is_some() == value.object.is_some()
        && pattern.terms().zip(value.terms()).all(|(expected, found)| {
            if let Some(variable) = expected.strip_prefix('$') {
                *variables.entry(variable).or_insert(found) == found
            } else {
                expected == found
            }
        })
}

pub(crate) fn check_rules(statements: &[Written<'_>], rules: &[Located<Rule>], problems: &mut Vec<Problem>) -> Result<(), GraphError> {
    for Located { file, entry } in rules {
        let (target, require) = match (&entry.require, &entry.forbid) {
            (Some(pattern), None) => (Statement::parse(pattern)?, true),
            (None, Some(pattern)) => (Statement::parse(pattern)?, false),
            _ => {
                return Err(GraphError::Selector(format!(
                    "{file}: rule {} needs exactly one of `require` and `forbid`",
                    entry.name
                )));
            }
        };
        let triggers = entry
            .r#for
            .as_slice()
            .iter()
            .map(|text| Statement::parse(text))
            .collect::<Result<Vec<_>, _>>()?;
        for candidate in statements {
            let violates = triggers.iter().any(|&pattern| {
                let mut variables = HashMap::new();
                binds(pattern, candidate.statement, &mut variables)
                    && statements
                        .iter()
                        .filter(|other| !std::ptr::eq(candidate, *other))
                        .any(|other| binds(target, other.statement, &mut variables.clone()))
                        != require
            });
            if violates {
                problems.push(Problem::new(
                    &entry.name,
                    candidate.file,
                    format!(
                        "{}: {} {} {}",
                        candidate.fact,
                        candidate.statement.text,
                        if require { "requires" } else { "forbids" },
                        target.text
                    ),
                ));
            }
        }
    }
    Ok(())
}
