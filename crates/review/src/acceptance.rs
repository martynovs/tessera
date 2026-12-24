use std::collections::BTreeMap;

use crate::fact_check::{FactPlace, Facts, ReadFact};
use crate::lock::{AcceptedFact, AcceptedRequirement, Lock, MATCH_FINGERPRINT, fingerprint_matches, fingerprint_of};
use crate::requirements::{Problem, RequirementText, Requirements};

fn legacy_point_key(point: &FactPlace) -> String {
    let role = if point.evidence { "evidence" } else { "source" };
    format!("{role} {} {}", point.file, point.selector)
}

const SELECTOR_SUFFIX: &str = " [selector:";

fn point_key(point: &FactPlace) -> String {
    format!("{}{SELECTOR_SUFFIX}{}]", legacy_point_key(point), point.selector_id)
}

fn place_label(key: &str) -> &str {
    if file_point(key) {
        key.rsplit_once(SELECTOR_SUFFIX).map_or(key, |(label, _)| label)
    } else {
        key
    }
}

fn file_point(key: &str) -> bool {
    key.starts_with("source ") || key.starts_with("evidence ")
}

fn groups_of(points: &[FactPlace], key_of: fn(&FactPlace) -> String) -> BTreeMap<String, Vec<&str>> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for point in points {
        groups.entry(key_of(point)).or_default().push(point.text.as_str());
    }
    groups
}

fn fact_baseline(read: &ReadFact<'_>, requirement: Option<&RequirementText>, rev: &str) -> AcceptedFact {
    let declaration = serde_json::to_string(read.fact).unwrap_or_default();
    let mut places: BTreeMap<String, String> = groups_of(&read.places, point_key)
        .into_iter()
        .map(|(key, group)| (key, fingerprint_matches(&group)))
        .collect();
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

/// Whether an accepted fact still uses the old newline-joined format for any file selector.
#[must_use]
pub fn has_legacy_matches(accepted: &AcceptedFact) -> bool {
    accepted
        .places
        .iter()
        .any(|(key, value)| file_point(key) && !value.starts_with(MATCH_FINGERPRINT))
}

/// Upgrades fingerprints from the text selected at acceptance, but only where it matches the stored fingerprint.
/// Returns whether all old-format fingerprints could be recovered.
pub fn restore_fact_matches(accepted: &mut AcceptedFact, at_acceptance: &ReadFact<'_>) -> bool {
    let framed = fact_baseline(at_acceptance, None, &accepted.rev);
    let joined = groups_of(&at_acceptance.places, legacy_point_key);
    if framed.identity != accepted.identity
        || !accepted.places.iter().filter(|(key, _)| file_point(key)).all(|(key, digest)| {
            if digest.starts_with(MATCH_FINGERPRINT) {
                framed.places.get(key) == Some(digest)
            } else {
                joined.get(key).is_some_and(|text| fingerprint_of(text.iter().copied()) == *digest)
            }
        })
    {
        return false;
    }
    if at_acceptance
        .places
        .iter()
        .any(|point| !accepted.places.contains_key(&legacy_point_key(point)) && !accepted.places.contains_key(&point_key(point)))
    {
        return false;
    }
    accepted.places.retain(|key, _| !file_point(key));
    accepted.places.extend(framed.places);
    true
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
    let key = read.fact.name.as_str();
    let next = fact_baseline(read, requirement, rev);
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

    /// An old-format baseline that cannot be verified without reaccepting its selections.
    #[must_use]
    pub fn needs_reacceptance(id: &str, place: &str) -> Self {
        Self::new(
            "fact",
            id,
            place,
            "changed",
            "accepted matches could not be recovered from Git; review and accept this fact again",
        )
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
        if has_legacy_matches(past) {
            changes.push(Change::needs_reacceptance(name, read.file));
            continue;
        }
        let next = fact_baseline(read, requirement, &past.rev);
        if next.identity != past.identity {
            changes.push(change("fact declaration changed".to_owned()));
        }
        for (place, hash) in &next.places {
            if past.places.get(place) != Some(hash) {
                changes.push(change(format!("{} changed", place_label(place))));
            }
        }
        for place in past.places.keys().filter(|place| !next.places.contains_key(*place)) {
            changes.push(change(format!("{} no longer selected", place_label(place))));
        }
    }
    changes
}
