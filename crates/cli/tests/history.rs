use std::fmt::Write as _;
use std::fs;

use crate::support::{Fixture, run};

/// The repository after three commits: the lists disagree, agree, and disagree again.
fn flipping() -> Fixture {
    let fixture = Fixture::standard();
    fixture.commit(&[("b.txt", "one two")], "agree");
    fixture.commit(&[("b.txt", "one three")], "disagree");
    fixture
}

fn rows(text: &str) -> Vec<serde_json::Value> {
    if text.starts_with("revisions") {
        let report: serde_json::Value = serde_toon::from_str(text).expect("a TOON history");
        return report.get("revisions").and_then(serde_json::Value::as_array).expect("revisions").clone();
    }
    text.lines().map(|line| serde_json::from_str(line).expect("a JSON line")).collect()
}

fn summary_of(file: &std::path::Path) -> serde_json::Value {
    let summary = run(&["history", "summary", "--json", "--file", file.to_str().expect("text")]);
    assert_eq!(summary.code, Some(0), "{}", summary.err);
    serde_json::from_str(&summary.out).expect("a structured history summary")
}

#[test]
fn history_run_prints_one_json_line_for_each_commit_oldest_first() {
    let fixture = flipping();
    let run = fixture.judge(&["history", "run", "--count", "3", "--no-cache", "--json"]);
    assert_eq!(run.code, Some(0), "{}", run.err);
    let rows = rows(&run.out);
    let subjects: Vec<&str> = rows.iter().map(|row| row["subject"].as_str().expect("a subject")).collect();
    assert_eq!(subjects, ["first", "agree", "disagree"]);
    assert_eq!(rows[0]["date"], "2020-01-02");
    assert_eq!(rows[0]["rev"].as_str().expect("a rev").len(), 7);
    let words: Vec<usize> = rows.iter().map(|row| row["checks"]["words"].as_array().expect("findings").len()).collect();
    assert_eq!(words, [2, 0, 2]);
    assert_eq!(rows[0]["graph"], serde_json::json!(["WordIsTagged|two|"]));
    assert_eq!(rows[1]["graph"], serde_json::json!([]));
    assert_eq!(rows[0]["checks"]["words"][0], "a.txt  two  — not in b.txt");
    assert!(run.err.contains("1/3 "), "{}", run.err);
    assert!(run.err.contains("3/3 "), "{}", run.err);
}

#[test]
fn history_run_reads_every_nth_commit_and_always_the_last() {
    let fixture = flipping();
    fixture.commit(&[("c.txt", "more")], "fourth");
    let run = fixture.judge(&["history", "run", "--count", "4", "--step", "2", "--no-cache"]);
    let subjects: Vec<String> = rows(&run.out)
        .iter()
        .map(|row| row["subject"].as_str().expect("a subject").to_owned())
        .collect();
    assert_eq!(subjects, ["first", "disagree", "fourth"]);
}

#[test]
fn history_run_reads_the_commits_up_to_the_revision_named() {
    let fixture = flipping();
    let run = fixture.judge(&["history", "run", "--count", "5", "--rev", "HEAD~1", "--no-cache"]);
    let subjects: Vec<String> = rows(&run.out)
        .iter()
        .map(|row| row["subject"].as_str().expect("a subject").to_owned())
        .collect();
    assert_eq!(subjects, ["first", "agree"]);
}

#[test]
fn history_run_names_the_revision_that_does_not_exist() {
    let run = Fixture::standard().judge(&["history", "run", "--count", "2", "--rev", "nowhere", "--no-cache"]);
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("rev-list"), "{}", run.err);
}

