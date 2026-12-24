//! The rules over the history of the project: what each finding is, when it first shows and when it goes, and which commit did it.

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::time::Instant;

use super::project_check::report;
use crate::io::Project;
use crate::io::git_lines;
use anyhow::{Context, Result};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use tessera_graph::{check, judge_relationships};
use tessera_review::{read_facts, read_requirements};

use crate::io::{Source, sections_of};

/// What the rules said at one commit.
#[derive(Serialize, Deserialize)]
struct Row {
    rev: String,
    date: String,
    subject: String,
    ms: u128,
    entities: usize,
    empty: Vec<String>,
    checks: IndexMap<String, Vec<String>>,
    graph: Vec<String>,
}

/// A finding without its line number: the same finding stays the same while the file moves under it.
fn plain(finding: &str) -> String {
    let end = finding.find(char::is_whitespace).unwrap_or(finding.len());
    let (token, rest) = finding.split_at(end);
    if let Some((path, line)) = token.rsplit_once(':')
        && !line.is_empty()
        && line.chars().all(|character| character.is_ascii_digit())
        && let Some(after) = rest.strip_prefix("  ")
    {
        return format!("{path}  {after}");
    }
    finding.to_owned()
}

/// Runs the rules over the last `count` commits up to the commit named, every `step`th, and prints a JSON line for each, oldest first.
///
/// # Errors
/// When the repository or the rulebook cannot be read.
pub fn collect(source: &Source, count: usize, step: usize, json: bool) -> Result<()> {
    let sections = sections_of(&source.rulebook)?;
    let mut commits = git_lines(
        &source.project,
        &["rev-list", "--first-parent", "-n", &count.to_string(), source.rev.as_deref().unwrap_or("HEAD")],
    )?;
    commits.reverse();
    let sampled: Vec<&String> = commits
        .iter()
        .enumerate()
        .filter(|(index, _)| index % step.max(1) == 0 || *index + 1 == commits.len())
        .map(|(_, commit)| commit)
        .collect();
    let memory = source.memory()?;
    let mut revisions = Vec::new();
    for (number, full) in sampled.iter().enumerate() {
        let started = Instant::now();
        let log = git_lines(&source.project, &["log", "-1", "--format=%cs%x09%s", full])?;
        let (date, subject) = log.first().and_then(|line| line.split_once('\t')).unwrap_or_default();
        let project = Project::open(&source.project, full).with_context(|| format!("opening {full}"))?;
        let mut checks: IndexMap<String, Vec<String>> = IndexMap::new();
        for rule in &sections.checks {
            checks.insert(
                rule.name().to_owned(),
                check(&project, rule, memory.as_deref())?.iter().map(|finding| plain(finding)).collect(),
            );
        }
        let requirements = read_requirements(&project, &sections)?;
        let facts = read_facts(&project, &sections, &requirements)?;
        for finding in requirements.problems.into_iter().chain(facts.problems) {
            checks.entry(finding.kind).or_default().push(format!("{}  {}", finding.place, finding.message));
        }
        let verdict = judge_relationships(&project, &sections, memory.as_deref())?;
        let mut graph: Vec<String> = verdict
            .found
            .iter()
            .map(|found| format!("{}|{}|{}", found.shape, found.entity, found.value.as_deref().unwrap_or_default()))
            .collect();
        graph.sort();
        let row = Row {
            rev: full.get(..7).unwrap_or(full).to_owned(),
            date: date.to_owned(),
            subject: subject.to_owned(),
            ms: started.elapsed().as_millis(),
            entities: verdict.entities,
            empty: verdict.empty,
            checks,
            graph,
        };
        let total: usize = row.checks.values().map(Vec::len).sum();
        eprintln!(
            "{}/{} {} {}  {total} check findings, {} graph violations, {} s",
            number + 1,
            sampled.len(),
            row.rev,
            row.date,
            row.graph.len(),
            row.ms / 1000
        );
        if json {
            println!("{}", serde_json::to_string(&row)?);
        } else {
            revisions.push(row);
        }
    }
    if !json {
        report(&HistoryRun { revisions }, false)?;
    }
    Ok(())
}

struct Seen {
    first: usize,
    runs: usize,
    present: bool,
}

fn keys_of(row: &Row) -> Vec<String> {
    let mut keys: Vec<String> = row
        .checks
        .iter()
        .flat_map(|(rule, findings)| findings.iter().map(move |finding| format!("check  {rule}: {finding}")))
        .collect();
    keys.extend(row.graph.iter().map(|found| format!("graph  {found}")));
    keys
}

