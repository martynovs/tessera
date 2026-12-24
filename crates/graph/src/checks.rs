use std::collections::{BTreeMap, HashSet};

use tessera_cite::release_trees;
use tessera_corpus::Source;
use tessera_manifest::{Check, Many};

use crate::GraphError;
use crate::extract::extract_file_as;
use crate::memory::{Memory, Reading, key_of};
use crate::values::Item;

const WORDS: [&str; 21] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
];

/// A number as the documents write it: digits, or a word up to twenty; `-1` for what is neither.
#[must_use]
pub fn number(word: &str) -> i64 {
    if !word.is_empty() && word.chars().all(|character| character.is_ascii_digit()) {
        return word.parse().unwrap_or(-1);
    }
    WORDS
        .iter()
        .position(|known| *known == word.to_lowercase())
        .and_then(|at| i64::try_from(at).ok())
        .unwrap_or(-1)
}

const ORDINAL: [&str; 6] = ["first", "second", "third", "fourth", "fifth", "sixth"];

fn where_is(many: &Many) -> String {
    many.sides()
        .iter()
        .filter_map(|side| side.files.first().cloned())
        .collect::<Vec<_>>()
        .join(", ")
}

fn missing(from: &[Item], other: &[Item], elsewhere: &str) -> Vec<String> {
    let known: HashSet<&str> = other.iter().map(|item| item.value.as_str()).collect();
    let mut seen = HashSet::new();
    from.iter()
        .filter(|item| !known.contains(item.value.as_str()) && seen.insert(item.value.clone()))
        .map(|item| format!("{}  {}  — {elsewhere}", item.at, item.value))
        .collect()
}

fn sides_of(rule: &Check) -> Vec<&Many> {
    match rule {
        Check::Same { same, .. } => same.iter().collect(),
        Check::Within { within, .. } => vec![&within.0, &within.1],
        Check::Count { count, .. } => vec![&count.0, &count.1],
        Check::Reviewed { reviewed, .. } => reviewed.iter().collect(),
    }
}

/// What a check finds wrong, given what each of its sides read: lists that disagree, or a side that matches nothing (a query gone stale must
/// not read as agreement).
pub fn evaluate(rule: &Check, read_sides: &[Vec<Item>]) -> Vec<String> {
    let sides = sides_of(rule);
    if let Some(empty) = read_sides.iter().position(Vec::is_empty) {
        let which = ORDINAL.get(empty).map_or_else(|| format!("#{}", empty + 1), |name| (*name).to_owned());
        return vec![format!("the {which} side matches nothing")];
    }
    match rule {
        Check::Reviewed { .. } => Vec::new(),
        Check::Count { .. } => {
            let [said, counted] = read_sides else { return Vec::new() };
            let size = i64::try_from(counted.iter().map(|item| item.value.as_str()).collect::<HashSet<_>>().len()).unwrap_or(-1);
            said.iter()
                .filter(|item| number(&item.value) != size)
                .map(|item| format!("{}  says {}, there are {size}", item.at, item.value))
                .collect()
        }
        Check::Within { .. } => {
            let [a, b] = read_sides else { return Vec::new() };
            missing(a, b, "no such thing")
        }
        Check::Same { .. } => {
            let mut findings = Vec::new();
            for (i, from) in read_sides.iter().enumerate() {
                for (j, other) in read_sides.iter().enumerate() {
                    if i != j {
                        let there = sides.get(j).map_or_else(String::new, |many| where_is(many));
                        findings.extend(missing(from, other, &format!("not in {there}")));
                    }
                }
            }
            findings
        }
    }
}

/// What every side of every check reads, by check and by side, reading each file once for all the sides that name it: a file is parsed once,
/// not once for each check.
/// With a memory, what a side read from a file is kept, and found again while the file, the side and the tool are as they were.
///
/// # Errors
/// When a side cannot be read.
pub fn read_all(source: &dyn Source, rules: &[Check], memory: Option<&dyn Memory>) -> Result<Vec<Vec<Vec<Item>>>, GraphError> {
    // each side of each list of each rule is a task that reads the files its globs name
    let mut tasks: Vec<(usize, usize, &tessera_manifest::Side, bool)> = Vec::new();
    let mut readers: BTreeMap<String, (std::borrow::Cow<'_, str>, Vec<usize>)> = BTreeMap::new();
    for (rule_index, rule) in rules.iter().enumerate() {
        for (many_index, many) in sides_of(rule).into_iter().enumerate() {
            for side in many.sides() {
                if rule.reviewed().is_none() && side.files.iter().any(|file| file.contains(['*', '?', '[', '{'])) {
                    return Err(GraphError::Rule {
                        name: rule.name().to_owned(),
                        why: "list explicit paths in `files`, not globs".to_owned(),
                    });
                }
                let task = tasks.len();
                tasks.push((rule_index, many_index, side, rule.reviewed().is_none()));
                for (path, text) in source.files(&side.files)? {
                    readers.entry(path).or_insert_with(|| (text, Vec::new())).1.push(task);
                }
            }
        }
    }
    let mut items: Vec<Vec<Item>> = tasks.iter().map(|_| Vec::new()).collect();
    let keys: Vec<String> = tasks
        .iter()
        .map(|(_, _, side, plain)| if *plain { key_of(side) } else { format!("{}\u{0}as written", key_of(side)) })
        .collect();
    for (path, (text, wanted)) in &readers {
        let mut reading = Reading::of(memory, text);
        for &task in wanted {
            let Some((_, _, side, plain)) = tasks.get(task) else { continue };
            let Some(key) = keys.get(task) else { continue };
            let read = reading.items(path, key, || extract_file_as(path, text, side, *plain))?;
            if let Some(into) = items.get_mut(task) {
                into.extend(read);
            }
        }
        reading.keep();
        release_trees();
    }
    let mut by_rule: Vec<Vec<Vec<Item>>> = rules.iter().map(|rule| sides_of(rule).iter().map(|_| Vec::new()).collect()).collect();
    for ((rule_index, many_index, ..), read) in tasks.iter().zip(items) {
        if let Some(into) = by_rule.get_mut(*rule_index).and_then(|sides| sides.get_mut(*many_index)) {
            into.extend(read);
        }
    }
    Ok(by_rule)
}

/// What one check finds wrong.
///
/// # Errors
/// When a side cannot be read.
pub fn check(source: &dyn Source, rule: &Check, memory: Option<&dyn Memory>) -> Result<Vec<String>, GraphError> {
    Ok(check_all(source, std::slice::from_ref(rule), memory)?.pop().unwrap_or_default())
}

/// What every check finds wrong, on what `read_all` read.
///
/// # Errors
/// When a side cannot be read.
pub fn check_all(source: &dyn Source, rules: &[Check], memory: Option<&dyn Memory>) -> Result<Vec<Vec<String>>, GraphError> {
    let read = read_all(source, rules, memory)?;
    Ok(rules.iter().zip(&read).map(|(rule, read_sides)| evaluate(rule, read_sides)).collect())
}
