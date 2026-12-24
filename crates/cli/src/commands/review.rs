use std::io::Write;
use std::process::ExitCode;

use anyhow::Result;
use tessera_graph::read_all;
use tessera_review::{accept_check, review_findings, show_review};

use crate::io::{Project, Source};
use crate::io::{finish, out};

/// Prints each reviewed check that was never accepted or whose sides moved: each side whole, or as old and new lines; the exit code.
///
/// # Errors
/// When the project, the rulebook or the lock cannot be read.
pub fn show_reviews(source: &Source) -> Result<ExitCode> {
    let sections = source.sections()?;
    let project = source.open()?;
    let memory = source.memory()?;
    let lock = source.lock()?;
    let read = read_all(&project, &sections.checks, memory.as_deref())?;
    let mut out = out();
    for (rule, read_sides) in sections.checks.iter().zip(&read) {
        let Some(sides) = rule.reviewed() else { continue };
        if review_findings(rule.name(), sides, read_sides, &lock).is_empty() {
            continue;
        }
        // the old text is read from the commit the check was accepted at, when the project is in git and has it
        let was = lock
            .accepted
            .get(rule.name())
            .and_then(|accepted| accepted.rev.as_deref())
            .and_then(|rev| Project::open(&source.project, rev).ok())
            .and_then(|old| read_all(&old, std::slice::from_ref(rule), None).ok())
            .and_then(|mut read| read.pop());
        writeln!(out, "\n{}", show_review(rule.name(), sides, read_sides, was.as_deref(), &lock))?;
    }
    finish(&mut out);
    Ok(ExitCode::SUCCESS)
}

/// Accepts the reviewed checks named (or all), as their sides read now, into the lock file; the exit code.
///
/// # Errors
/// When the project, the rulebook or the lock cannot be read or written.
pub fn accept_checks(source: &Source, named: &[String], all: bool) -> Result<ExitCode> {
    let sections = source.sections()?;
    let project = source.open()?;
    let memory = source.memory()?;
    let read = read_all(&project, &sections.checks, memory.as_deref())?;
    let reviewed: Vec<_> = sections
        .checks
        .iter()
        .zip(&read)
        .filter_map(|(rule, read_sides)| rule.reviewed().map(|sides| (rule.name(), sides, read_sides)))
        .collect();
    let wanted: Vec<&str> = if all {
        reviewed.iter().map(|(name, ..)| *name).collect()
    } else {
        named.iter().map(String::as_str).collect()
    };
    let rev = source.accepted_at();
    let mut lock = source.lock()?;
    let mut refused = Vec::new();
    for name in &wanted {
        // a side that reads nothing is a query gone stale, not something to accept
        match reviewed.iter().find(|(known, ..)| known == name) {
            Some((_, sides, read_sides)) if read_sides.iter().all(|items| !items.is_empty()) => {
                lock.accepted.insert((*name).to_owned(), accept_check(sides, read_sides, rev.as_deref()));
            }
            _ => refused.push(*name),
        }
    }
    // a check that was renamed or removed is no longer accepted
    lock.accepted.retain(|name, _| reviewed.iter().any(|(known, ..)| known == name));
    source.save_lock(&lock)?;
    println!(
        "accepted {} into {}; refused {}",
        wanted.len() - refused.len(),
        source.lock_path().display(),
        refused.len()
    );
    for name in &refused {
        println!("  {name}");
    }
    Ok(if refused.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}
