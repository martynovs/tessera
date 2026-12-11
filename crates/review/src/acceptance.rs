use std::collections::BTreeMap;

use crate::fact_check::{FactPlace, Facts, ReadFact};
use crate::lock::{AcceptedFact, AcceptedRequirement, Lock, fingerprint_of};
use crate::requirements::{Problem, RequirementText, Requirements};

fn point_key(point: &FactPlace) -> String {
    let role = if point.evidence { "evidence" } else { "source" };
    format!("{role} {} {}", point.file, point.selector)
}

fn fact_baseline(read: &ReadFact<'_>, requirement: Option<&RequirementText>, rev: &str) -> AcceptedFact {
    let declaration = serde_json::to_string(read.fact).unwrap_or_default();
    let mut groups: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for point in &read.places {
        groups.entry(point_key(point)).or_default().push(&point.text);
    }
    let mut places: BTreeMap<String, String> = groups.into_iter().map(|(key, content)| (key, fingerprint_of(content))).collect();
    if let Some(req) = requirement {
        places.insert(format!("requirement {}", req.id), fingerprint_of([req.text.as_str()]));
    }
    AcceptedFact {
        rev: rev.to_owned(),
        identity: fingerprint_of([declaration.as_str()]),
        origin: read.file.to_owned(),
        places,
    }
}

/// Adds or refreshes one requirement's accepted baseline.
pub fn accept_requirement(lock: &mut Lock, current: &RequirementText, rev: &str) {
    if let Some(previous) = lock.requirements.get_mut(&current.id) {
        if previous.text != current.text {
            previous.text.clone_from(&current.text);
            rev.clone_into(&mut previous.rev);
        }
        previous.facts = current.facts;
    } else {
        lock.requirements.insert(
            current.id.clone(),
            AcceptedRequirement {
                rev: rev.to_owned(),
                text: current.text.clone(),
                facts: current.facts,
            },
        );
    }
}

/// Adds or refreshes one fact's accepted baseline, recording a new revision only for different content.
pub fn accept_fact(lock: &mut Lock, read: &ReadFact<'_>, requirements: &Requirements, rev: &str) {
    let requirement = read.fact.requirement.as_ref().and_then(|id| requirements.items.get(id));
    let next = fact_baseline(read, requirement, rev);
    let key = read.fact.name.as_str();
    if !lock
        .facts
        .get(key)
        .is_some_and(|past| past.identity == next.identity && past.places == next.places)
    {
        lock.facts.insert(key.to_owned(), next);
    }
}

/// A changed requirement or fact, with enough detail to select a diff or accept it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Change {
    /// Whether the item is a requirement or a fact.
    pub kind: &'static str,
    /// The requirement id or fact name.
    pub id: String,
    /// Where to look.
    pub place: String,
    /// Why the item was reopened.
    pub what: String,
    #[serde(skip)]
    status: &'static str,
}

impl Change {
    /// A finding for the consolidated check report.
    #[must_use]
    pub fn problem(&self) -> Problem {
        Problem::new(self.status, &self.place, format!("{}: {}", self.id, self.what))
    }

    /// The item did not resolve at the current revision.
    #[must_use]
    pub fn removed(kind: &'static str, id: &str) -> Self {
        Self::new(kind, id, "", "gone", "no longer resolves")
    }

    fn new(kind: &'static str, id: &str, place: &str, status: &'static str, what: impl Into<String>) -> Self {
        Self {
            kind,
            id: id.to_owned(),
            place: place.to_owned(),
            what: what.into(),
            status,
        }
    }
}

/// What now differs from accepted requirements and facts. Higher fact counts are not findings.
#[must_use]
pub fn review_changes(requirements: &Requirements, facts: &Facts<'_>, lock: &Lock, only: &[String]) -> Vec<Change> {
    let mut changes = Vec::new();
    let selected = |id: &str| only.is_empty() || only.iter().any(|name| name == id);
    for current in requirements.items.values().filter(|current| selected(&current.id)) {
        let at = format!("{}:{}", current.file, current.line);
        let change = |status, what| Change::new("requirement", &current.id, &at, status, what);
        if let Some(accepted) = lock.requirements.get(&current.id) {
            if accepted.text != current.text {
                changes.push(change("changed", "requirement text changed".to_owned()));
            }
            if current.facts < accepted.facts {
                changes.push(change(
                    "fewer facts",
                    format!(
                        "{} {}, {} accepted",
                        current.facts,
                        if current.facts == 1 { "fact" } else { "facts" },
                        accepted.facts
                    ),
                ));
            }
        } else {
            changes.push(change("changed", "requirement never accepted".to_owned()));
        }
    }
    for (&name, read) in facts.items.iter().filter(|(name, _)| selected(name)) {
        let change = |what| Change::new("fact", name, read.file, "changed", what);
        let Some(past) = lock.facts.get(name) else {
            changes.push(change("fact never accepted".to_owned()));
            continue;
        };
        let requirement = read.fact.requirement.as_ref().and_then(|id| requirements.items.get(id));
        let next = fact_baseline(read, requirement, &past.rev);
        if next.identity != past.identity {
            changes.push(change("fact declaration changed".to_owned()));
        }
        for (place, hash) in &next.places {
            if past.places.get(place) != Some(hash) {
                changes.push(change(format!("{place} changed")));
            }
        }
        for place in past.places.keys().filter(|place| !next.places.contains_key(*place)) {
            changes.push(change(format!("{place} no longer selected")));
        }
    }
    changes
}
