//! The checks a person reads together (`reviewed`): what each side read when they accepted it, and what it reads now.

use std::fmt::Write as _;

use tessera_graph::Item;
use tessera_manifest::Many;
use tessera_tidy::split_lines;

use crate::lock::{Accepted, Lock, fingerprint_of};

/// What a side is called in the lock and in what a reviewer reads: its place in the check, and the files it names.
fn label(index: usize, many: &Many) -> String {
    let files: Vec<&str> = many.sides().iter().flat_map(|side| side.files.iter().map(String::as_str)).collect();
    format!("{} {}", index + 1, files.join(", "))
}

fn print_of(read: &[Item]) -> String {
    fingerprint_of(read.iter().map(|item| item.value.as_str()))
}

/// A fingerprint of the sides as they are written: an edit of a query or a glob after the acceptance shows as a different identity.
#[must_use]
pub fn identity(sides: &[Many]) -> String {
    let written = serde_json::to_string(sides).unwrap_or_default();
    fingerprint_of([written.as_str()])
}

/// What is wrong with a check that has been read: it was never accepted, its sides were rewritten, or a side reads something else.
#[must_use]
pub fn findings(name: &str, sides: &[Many], read: &[Vec<Item>], lock: &Lock) -> Vec<String> {
    let Some(accepted) = lock.accepted.get(name) else {
        return vec!["never accepted".to_owned()];
    };
    if accepted.identity != identity(sides) {
        return vec!["its sides were edited after it was accepted".to_owned()];
    }
    sides
        .iter()
        .zip(read)
        .enumerate()
        .filter(|(index, (many, items))| accepted.points.get(&label(*index, many)) != Some(&print_of(items)))
        .map(|(index, (many, _))| format!("{} moved since it was accepted", label(index, many)))
        .collect()
}

/// What accepting the check records: its identity, and what each side reads. `rev` is the commit the project was on, where it has one: where a
/// later review reads the old text from.
#[must_use]
pub fn accept(sides: &[Many], read: &[Vec<Item>], rev: Option<&str>) -> Accepted {
    Accepted {
        identity: identity(sides),
        rev: rev.map(str::to_owned),
        points: sides
            .iter()
            .zip(read)
            .enumerate()
            .map(|(index, (many, items))| (label(index, many), print_of(items)))
            .collect(),
    }
}

/// What a reviewer reads: the name, then each side: whole when the check was never accepted or the side did not move, and as old and new lines
/// when it moved. `was` is what the sides read at the commit the check was accepted at, when there is one.
#[must_use]
pub fn show(name: &str, sides: &[Many], read: &[Vec<Item>], was: Option<&[Vec<Item>]>, lock: &Lock) -> String {
    let accepted = lock.accepted.get(name).filter(|accepted| accepted.identity == identity(sides));
    let mut out = format!("## {name}");
    for (index, (many, items)) in sides.iter().zip(read).enumerate() {
        let label = label(index, many);
        let moved = accepted.is_some_and(|accepted| accepted.points.get(&label) != Some(&print_of(items)));
        write!(out, "\n-- {label}").expect("writing to a String cannot fail");
        if !moved {
            for item in items {
                let shown: String = item.value.chars().take(400).collect();
                write!(out, "\n   {shown}{}", if item.value.chars().count() > 400 { " …" } else { "" }).expect("writing to a String cannot fail");
            }
            continue;
        }
        // the commit may not hold what was accepted (a file edited on disk, then accepted): its text is shown only when it is that text
        let before = was
            .and_then(|was| was.get(index))
            .filter(|before| accepted.is_some_and(|accepted| accepted.points.get(&label) == Some(&print_of(before))));
        let Some(before) = before else {
            out.push_str("\n   moved since it was accepted; its old text is not available");
            continue;
        };
        let old: Vec<&str> = before.iter().flat_map(|item| split_lines(&item.value)).collect();
        let fresh: Vec<&str> = items.iter().flat_map(|item| split_lines(&item.value)).collect();
        for line in old.iter().filter(|line| !fresh.contains(line)) {
            write!(out, "\n   - {line}").expect("writing to a String cannot fail");
        }
        for line in fresh.iter().filter(|line| !old.contains(line)) {
            write!(out, "\n   + {line}").expect("writing to a String cannot fail");
        }
    }
    out
}

/// The sides of a check that read something else after than before, named as the lock names them.
#[must_use]
pub fn moved_between(sides: &[Many], before: &[Vec<Item>], after: &[Vec<Item>]) -> Vec<String> {
    sides
        .iter()
        .zip(before.iter().zip(after))
        .enumerate()
        .filter(|(_, (_, (was, now)))| print_of(was) != print_of(now))
        .map(|(index, (many, _))| label(index, many))
        .collect()
}
