use std::fs;
use std::path::Path;
use std::process::ExitCode;

use crate::io::{GitRevision, Worktree};
use anyhow::{Context, Result};
use tessera_cite::{Options, outline};
use tessera_corpus::Source as _;

use super::project_check::report;

#[derive(serde::Serialize)]
struct SyntaxTree<'a> {
    file: &'a str,
    tree: Vec<&'a str>,
}

/// Prints the syntax tree of a file: of a file on disk; of a file of a project directory, as it is on disk; or, with a commit, as it is in it. The
/// exit code.
///
/// # Errors
/// When the file cannot be read, has no grammar, or does not parse.
pub fn show_tree(file: &str, project: Option<&Path>, rev: Option<&str>, options: Options, json: bool) -> Result<ExitCode> {
    let shown = match (project, rev) {
        (Some(repository), Some(rev)) => {
            let (opened, _) = GitRevision::resolve(repository, rev)?;
            let text = opened
                .read(file)
                .with_context(|| format!("{file} is not in {} at {rev}", repository.display()))?;
            outline(file, &text, options)?
        }
        (Some(directory), None) => {
            let disk = Worktree::new(directory);
            let text = disk.read(file).with_context(|| format!("{file} is not in {}", directory.display()))?;
            outline(file, &text, options)?
        }
        (None, _) => outline(file, &fs::read_to_string(file).with_context(|| format!("reading {file}"))?, options)?,
    };
    report(
        &SyntaxTree {
            file,
            tree: shown.lines().collect(),
        },
        json,
    )?;
    Ok(ExitCode::SUCCESS)
}
