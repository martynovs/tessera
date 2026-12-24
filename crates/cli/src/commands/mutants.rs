use std::collections::BTreeSet;
use std::process::ExitCode;

use anyhow::Result;
use serde::Serialize;
use tessera_corpus::{Injected, Source as _};
use tessera_review::{read_facts, read_requirements};

use crate::io::{Project, Source};

use super::project_check::{check_files, report};

#[derive(Serialize)]
struct ResultOfMutant<'a> {
    file: &'a str,
    caught: Vec<&'a str>,
    survived: Vec<&'a str>,
    error: Option<&'a str>,
}

#[derive(Serialize)]
struct Mutants<'a> {
    mutants: Vec<ResultOfMutant<'a>>,
}

/// Runs in-memory edits and checks whether each named rule produces a new finding.
///
/// # Errors
/// When the project, a rulebook or an output cannot be read or written.
pub fn test_mutants(source: &Source, json: bool) -> Result<ExitCode> {
    let sections = source.sections()?;
    let project = Project::open(&source.project, &source.commit()?)?;
    let memory = source.memory()?;
    let run = |project: &dyn tessera_corpus::Source| -> Result<_> {
        let mut findings = check_files(project, &sections, memory.as_deref(), None)?;
        let requirements = read_requirements(project, &sections)?;
        let facts = read_facts(project, &sections, &requirements)?;
        findings.extend(requirements.problems);
        findings.extend(facts.problems);
        Ok(findings.into_iter().map(|problem| (problem.kind, problem.message)).collect::<BTreeSet<_>>())
    };
    let baseline = run(&project)?;
    let mut results = Vec::new();
    for mutant in &sections.mutants {
        let entry = &mutant.entry;
        let mut result = ResultOfMutant {
            file: &entry.file,
            caught: Vec::new(),
            survived: Vec::new(),
            error: None,
        };
        if let Some(text) = project.read(&entry.file).filter(|text| !entry.find.is_empty() && text.contains(&entry.find)) {
            let injected = Injected::new(&project, &entry.file, text.replacen(&entry.find, &entry.replace, 1));
            let changed = run(&injected)?;
            let new: BTreeSet<&str> = changed.difference(&baseline).map(|(check, _)| check.as_str()).collect();
            (result.caught, result.survived) = entry.checks.as_slice().iter().map(String::as_str).partition(|check| new.contains(check));
        } else {
            result.error = Some("the file does not contain the text to replace");
        }
        results.push(result);
    }
    let failed = results.iter().any(|result| result.error.is_some() || !result.survived.is_empty());
    report(&Mutants { mutants: results }, json)?;
    Ok(if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}
