use std::collections::BTreeSet;
use std::path::Path;
use std::process::ExitCode;

use anyhow::{Result, bail};
use serde::Serialize;
use tessera_corpus::Source as _;
use tessera_manifest::{OneOrList, Sections};
use tessera_review::{Change, Problem, accept_fact, accept_requirement, read_facts, read_requirements, review_changes};

use super::project_check::report;
use super::review::{accept_checks, show_reviews};
use crate::io::{Committed, Source, git};

fn legacy(sections: &Sections) -> bool {
    sections.facts.is_empty() && sections.requirements.is_empty() && sections.checks.iter().any(|check| check.reviewed().is_some())
}

#[derive(Serialize)]
struct Review {
    changed: Vec<Change>,
}

/// Shows unaccepted or changed requirements and facts without printing diffs.
///
/// # Errors
/// When the project, rulebook, lock or output cannot be read or written.
pub fn review_project(source: &Source, ids: &[String], json: bool) -> Result<ExitCode> {
    let sections = source.sections()?;
    if ids.is_empty() && !json && legacy(&sections) {
        return show_reviews(source);
    }
    let memory = source.memory()?;
    let project = Committed::open(&source.project, &source.commit()?, memory.as_deref())?;
    let requirements = read_requirements(&project, &sections)?;
    let facts = read_facts(&project, &sections, &requirements)?;
    report(
        &Review {
            changed: review_changes(&requirements, &facts, &source.lock()?, ids),
        },
        json,
    )?;
    Ok(ExitCode::SUCCESS)
}

#[derive(Default, Serialize)]
struct Acceptance {
    accepted: Vec<String>,
    skipped: Vec<Problem>,
}

fn relative(root: &Path, file: &str) -> Option<String> {
    let full = Path::new(file).canonicalize().ok()?;
    let relative = full.strip_prefix(root).ok()?;
    Some(relative.to_str()?.replace('\\', "/"))
}

fn uncommitted(root: &Path) -> Result<BTreeSet<String>> {
    let status = git(root, &["status", "--porcelain=v1", "-z", "--no-renames", "--untracked-files=all"])?;
    Ok(status
        .split(|byte| *byte == 0)
        .filter_map(|row| row.get(3..))
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect())
}

fn dirty(committed: &Committed<'_>, edits: &BTreeSet<String>, file: &str) -> bool {
    edits.contains(file) || committed.read(file).is_none()
}

fn dirty_origin(committed: &Committed<'_>, root: &Path, edits: &BTreeSet<String>, origin: &str) -> Option<String> {
    match relative(root, origin) {
        Some(path) if dirty(committed, edits, &path) => Some(path),
        None => Some(origin.to_owned()),
        _ => None,
    }
}

fn declined(name: &str, file: &str) -> Problem {
    Problem {
        kind: "uncommitted".to_owned(),
        place: file.to_owned(),
        message: format!("{name} was not accepted"),
    }
}

