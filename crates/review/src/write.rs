//! The file's form: the evidence written from the book and the code, and the acceptance written into a file's text.

use std::collections::HashMap;
use std::fmt::Write as _;

use tessera_corpus::Source;
use tessera_manifest::{Evidence, Reviewed};

use crate::config::{Config, KINDS, hash_of, refs_of, split_ref};
use crate::excerpt::excerpt;
use crate::resolve::watches;
use crate::snapshot::current;

/// A string as JSON writes it, which is also a YAML string.
fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

fn refs_of_kind<'a>(evidence: &'a Evidence, kind: &str) -> Option<&'a Vec<tessera_manifest::Ref>> {
    match kind {
        "code" => evidence.code.as_ref(),
        "model" => evidence.model.as_ref(),
        _ => evidence.test.as_ref(),
    }
}

/// The whole file, written from the book and the code: each entry's `says:` and each reference's `watches:`. Entries are told apart by a blank
/// line. Anything the file held besides these fields is the config's, so nothing else is lost.
#[must_use]
pub fn annotate(source: &dyn Source, config: &Config<'_>, head: &str) -> String {
    let units = config.units(source);
    let mut out = String::new();
    if !head.is_empty() {
        out.push_str(head.trim_end_matches('\n'));
        out.push('\n');
    }
    write!(
        out,
        "capability:\n  spec: {}\n  pages: [{}]\n\nevidence:\n",
        config.spec,
        config.pages.join(", ")
    )
    .expect("writing to a String cannot fail");
    for (index, evidence) in config.evidence.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        writeln!(out, "  - statement: {}", quoted(&evidence.statement)).expect("writing to a String cannot fail");
        if let Some(reviewed) = &evidence.reviewed {
            writeln!(out, "    reviewed: {{rev: \"{}\", hash: \"{}\"}}", reviewed.rev, reviewed.hash).expect("writing to a String cannot fail");
        }
        let body = units.iter().find(|unit| unit.id == evidence.statement);
        let says = body.map(|unit| excerpt(&unit.text)).or_else(|| evidence.says.clone());
        if let Some(says) = says {
            writeln!(out, "    says: {}", quoted(&says)).expect("writing to a String cannot fail");
        }
        for kind in KINDS {
            let Some(refs) = refs_of_kind(evidence, kind).filter(|refs| !refs.is_empty()) else {
                continue;
            };
            writeln!(out, "    {kind}:").expect("writing to a String cannot fail");
            for reference in refs {
                let (at, shows, watched) = split_ref(reference);
                writeln!(out, "      - at: {}", quoted(at)).expect("writing to a String cannot fail");
                if let Some(shows) = shows {
                    writeln!(out, "        shows: {}", quoted(shows)).expect("writing to a String cannot fail");
                } else if let Some(seen) = watches(source, at).or_else(|| watched.map(str::to_owned)) {
                    writeln!(out, "        watches: {}", quoted(&seen)).expect("writing to a String cannot fail");
                }
            }
        }
        if let Some(none) = &evidence.none {
            writeln!(out, "    none: {}", quoted(none)).expect("writing to a String cannot fail");
        }
    }
    out
}

/// Accepts the named evidence as they are now, at the commit `rev`: the marks to write, and the statements refused because a reference does not
/// resolve.
#[must_use]
pub fn stamp(source: &dyn Source, config: &Config<'_>, ids: &[String], rev: &str) -> (HashMap<String, Reviewed>, Vec<String>) {
    let units = config.units(source);
    let mut marks = HashMap::new();
    let mut refused = Vec::new();
    for id in ids {
        let accepted = config
            .get(id)
            .zip(units.iter().find(|unit| unit.id == *id))
            .map(|(evidence, unit)| (evidence, current(source, unit, evidence).1));
        match accepted {
            Some((evidence, errors)) if errors.is_empty() => {
                marks.insert(
                    id.clone(),
                    Reviewed {
                        rev: rev.to_owned(),
                        hash: hash_of(&refs_of(evidence), evidence.none.as_deref()),
                    },
                );
            }
            _ => refused.push(id.clone()),
        }
    }
    (marks, refused)
}

/// The name an entry's head line gives: the YAML scalar after `- <key>: `.
fn entry_name(line: &str, key: &str) -> Option<(usize, String)> {
    let trimmed = line.trim_start();
    let indent = line.len() - trimmed.len();
    let rest = trimmed.strip_prefix("- ")?.strip_prefix(key)?.strip_prefix(": ")?;
    let name = serde_yaml_ng::from_str::<String>(rest).unwrap_or_else(|_| rest.to_owned());
    Some((indent, name))
}

/// Writes `reviewed:` into the entries of a file's text, one line under each entry's `<key>:` line, changing nothing else: a comment, a blank
/// line and the order of the file stay as they are. `key` is `statement` for evidence and `claim` for claims.
#[must_use]
pub fn patch_reviewed<S: std::hash::BuildHasher>(text: &str, key: &str, marks: &HashMap<String, Reviewed, S>) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len() + marks.len());
    let mut at = 0;
    while let Some(&line) = lines.get(at) {
        let Some((indent, name)) = entry_name(line, key) else {
            out.push(line.to_owned());
            at += 1;
            continue;
        };
        let pad = " ".repeat(indent);
        let own = |row: &str| row.starts_with(&format!("{pad}  "));
        // the entry runs to the first line that is not indented under its dash; blank and comment lines after its last field are not its own
        let mut end = at + 1;
        while lines
            .get(end)
            .is_some_and(|row| row.trim().is_empty() || own(row) || row.trim_start().starts_with('#'))
        {
            end += 1;
        }
        let mut last = end;
        while last > at + 1
            && lines
                .get(last - 1)
                .is_some_and(|row| (row.trim().is_empty() || row.trim_start().starts_with('#')) && !own(row))
        {
            last -= 1;
        }
        let body = lines.get(at + 1..last).unwrap_or_default();
        out.push(line.to_owned());
        let reviewed_prefix = format!("{pad}  reviewed:");
        if let Some(mark) = marks.get(&name) {
            out.push(format!("{pad}  reviewed: {{rev: \"{}\", hash: \"{}\"}}", mark.rev, mark.hash));
        } else if let Some(old) = body.iter().find(|row| row.starts_with(&reviewed_prefix)) {
            out.push((*old).to_owned());
        }
        out.extend(body.iter().filter(|row| !row.starts_with(&reviewed_prefix)).map(|row| (*row).to_owned()));
        at = last;
    }
    out.join("\n")
}
