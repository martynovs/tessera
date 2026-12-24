use std::io::Write;
use std::process::ExitCode;

use anyhow::Result;
use serde::Serialize;
use tessera_graph::{GraphError, Memory, evaluate, judge_relationships, read_all};
use tessera_manifest::Sections;
use tessera_review::{Change, Lock, Problem, RequirementText, read_facts, read_requirements, review_changes, review_findings};

use super::recover_matches::HistoricalMatches;
use crate::io::{Committed, Source, finish, out};

pub(super) fn report<T: Serialize>(value: &T, json: bool) -> Result<()> {
    let encoded = if json { serde_json::to_string(value)? } else { serde_toon::to_string(value)? };
    let mut out = out();
    writeln!(out, "{encoded}")?;
    finish(&mut out);
    Ok(())
}

/// Prints automatic findings from the rulebook in one structured report.
///
/// # Errors
/// When a rulebook, selector, project revision or output cannot be read or written.
pub fn check_project(source: &Source, json: bool) -> Result<ExitCode> {
    let sections = source.sections()?;
    let memory = source.memory()?;
    let project = Committed::open(&source.project, &source.commit()?, memory.as_deref())?;
    let requirements = read_requirements(&project, &sections)?;
    let facts = read_facts(&project, &sections, &requirements)?;
    let mut lock = source.lock()?;
    HistoricalMatches::new(&source.project, memory.as_deref()).restore(&facts, &mut lock, &[]);
    let mut findings: Vec<_> = review_changes(&requirements, &facts, &lock, &[]).iter().map(Change::problem).collect();
    findings.extend(requirements.problems);
    findings.extend(facts.problems);
    findings.extend(check_files(&project, &sections, memory.as_deref(), Some(&lock))?);
    let result = if findings.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    report(&Findings { findings: &findings }, json)?;
    Ok(result)
}

pub(super) fn check_files(
    project: &dyn tessera_corpus::Source,
    sections: &Sections,
    memory: Option<&dyn Memory>,
    lock: Option<&Lock>,
) -> Result<Vec<Problem>, GraphError> {
    let mut findings = Vec::new();
    let all = read_all(project, &sections.checks, memory)?;
    for (check, values) in sections.checks.iter().zip(&all) {
        let mut errors = evaluate(check, values);
        if errors.is_empty()
            && let Some(sides) = check.reviewed()
            && let Some(lock) = lock
        {
            errors = review_findings(check.name(), sides, values, lock);
        }
        findings.extend(errors.into_iter().map(|message| {
            let (place, what) = message.split_once("  ").unwrap_or(("", &message));
            Problem {
                kind: check.name().to_owned(),
                place: place.to_owned(),
                message: what.to_owned(),
            }
        }));
    }
    let verdict = judge_relationships(project, sections, memory)?;
    findings.extend(verdict.found.into_iter().map(|violation| Problem {
        kind: violation.shape,
        place: violation.at.join(" "),
        message: violation.value.as_ref().map_or_else(
            || format!("{}: {}", violation.entity, violation.message),
            |value| format!("{} -> {value}: {}", violation.entity, violation.message),
        ),
    }));
    findings.extend(verdict.empty.into_iter().map(|place| Problem {
        kind: "gone".to_owned(),
        place,
        message: "selector matched nothing".to_owned(),
    }));
    Ok(findings)
}

#[derive(Serialize)]
struct Findings<'a> {
    findings: &'a [Problem],
}

#[derive(Serialize)]
struct Listing<'a> {
    requirements: Vec<&'a RequirementText>,
    findings: &'a [Problem],
}

/// Prints selected requirement texts (or all when `ids` is empty).
///
/// # Errors
/// When an id is unknown or a project, requirement selector or output cannot be read or written.
pub fn list_requirements(source: &Source, ids: &[String], json: bool) -> Result<ExitCode> {
    let sections = source.sections()?;
    let project = Committed::open(&source.project, &source.commit()?, None)?;
    let read = read_requirements(&project, &sections)?;
    let requirements = if ids.is_empty() {
        read.items.values().collect()
    } else {
        ids.iter()
            .map(|id| read.items.get(id).ok_or_else(|| anyhow::anyhow!("requirement {id} did not resolve")))
            .collect::<Result<_>>()?
    };
    report(
        &Listing {
            requirements,
            findings: &read.problems,
        },
        json,
    )?;
    Ok(ExitCode::SUCCESS)
}