#[derive(Serialize, Deserialize)]
struct HistoryRun {
    revisions: Vec<Row>,
}

#[derive(Serialize)]
struct RevisionSummary<'a> {
    rev: &'a str,
    checks: usize,
    graph: usize,
    entities: usize,
    seconds: u128,
}

#[derive(Serialize)]
struct Event<'a> {
    rev: &'a str,
    date: &'a str,
    subject: &'a str,
    introduced: Vec<String>,
    cleared: Vec<String>,
}

#[derive(Serialize)]
struct Reappeared<'a> {
    finding: &'a str,
    times: usize,
}

#[derive(Serialize)]
struct Counts {
    distinct: usize,
    retained: usize,
    introduced: usize,
    cleared: usize,
    reappeared: usize,
}

#[derive(Serialize)]
struct Summary<'a> {
    revisions: usize,
    first: Option<&'a str>,
    last: Option<&'a str>,
    samples: Vec<RevisionSummary<'a>>,
    counts: Counts,
    reappeared: Vec<Reappeared<'a>>,
    events: Vec<Event<'a>>,
}

fn rows_of(text: &str) -> Result<Vec<Row>> {
    if text.trim_start().starts_with("revisions") {
        return Ok(serde_toon::from_str::<HistoryRun>(text)?.revisions);
    }
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| Ok(serde_json::from_str(line)?))
        .collect()
}

fn changes(rows: &[Row]) -> (IndexMap<String, Seen>, Vec<Event<'_>>) {
    let mut seen = IndexMap::<String, Seen>::new();
    let mut events = Vec::new();
    let mut before = HashSet::new();
    for (index, row) in rows.iter().enumerate() {
        let now: HashSet<_> = keys_of(row).into_iter().collect();
        let mut introduced: Vec<_> = now.difference(&before).cloned().collect();
        let mut cleared: Vec<_> = before.difference(&now).cloned().collect();
        for key in &introduced {
            let state = seen.entry(key.clone()).or_insert(Seen {
                first: index,
                runs: 0,
                present: false,
            });
            state.runs += 1;
            state.present = true;
        }
        for key in &cleared {
            if let Some(state) = seen.get_mut(key) {
                state.present = false;
            }
        }
        if index > 0 && (!introduced.is_empty() || !cleared.is_empty()) {
            introduced.sort();
            cleared.sort();
            events.push(Event {
                rev: &row.rev,
                date: &row.date,
                subject: &row.subject,
                introduced,
                cleared,
            });
        }
        before = now;
    }
    (seen, events)
}

fn samples(rows: &[Row]) -> Vec<RevisionSummary<'_>> {
    let every = (rows.len() / 12).max(1);
    rows.iter()
        .enumerate()
        .filter(|(index, _)| index % every == 0 || *index + 1 == rows.len())
        .map(|(_, row)| RevisionSummary {
            rev: &row.rev,
            checks: row.checks.values().map(Vec::len).sum(),
            graph: row.graph.len(),
            entities: row.entities,
            seconds: (row.ms + 500) / 1000,
        })
        .collect()
}

/// Reports findings introduced or cleared across the sampled commits.
/// # Errors
/// When the file is neither a TOON history nor a JSON-lines history, or output cannot be written.
pub fn summary(file: &Path, json: bool) -> Result<()> {
    let text = fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    let rows = rows_of(&text)?;
    let (seen, events) = changes(&rows);
    let mut reappeared: Vec<_> = seen
        .iter()
        .filter(|(_, state)| state.runs > 1)
        .map(|(key, state)| Reappeared {
            finding: key,
            times: state.runs - 1,
        })
        .collect();
    reappeared.sort_unstable_by_key(|event| event.finding);
    let count = |keep: &dyn Fn(&Seen) -> bool| seen.values().filter(|state| keep(state)).count();
    let counts = Counts {
        distinct: seen.len(),
        retained: count(&|state| state.first == 0 && state.present),
        introduced: count(&|state| state.first > 0),
        cleared: count(&|state| !state.present),
        reappeared: reappeared.len(),
    };
    report(
        &Summary {
            revisions: rows.len(),
            first: rows.first().map(|row| row.rev.as_str()),
            last: rows.last().map(|row| row.rev.as_str()),
            samples: samples(&rows),
            counts,
            reappeared,
            events,
        },
        json,
    )
}
