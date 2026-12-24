use std::collections::BTreeMap;

use tessera_cite::release_trees;
use tessera_corpus::Source;
use tessera_manifest::{Entity, Scalar};

use crate::GraphError;
use crate::checks::number;
use crate::extract::extract_file;
use crate::memory::{Memory, Reading, key_of};
use crate::store::Graph;
use crate::terms::{Object, Triple, node, term};
use crate::values::{Item, fill};

/// Facts the entities do not make, made from the files as they are given.
pub trait FactSource {
    /// The facts, made from the files of the project.
    fn facts(&self, source: &dyn Source) -> Vec<Triple>;
}

fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The triples one item of an entry makes: the entity, its key, where it was read, and its properties and links.
fn triples_of(entry: &Entity, item: &Item) -> Vec<Triple> {
    let subject = node(&entry.entity, &item.value);
    let mut made = vec![
        Triple::is_a(&subject, &entry.entity),
        Triple::new(&subject, "key", Object::Text(item.value.clone())),
        Triple::new(&subject, "at", Object::Text(item.at.clone())),
    ];
    for (property, template) in entry.set.iter().flatten() {
        let (text, object) = match template {
            Scalar::Flag(flag) => (flag.to_string(), Object::Flag(*flag)),
            Scalar::Number(value) => (value.to_string(), Object::Integer(*value)),
            Scalar::Text(template) => {
                let text = squash(&fill(template, &item.groups));
                let object = if entry.number.iter().flatten().any(|name| name == property) {
                    Object::Integer(number(&text))
                } else {
                    Object::Text(text.clone())
                };
                (text, object)
            }
        };
        if !text.is_empty() {
            made.push(Triple {
                subject: subject.clone(),
                predicate: term(property),
                object,
            });
        }
    }
    // a link is an edge to another entity (its class and key), which a shape can follow, through any number of them with `rx:p+`
    for (property, link) in entry.links.iter().flatten() {
        let key = squash(&fill(&link.key, &item.groups));
        if !key.is_empty() {
            made.push(Triple {
                subject: subject.clone(),
                predicate: term(property),
                object: Object::Iri(node(&link.to, &key)),
            });
        }
    }
    made
}

/// What the entries read from the files, and the facts of the other sources, as a graph; and the entries that read nothing (a rule gone stale
/// must not read as "nothing to check"). Each file is read once, by every entry that names it, and its tree is freed before the next.
/// With a memory, what an entry read from a file is kept, and found again while the file, the entry and the tool are as they were.
///
/// # Errors
/// When a side cannot be read.
pub fn build(source: &dyn Source, entries: &[&Entity], facts: &[&dyn FactSource], memory: Option<&dyn Memory>) -> Result<(Graph, Vec<String>), GraphError> {
    let graph = Graph::new()?;
    let mut readers: BTreeMap<String, (std::borrow::Cow<'_, str>, Vec<usize>)> = BTreeMap::new();
    for (index, entry) in entries.iter().enumerate() {
        for (path, text) in source.files(&entry.from.side().files)? {
            readers.entry(path).or_insert_with(|| (text, Vec::new())).1.push(index);
        }
    }
    let keys: Vec<String> = entries.iter().map(|entry| key_of(entry.from.side())).collect();
    let mut read = vec![0_usize; entries.len()];
    for (path, (text, indexes)) in &readers {
        let mut reading = Reading::of(memory, text);
        for &index in indexes {
            let Some(entry) = entries.get(index) else { continue };
            let Some(key) = keys.get(index) else { continue };
            let items = reading.items(path, key, || extract_file(path, text, entry.from.side()))?;
            if let Some(count) = read.get_mut(index) {
                *count += items.len();
            }
            for item in &items {
                for triple in triples_of(entry, item) {
                    graph.add(&triple)?;
                }
            }
        }
        reading.keep();
        release_trees();
    }
    for facts in facts {
        for triple in facts.facts(source) {
            graph.add(&triple)?;
        }
    }
    let empty = entries
        .iter()
        .zip(&read)
        .filter(|(_, count)| **count == 0)
        .map(|(entry, _)| format!("{} from {}", entry.entity, entry.from.side().files.first().map_or("", String::as_str)))
        .collect();
    Ok((graph, empty))
}