/// Accepts selected requirements and facts, skipping ones with uncommitted inputs.
///
/// # Errors
/// When the project, rulebook, lock or output cannot be read or written.
pub fn accept_project(source: &Source, ids: &[String], all: bool, json: bool) -> Result<ExitCode> {
    let sections = source.sections()?;
    if legacy(&sections) {
        return accept_checks(source, ids, all);
    }
    let rev = source.commit()?;
    let memory = source.memory()?;
    let committed = Committed::open(&source.project, &rev, memory.as_deref())?;
    let project = source.open()?;
    let root = source.project.canonicalize()?;
    let edits = uncommitted(&root)?;
    let requirements = read_requirements(&project, &sections)?;
    let facts = read_facts(&project, &sections, &requirements)?;
    let mut lock = source.lock()?;
    let mut result = Acceptance::default();
    let mut seen = BTreeSet::new();
    for (id, req) in &requirements.items {
        if !all && !ids.contains(id) {
            continue;
        }
        seen.insert(id.as_str());
        let origin = sections.requirements.iter().find(|entry| entry.entry.id.as_ref() == Some(id));
        let origin = origin.and_then(|entry| dirty_origin(&committed, &root, &edits, &entry.file));
        let dirty = [origin.as_deref(), dirty(&committed, &edits, &req.file).then_some(req.file.as_str())]
            .into_iter()
            .flatten();
        let dirty: BTreeSet<_> = dirty.collect();
        if dirty.is_empty() {
            accept_requirement(&mut lock, req, &rev);
            result.accepted.push(id.clone());
        } else {
            result.skipped.extend(dirty.into_iter().map(|file| declined(id, file)));
        }
    }
    for (&name, fact) in &facts.items {
        if !all && !ids.iter().any(|id| id == name) {
            continue;
        }
        seen.insert(name);
        let requirement = fact.fact.requirement.as_ref().and_then(|id| requirements.items.get(id));
        let explicit = fact
            .fact
            .source
            .iter()
            .chain(&fact.fact.evidence)
            .flat_map(OneOrList::as_slice)
            .filter_map(|place| place.file.as_deref());
        let origin = dirty_origin(&committed, &root, &edits, fact.file);
        let files = fact
            .places
            .iter()
            .map(|point| point.file.as_str())
            .chain(requirement.map(|req| req.file.as_str()))
            .chain(explicit);
        let dirty: BTreeSet<_> = files.filter(|file| dirty(&committed, &edits, file)).chain(origin.as_deref()).collect();
        if !dirty.is_empty() {
            result.skipped.extend(dirty.into_iter().map(|file| declined(name, file)));
        } else if facts
            .problems
            .iter()
            .any(|problem| problem.place == fact.file && problem.message.starts_with(name))
        {
            result.skipped.push(Problem {
                kind: "invalid fact".to_owned(),
                place: fact.file.to_owned(),
                message: format!("{name} was not accepted; see `tessera check`"),
            });
        } else {
            accept_fact(&mut lock, fact, &requirements, &rev);
            if let Some(path) = relative(&root, fact.file)
                && let Some(saved) = lock.facts.get_mut(name)
                && saved.rev == rev
            {
                saved.origin = path;
            }
            result.accepted.push(name.to_owned());
        }
    }
    for id in ids.iter().filter(|id| !seen.contains(id.as_str())) {
        result.skipped.push(Problem {
            kind: "gone".to_owned(),
            place: String::new(),
            message: format!("{id} did not resolve"),
        });
    }
    if all {
        lock.latest_accepted_rev = Some(rev);
    }
    source.save_lock(&lock)?;
    report(&result, json)?;
    Ok(if result.skipped.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

fn diff(old: &str, new: &str, header: &str) {
    if old != new {
        print!("{}", similar::TextDiff::from_lines(old, new).unified_diff().header(header, header));
    }
}

/// Prints a requirement or fact diff. Old code is read from the accepted Git revision.
///
/// # Errors
/// When the project, rulebook or lock cannot be read, or no baseline exists for the selected item.
pub fn diff_project(source: &Source, id: &str) -> Result<ExitCode> {
    let sections = source.sections()?;
    let project = Committed::open(&source.project, &source.commit()?, None)?;
    let requirements = read_requirements(&project, &sections)?;
    let lock = source.lock()?;
    if let Some(old) = lock.requirements.get(id) {
        let new = requirements.items.get(id).map_or("", |req| req.text.as_str());
        diff(&old.text, new, id);
        return Ok(ExitCode::SUCCESS);
    }
    let Some(accepted) = lock.facts.get(id) else {
        bail!("no accepted baseline for {id}");
    };
    let previous = Committed::open(&source.project, &accepted.rev, None)?;
    let Some(yaml) = previous.read(&accepted.origin) else {
        bail!("{} is unavailable at {}", accepted.origin, accepted.rev);
    };
    let mut before_sections = Sections::default();
    before_sections.add(&yaml, &accepted.origin)?;
    let before_requirements = read_requirements(&previous, &sections)?;
    let before = read_facts(&previous, &before_sections, &before_requirements)?;
    let after = read_facts(&project, &sections, &requirements)?;
    let Some(before) = before.items.get(id) else {
        bail!("{id} was not found at {}", accepted.rev);
    };
    let after = after.items.get(id);
    let before_yaml = serde_yaml_ng::to_string(before.fact)?;
    let after_yaml = after.map(|after| serde_yaml_ng::to_string(after.fact)).transpose()?.unwrap_or_default();
    diff(&before_yaml, &after_yaml, &accepted.origin);
    let current = after.into_iter().flat_map(|fact| &fact.places).collect::<Vec<_>>();
    let same_place = |a: &tessera_review::FactPlace, b: &tessera_review::FactPlace| a.evidence == b.evidence && a.file == b.file && a.selector == b.selector;
    for point in &before.places {
        let text = current.iter().find(|other| same_place(point, other)).map_or("", |other| other.text.as_str());
        diff(&point.text, text, &point.file);
    }
    for point in current {
        if !before.places.iter().any(|old| same_place(old, point)) {
            diff("", &point.text, &point.file);
        }
    }
    Ok(ExitCode::SUCCESS)
}
