//! A small project, its history and a capability over it, shared by the tests.

use std::collections::HashMap;

use tessera_corpus::{MemorySource, Revisions, Source};
use tessera_manifest::Sections;

pub const SPEC: &str = "## Requirement: Answer\nThe node SHALL answer.\n\n### Scenario: Quick\nWHEN asked\nTHEN answered\n";
pub const PAGE: &str = "Intro text.\n";
pub const LIB: &str = "/// doc\npub fn answer() -> u32 {\n    // a comment\n    let x = 1;\n    x + 41\n}\n";

/// The project as it is now.
pub fn project() -> MemorySource {
    MemorySource::new([("spec.md", SPEC), ("handbook/p.md", PAGE), ("src/lib.rs", LIB)])
}

/// The project with its code changed.
pub fn changed_code() -> MemorySource {
    MemorySource::new([
        ("spec.md", SPEC),
        ("handbook/p.md", PAGE),
        ("src/lib.rs", LIB.replace("x + 41", "x + 42").as_str()),
    ])
}

/// The project with a statement changed.
pub fn changed_spec() -> MemorySource {
    MemorySource::new([
        ("spec.md", SPEC.replace("SHALL answer", "SHALL reply").as_str()),
        ("handbook/p.md", PAGE),
        ("src/lib.rs", LIB),
    ])
}

/// The commits of a history, by name.
#[derive(Default)]
pub struct History {
    commits: HashMap<String, MemorySource>,
}

impl History {
    pub fn with(mut self, rev: &str, project: MemorySource) -> Self {
        self.commits.insert(rev.to_owned(), project);
        self
    }
}

impl Revisions for History {
    fn at(&self, revision: &str) -> Box<dyn Source + '_> {
        Box::new(self.commits.get(revision).cloned().unwrap_or_default())
    }
}

/// The sections of a directory that declares the capability over the project, and what else the text holds.
pub fn sections(more: &str) -> Sections {
    let mut sections = Sections::default();
    sections
        .add(&format!("capability: {{spec: spec.md, pages: [handbook/p.md]}}\n{more}"), "d/one.yaml")
        .expect("a valid directory");
    sections
}
