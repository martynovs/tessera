//! What the evidence says, as facts of the graph the shapes are asked of: a statement for each statement of the spec and the pages, and a cited
//! item for each reference, with what each said now and what it said when the evidence was accepted. Nothing here judges: whether a statement
//! is tied, broken or moved is a shape, like every other rule.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use tessera_corpus::{Revisions, Source};
use tessera_graph::{FactSource, Object, Triple, node};

use crate::config::{Config, hash_of, refs_of, split_ref};
use crate::excerpt::excerpt;
use crate::resolve::{resolve, watches};

/// The facts of a capability's evidence.
pub struct StatementFacts<'a> {
    config: &'a Config<'a>,
    revisions: &'a dyn Revisions,
    then: RefCell<HashMap<String, HashMap<String, String>>>,
}

impl<'a> StatementFacts<'a> {
    /// The facts of the evidence of `config`, comparing with the commits `revisions` reads.
    #[must_use]
    pub fn new(config: &'a Config<'a>, revisions: &'a dyn Revisions) -> Self {
        Self {
            config,
            revisions,
            then: RefCell::new(HashMap::new()),
        }
    }

    /// What a statement said at a commit.
    fn text_then(&self, rev: &str, id: &str) -> Option<String> {
        let mut then = self.then.borrow_mut();
        let units = then.entry(rev.to_owned()).or_insert_with(|| {
            let at = self.revisions.at(rev);
            self.config.units(&*at).into_iter().map(|unit| (unit.id, unit.text)).collect()
        });
        units.get(id).cloned()
    }
}

impl FactSource for StatementFacts<'_> {
    fn facts(&self, source: &dyn Source) -> Vec<Triple> {
        let config = self.config;
        let mut triples = Vec::new();
        let units = config.units(source);
        let ids: Vec<&str> = {
            let mut seen = HashSet::new();
            units
                .iter()
                .map(|unit| unit.id.as_str())
                .chain(config.evidence.iter().map(|evidence| evidence.statement.as_str()))
                .filter(|id| seen.insert(*id))
                .collect()
        };
        for id in ids {
            let subject = node("Statement", id);
            triples.push(Triple::is_a(&subject, "Statement"));
            triples.push(Triple::new(&subject, "key", Object::Text(id.to_owned())));
            let unit = units.iter().find(|unit| unit.id == id);
            if let Some(unit) = unit {
                triples.push(Triple::new(&subject, "inSpec", Object::Flag(true)));
                triples.push(Triple::new(&subject, "at", Object::Text(unit.at.clone())));
                triples.push(Triple::new(&subject, "text", Object::Text(unit.text.clone())));
            }
            let Some(evidence) = config.get(id) else { continue };
            triples.push(Triple::new(&subject, "tied", Object::Flag(true)));
            let refs = refs_of(evidence);
            triples.push(Triple::new(&subject, "refs", Object::Integer(i64::try_from(refs.len()).unwrap_or(i64::MAX))));
            if let Some(none) = &evidence.none {
                triples.push(Triple::new(&subject, "none", Object::Text(none.clone())));
            }
            if let Some(unit) = unit {
                triples.push(Triple::new(
                    &subject,
                    "saysOk",
                    Object::Flag(evidence.says.as_deref() == Some(excerpt(&unit.text).as_str())),
                ));
            }
            // what it said when it was accepted is read only while the evidence is as it was then: edited evidence is asked about as a whole
            let accepted = evidence.reviewed.as_ref();
            let hash_ok = accepted.is_some_and(|reviewed| reviewed.hash == hash_of(&refs, evidence.none.as_deref()));
            if let Some(reviewed) = accepted {
                triples.push(Triple::new(&subject, "accepted", Object::Text(reviewed.rev.clone())));
                triples.push(Triple::new(&subject, "hashOk", Object::Flag(hash_ok)));
            }
            let accepted_rev = accepted.filter(|_| hash_ok).map(|reviewed| reviewed.rev.as_str());
            if let Some(rev) = accepted_rev
                && let Some(then) = self.text_then(rev, id)
            {
                triples.push(Triple::new(&subject, "textThen", Object::Text(then)));
            }
            let shown: HashMap<_, _> = [&evidence.code, &evidence.model, &evidence.test]
                .into_iter()
                .flatten()
                .flatten()
                .map(|reference| (crate::config::ref_key(reference), split_ref(reference)))
                .collect();
            let then_source = accepted_rev.map(|rev| self.revisions.at(rev));
            for reference in &refs {
                let item = node("CitedItem", &format!("{id} <- {reference}"));
                triples.push(Triple::is_a(&item, "CitedItem"));
                triples.push(Triple::new(&item, "key", Object::Text(format!("{id} <- {reference}"))));
                triples.push(Triple::new(&item, "ref", Object::Text(reference.to_string())));
                triples.push(Triple::new(&subject, "backedBy", Object::Iri(item.clone())));
                triples.push(Triple::new(&item, "of", Object::Iri(subject.clone())));
                match resolve(source, reference) {
                    Ok(text) => {
                        triples.push(Triple::new(&item, "resolves", Object::Flag(true)));
                        triples.push(Triple::new(&item, "text", Object::Text(text)));
                    }
                    Err(error) => {
                        triples.push(Triple::new(&item, "resolves", Object::Flag(false)));
                        triples.push(Triple::new(&item, "error", Object::Text(error)));
                    }
                }
                let object = shown.get(reference);
                let at = object.map_or(&**reference, |(at, _, _)| *at);
                if object.is_none_or(|(_, shows, _)| shows.is_none())
                    && let Some(watched) = watches(source, at)
                {
                    let seen = object.and_then(|(_, _, watches)| *watches);
                    triples.push(Triple::new(&item, "watchOk", Object::Flag(seen == Some(watched.as_str()))));
                }
                if let Some(then) = &then_source
                    && let Ok(old) = resolve(&**then, reference)
                {
                    triples.push(Triple::new(&item, "textThen", Object::Text(old)));
                }
            }
        }
        triples
    }
}
