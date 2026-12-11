//! How often `reviewed` checks would have asked for review over the last commits of the project: what a reviewer's queue would have been.

use std::process::ExitCode;

use anyhow::Result;
use serde::Serialize;
use tessera_graph::read_all;
use tessera_review::{Change, Lock, accept_fact, accept_requirement, moved_between, read_facts, read_requirements, review_changes};

use super::project_check::report;

use crate::io::git_lines;
use crate::io::{Project, Source};

/// The commits, oldest first.
fn commits_of(source: &Source, count: usize) -> Result<Vec<String>> {
    let mut commits = git_lines(
        &source.project,
        &[
            "rev-list",
            "--first-parent",
            &format!("--max-count={count}"),
            source.rev.as_deref().unwrap_or("HEAD"),
        ],
    )?;
    commits.reverse();
    Ok(commits)
}

fn subject(source: &Source, commit: &str) -> String {
    git_lines(&source.project, &["log", "-1", "--format=%as %s", commit])
        .ok()
        .and_then(|lines| lines.into_iter().next())
        .unwrap_or_default()
}

#[derive(Serialize)]
struct Replayed<'a> {
    rev: &'a str,
    changed: Vec<Change>,
}

#[derive(Serialize)]
struct Replay<'a> {
    scanned: usize,
    commits_with_changes: usize,
    commits: Vec<Replayed<'a>>,
}

/// Measures what would have reopened review using the current selectors, without a lock on disk.
///
/// # Errors
/// When a commit, selector or output cannot be read or written.
pub fn replay_project(source: &Source, count: usize, json: bool) -> Result<ExitCode> {
    let sections = source.sections()?;
    if sections.requirements.is_empty() && sections.facts.is_empty() && !json && sections.checks.iter().any(|check| check.reviewed().is_some()) {
        return replay_reviews(source, count);
    }
    let commits = commits_of(source, count)?;
    let parent = commits.first().and_then(|first| Project::open(&source.project, &format!("{first}^1")).ok());
    let snapshot = |project: &Project, previous: Option<&Lock>| -> Result<_> {
        let requirements = read_requirements(project, &sections)?;
        let facts = read_facts(project, &sections, &requirements)?;
        let mut baseline = Lock::default();
        for req in requirements.items.values() {
            accept_requirement(&mut baseline, req, "");
        }
        for fact in facts.items.values() {
            accept_fact(&mut baseline, fact, &requirements, "");
        }
        let changed = previous.map_or_else(Vec::new, |old| {
            let mut found = review_changes(&requirements, &facts, old, &[]);
            found.extend(
                old.requirements
                    .keys()
                    .filter(|id| !requirements.items.contains_key(*id))
                    .map(|id| Change::removed("requirement", id)),
            );
            found.extend(
                old.facts
                    .keys()
                    .filter(|id| !facts.items.contains_key(id.as_str()))
                    .map(|id| Change::removed("fact", id)),
            );
            found
        });
        Ok((baseline, changed))
    };
    let mut previous = parent.as_ref().map(|project| snapshot(project, None).map(|(lock, _)| lock)).transpose()?;
    let mut reopened = Vec::new();
    for commit in &commits {
        let project = Project::open(&source.project, commit)?;
        let (baseline, changed) = snapshot(&project, previous.as_ref())?;
        if !changed.is_empty() {
            reopened.push(Replayed { rev: commit, changed });
        }
        previous = Some(baseline);
    }
    report(
        &Replay {
            scanned: commits.len(),
            commits_with_changes: reopened.len(),
            commits: reopened,
        },
        json,
    )?;
    Ok(ExitCode::SUCCESS)
}

fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

/// For each of the last `count` commits, the `reviewed` checks whose sides read something else than at the commit before, and so would have
/// asked for a review.
///
/// # Errors
/// When the repository, the rulebook or a side cannot be read.
pub fn replay_reviews(source: &Source, count: usize) -> Result<ExitCode> {
    let sections = source.sections()?;
    let memory = source.memory()?;
    let commits = commits_of(source, count)?;
    let mut before = match commits.first() {
        Some(first) => Project::open(&source.project, &format!("{first}^1")).ok(),
        None => None,
    }
    .map(|project| read_all(&project, &sections.checks, memory.as_deref()))
    .transpose()?;
    let mut sizes = Vec::new();
    for commit in &commits {
        let project = Project::open(&source.project, commit)?;
        let after = read_all(&project, &sections.checks, memory.as_deref())?;
        let moved: Vec<(&str, Vec<String>)> = before.as_ref().map_or_else(Vec::new, |before| {
            sections
                .checks
                .iter()
                .zip(before.iter().zip(&after))
                .filter_map(|(rule, (was, now))| {
                    let which = moved_between(rule.reviewed()?, was, now);
                    (!which.is_empty()).then(|| (rule.name(), which))
                })
                .collect()
        });
        if !moved.is_empty() {
            sizes.push(moved.len());
            println!("{} {}\n        {} checks", short(commit), subject(source, commit), moved.len());
            for (name, sides) in &moved {
                let shown: String = name.chars().take(100).collect();
                println!("          {shown}  [{}]", sides.join(", "));
            }
        }
        before = Some(after);
    }
    let mut ordered = sizes.clone();
    ordered.sort_unstable();
    println!(
        "\n{} of {} commits ask for review; checks per such commit: median {}, most {}, all {}",
        sizes.len(),
        commits.len(),
        ordered.get(ordered.len() >> 1).copied().unwrap_or(0),
        ordered.last().copied().unwrap_or(0),
        ordered.iter().sum::<usize>()
    );
    Ok(ExitCode::SUCCESS)
}