#[test]
fn history_summary_tells_what_came_went_and_came_back() {
    let fixture = flipping();
    let history = fixture.judge(&["history", "run", "--count", "3", "--no-cache"]);
    let file = fixture.cache().with_extension("jsonl");
    fs::write(&file, &history.out).expect("the history");
    let summary = summary_of(&file);
    assert_eq!(summary["revisions"], 3);
    assert_eq!(summary["events"].as_array().expect("events").len(), 2);
    assert_eq!(
        summary["counts"],
        serde_json::json!({"distinct": 3, "retained": 3, "introduced": 0, "cleared": 0, "reappeared": 3})
    );
    let cleared = summary["events"][0]["cleared"].as_array().expect("cleared findings");
    assert!(cleared.contains(&serde_json::json!("check  words: a.txt  two  — not in b.txt")));
    assert!(cleared.contains(&serde_json::json!("graph  WordIsTagged|two|")));
    let added = summary["events"][1]["introduced"].as_array().expect("introduced findings");
    assert!(added.contains(&serde_json::json!("check  words: a.txt  two  — not in b.txt")));
}

#[test]
fn history_summary_counts_the_findings_that_came_later_and_those_gone() {
    let fixture = Fixture::standard();
    fixture.commit(&[("b.txt", "one two")], "agree");
    fixture.commit(&[("a.txt", "one two four"), ("b.txt", "one two five")], "new words");
    let history = fixture.judge(&["history", "run", "--count", "3", "--no-cache"]);
    let file = fixture.cache().with_extension("jsonl");
    fs::write(&file, &history.out).expect("the history");
    let summary = summary_of(&file);
    assert_eq!(
        summary["counts"],
        serde_json::json!({"distinct": 6, "retained": 0, "introduced": 3, "cleared": 3, "reappeared": 0})
    );
}

#[test]
fn history_summary_samples_the_revisions_of_a_long_history() {
    let mut history = String::new();
    for number in 0..30 {
        writeln!(
            history,
            "{{\"rev\":\"r{number:06}\",\"date\":\"d\",\"subject\":\"s\",\"ms\":1500,\"entities\":1,\"empty\":[],\"checks\":{{}},\"graph\":[]}}"
        )
        .expect("writing to a String cannot fail");
    }
    let fixture = Fixture::empty();
    let file = fixture.cache().with_extension("jsonl");
    fs::write(&file, history).expect("the history");
    let summary = summary_of(&file);
    let samples = summary["samples"].as_array().expect("sample rows");
    assert_eq!(samples.len(), 16);
    assert_eq!(samples.first().expect("first")["rev"], "r000000");
    assert_eq!(samples.last().expect("last")["rev"], "r000029");
    assert_eq!(samples[0]["seconds"], 2);
    assert_eq!(summary["counts"]["distinct"], 0);
}

#[test]
fn history_summary_reports_zero_revisions_for_an_empty_history() {
    let fixture = Fixture::empty();
    let file = fixture.cache().with_extension("jsonl");
    fs::write(&file, "\n").expect("an empty history");
    let summary = run(&["history", "summary", "--file", file.to_str().expect("text")]);
    assert_eq!(summary.code, Some(0));
    assert!(summary.out.contains("revisions: 0"), "{}", summary.out);
}

#[test]
fn history_summary_names_a_file_that_is_not_a_history() {
    let fixture = Fixture::empty();
    let file = fixture.cache().with_extension("jsonl");
    fs::write(&file, "not json\n").expect("a file");
    let summary = run(&["history", "summary", "--file", file.to_str().expect("text")]);
    assert_eq!(summary.code, Some(2));
    let missing = run(&["history", "summary", "--file", "/nonexistent/history.jsonl"]);
    assert_eq!(missing.code, Some(2));
    assert!(missing.err.contains("reading /nonexistent/history.jsonl"), "{}", missing.err);
}

#[test]
fn history_run_keeps_a_finding_that_names_no_line_as_it_is() {
    let fixture = Fixture::standard();
    fixture.rule(
        "checks.yaml",
        concat!(
            "checks:\n  - name: gone\n    same:\n",
            "      - {files: [nothing.txt], take: '(?<w>[a-z]+)', give: '$w'}\n",
            "      - {files: [a.txt], take: '(?<w>[a-z]+)', give: '$w'}\n",
        ),
    );
    let run = fixture.judge(&["history", "run", "--count", "1", "--no-cache"]);
    assert_eq!(run.code, Some(0), "{}", run.err);
    assert_eq!(rows(&run.out)[0]["checks"]["gone"], serde_json::json!(["the first side matches nothing"]));
}
