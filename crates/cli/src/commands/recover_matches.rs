use std::collections::BTreeMap;
use std::path::Path;

use tessera_corpus::Source as _;
use tessera_graph::Memory;
use tessera_manifest::Sections;
use tessera_review::{AcceptedFact, Facts, Lock, has_legacy_matches, read_fact_places, restore_fact_matches};

use crate::io::Committed;

pub(super) struct HistoricalMatches<'a> {
    root: &'a Path,
    memory: Option<&'a dyn Memory>,
    projects: BTreeMap<String, Option<Committed<'a>>>,
}

impl<'a> HistoricalMatches<'a> {
    pub(super) fn new(root: &'a Path, memory: Option<&'a dyn Memory>) -> Self {
        Self {
            root,
            memory,
            projects: BTreeMap::new(),
        }
    }

    fn recover(&mut self, name: &str, accepted: &mut AcceptedFact) -> Option<()> {
        if !has_legacy_matches(accepted) {
            return Some(());
        }
        let root = self.root;
        let memory = self.memory;
        let past = self
            .projects
            .entry(accepted.rev.clone())
            .or_insert_with(|| Committed::open(root, &accepted.rev, memory).ok())
            .as_ref()?;
        let yaml = past.read(&accepted.origin)?;
        let mut sections = Sections::default();
        sections.add(&yaml, &accepted.origin).ok()?;
        let rule = sections.facts.iter().find(|fact| fact.entry.name == name)?;
        let read = read_fact_places(past, rule).ok()?;
        restore_fact_matches(accepted, &read).then_some(())
    }

    pub(super) fn prepare_acceptance(&mut self, name: &str, lock: &mut Lock) {
        if let Some(accepted) = lock.facts.get_mut(name)
            && self.recover(name, accepted).is_none()
        {
            // Explicit acceptance is the only way to replace a baseline whose source is no longer available.
            lock.facts.remove(name);
        }
    }

    pub(super) fn restore(&mut self, facts: &Facts<'_>, lock: &mut Lock, ids: &[String]) {
        for &name in facts.items.keys().filter(|name| ids.is_empty() || ids.iter().any(|id| id == **name)) {
            if let Some(accepted) = lock.facts.get_mut(name) {
                let _ = self.recover(name, accepted);
            }
        }
    }
}
