use std::io::Write;
use std::process::ExitCode;

use anyhow::Result;
use tessera_graph::{evaluate, read_all};
use tessera_review::{Lock, review_findings};

use crate::io::Source;
use crate::io::{finish, out};

/// Prints each check of the rulebook with what disagrees, or what a person has yet to read; the exit code.
///
/// # Errors
/// When the project or the rulebook cannot be read, or a side cannot be read.
pub fn check_lists(source: &Source) -> Result<ExitCode> {
    let sections = source.sections()?;
    let project = source.open()?;
    let memory = source.memory()?;
    let read = read_all(&project, &sections.checks, memory.as_deref())?;
    let lock = if sections.checks.iter().any(|rule| rule.reviewed().is_some()) {
        source.lock()?
    } else {
        Lock::default()
    };
    let mut out = out();
    let mut bad = 0;
    for (rule, read_sides) in sections.checks.iter().zip(&read) {
        let mut findings = evaluate(rule, read_sides);
        if let Some(sides) = rule.reviewed()
            && findings.is_empty()
        {
            findings = review_findings(rule.name(), sides, read_sides, &lock);
        }
        bad += findings.len();
        if findings.is_empty() {
            writeln!(out, " ok  {}", rule.name())?;
        } else {
            writeln!(out, "{:>3}  {}", findings.len(), rule.name())?;
        }
        for finding in findings.iter().take(15) {
            writeln!(out, "       {finding}")?;
        }
        if findings.len() > 15 {
            writeln!(out, "       and {} more", findings.len() - 15)?;
        }
    }
    finish(&mut out);
    Ok(if bad > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}
