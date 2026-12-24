use std::io::Write;
use std::process::ExitCode;

use anyhow::Result;
use tessera_graph::{judge_relationships, unproven};

use crate::io::Source;
use crate::io::{finish, out};

/// Prints what the shapes find wrong in the graph; the exit code.
///
/// # Errors
/// When the project or the rulebook cannot be read, or a side or a shape fails.
pub fn check_graph(source: &Source) -> Result<ExitCode> {
    let sections = source.sections()?;
    let project = source.open()?;
    let entries: Vec<_> = sections.entities.iter().collect();
    let shapes: Vec<_> = sections.shapes.iter().collect();
    let memory = source.memory()?;
    let verdict = judge_relationships(&project, &sections, memory.as_deref())?;
    let mut out = out();
    for side in &verdict.empty {
        writeln!(out, "EMPTY  {side}: it matches nothing")?;
    }
    let mut shown: Vec<&str> = Vec::new();
    for violation in &verdict.found {
        if shown.contains(&violation.shape.as_str()) {
            continue;
        }
        shown.push(&violation.shape);
        let here: Vec<_> = verdict.found.iter().filter(|other| other.shape == violation.shape).collect();
        writeln!(out, "\n{} ({}): {}", violation.shape, here.len(), violation.message)?;
        for found in here.iter().take(8) {
            let value = found.value.as_deref().map_or_else(String::new, |value| format!(" -> {value}"));
            writeln!(
                out,
                "   {}{value}   {}",
                found.entity,
                found.at.iter().take(2).map(String::as_str).collect::<Vec<_>>().join(" ")
            )?;
        }
        if here.len() > 8 {
            writeln!(out, "   and {} more", here.len() - 8)?;
        }
    }
    writeln!(
        out,
        "\n{} entities from {} rules, {} shapes, {} violations, {} empty regexes",
        verdict.entities,
        entries.len(),
        shapes.len(),
        verdict.found.len(),
        verdict.empty.len()
    )?;
    finish(&mut out);
    Ok(if verdict.found.is_empty() && verdict.empty.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Prints the shapes that do not report the fault injected for them; the exit code.
///
/// # Errors
/// When the project or the rulebook cannot be read.
pub fn prove_faults(source: &Source) -> Result<ExitCode> {
    let sections = source.sections()?;
    if !sections.mutants.is_empty() {
        return super::mutants::test_mutants(source, false);
    }
    let project = source.open()?;
    let memory = source.memory()?;
    let problems = unproven(&project, &sections.entities, &sections.shapes, &sections.faults, &[], memory.as_deref())?;
    let mut out = out();
    for problem in &problems {
        writeln!(out, "{problem}")?;
    }
    writeln!(
        out,
        "{} shapes, {} injected faults, {} problems",
        sections.shapes.len(),
        sections.faults.len(),
        problems.len()
    )?;
    finish(&mut out);
    Ok(if problems.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}
