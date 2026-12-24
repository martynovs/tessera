use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One value or several of the same kind.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum OneOrList<T> {
    /// A single value.
    One(T),
    /// A list of values.
    List(Vec<T>),
}

impl<T> OneOrList<T> {
    /// The values in YAML order.
    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        match self {
            Self::One(value) => std::slice::from_ref(value),
            Self::List(values) => values,
        }
    }
}

/// A selection of text with source locations.
#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
pub struct Place {
    /// A particular file in the project.
    pub file: Option<String>,
    /// Files to search for matches.
    pub files: Option<OneOrList<String>>,
    /// Tree-sitter queries to run on the file.
    pub query: Option<OneOrList<String>>,
    /// A named declaration or heading.
    pub item: Option<String>,
    /// A regex to run inside each match, or on its own over the file.
    pub take: Option<String>,
    /// A template filled with named regex groups.
    pub give: Option<String>,
    /// Run queries on the Markdown inline tree.
    pub inline: Option<bool>,
}

/// Text excluded from requirement discovery or a particular requirement.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
pub struct Exception {
    /// The selector for the text to remove.
    #[serde(flatten)]
    pub place: Place,
    /// Why the selected text is not part of the requirement.
    pub reason: String,
}

/// A requirement, or a selector discovering requirements that must be listed.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
pub struct Requirement {
    /// The project-wide id, assigned here rather than extracted from the source.
    pub id: Option<String>,
    /// Where to read the requirement.
    #[serde(flatten)]
    pub place: Place,
    /// Deliberately excluded text.
    #[serde(default)]
    pub except: Vec<Exception>,
}

/// Document text and the evidence that supports it.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    /// The name printed by checks and used when accepting a fact.
    pub name: String,
    /// The id of the requirement this fact supports.
    pub requirement: Option<String>,
    /// Additional Markdown sources, or the sole source of a fact without a requirement.
    pub source: Option<OneOrList<Place>>,
    /// Structured statements, if the fact participates in statement checks.
    pub statements: Option<OneOrList<String>>,
    /// The supporting code, tests, or models.
    pub evidence: Option<OneOrList<Place>>,
}

/// A rule requiring or forbidding statements when another statement matches.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// The name printed with a finding.
    pub name: String,
    /// Patterns that activate the rule.
    pub r#for: OneOrList<String>,
    /// A pattern that must match.
    pub require: Option<String>,
    /// A pattern that must not match.
    pub forbid: Option<String>,
}
