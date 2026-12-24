use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Must, OneOrList, Place};

/// The selectors that supply the captures of a link statement.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum LinkSource {
    /// A link whose captures can come from more than one file.
    Together {
        /// The selectors, each with its own file and query or regex.
        source: OneOrList<Place>,
    },
    /// A link read by one selector.
    One(Place),
}

/// Named relationships extracted from source files.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
pub struct LinkEntry {
    /// The files and selectors.
    #[serde(flatten)]
    pub locations: LinkSource,
    /// Relationship templates whose endpoints are `Class:key` references.
    pub statements: OneOrList<String>,
}

/// A condition over selected entities or their relationships.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Condition {
    /// No selected entity may reach itself through the specified relationship.
    Acyclic {
        /// The relationship's action name.
        acyclic: String,
        /// The message on a finding.
        message: String,
    },
    /// A property or a graph predicate must hold.
    Graph(Must),
}

/// Conditions each entity of the named classes must satisfy.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Constraint {
    /// The name printed with a finding and used by mutants.
    pub name: String,
    /// The entity classes to check.
    pub entities: OneOrList<String>,
    /// Properties every selected entity must have.
    pub props: Option<OneOrList<String>>,
    /// Additional conditions.
    #[serde(default)]
    pub must: Vec<Condition>,
}

/// A deliberate, in-memory edit every named check must detect.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Mutant {
    /// Checks that must each produce a new finding.
    pub checks: OneOrList<String>,
    /// The project file to change.
    pub file: String,
    /// The exact text of the first matching occurrence to replace.
    pub find: String,
    /// The text that replaces it.
    pub replace: String,
}
