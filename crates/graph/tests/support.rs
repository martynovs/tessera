//! Small helpers that build rules and projects for the tests.

use tessera_manifest::{Entity, Sections, Shape, Side};

/// The sections that some YAML text holds.
pub fn sections(yaml: &str) -> Sections {
    let mut sections = Sections::default();
    sections.add(yaml, "rules.yaml").expect("valid rules");
    sections
}

/// A side that reads `files` with the regex `take`, and gives `give`.
pub fn side(files: &str, take: &str, give: &str) -> Side {
    Side {
        files: vec![files.to_owned()],
        take: Some(take.to_owned()),
        give: give.to_owned(),
        ..Side::default()
    }
}

/// The entries, by reference as the graph reads them.
pub fn entries(sections: &Sections) -> Vec<&Entity> {
    sections.entities.iter().collect()
}

/// The shapes, by reference as the graph asks them.
pub fn shapes(sections: &Sections) -> Vec<&Shape> {
    sections.shapes.iter().collect()
}
