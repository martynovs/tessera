//! What a file of sections holds, written once. The types of everything read from YAML are these, and `schema.json` (the JSON Schema that
//! editors read through the `# yaml-language-server: $schema=` line) is generated from them: `tessera schema` writes it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::values::one_or_list;
use crate::{Constraint, Fact, LinkEntry, Mutant, Requirement, Rule};

/// What to read: files, optionally cut to an item, then a tree-sitter query (or, for prose, a regex), and how to name each value.
#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Side {
    /// Globs, relative to the project read.
    #[serde(deserialize_with = "one_or_list")]
    #[schemars(with = "crate::OneOrList<String>")]
    pub files: Vec<String>,
    /// Cut each file to the declaration of that name, or the Markdown section under that heading.
    pub item: Option<String>,
    /// Markdown: run the query on the inline grammar (code spans, emphasis, links).
    pub inline: Option<bool>,
    /// A tree-sitter query; its captures @name fill give as $name.
    pub query: Option<String>,
    /// With take: the capture whose text the regex reads.
    #[serde(rename = "in")]
    pub within: Option<String>,
    /// A regex with named groups: alone it reads the file; with query and in it reads one captured node.
    pub take: Option<String>,
    /// Prose only: a regex where the part to read starts.
    pub from: Option<String>,
    /// Prose only: a regex where it ends.
    pub to: Option<String>,
    /// A regex that splits the text into blocks.
    pub block: Option<String>,
    /// Keep only the blocks this regex matches.
    pub has: Option<String>,
    /// The value: $name, $NAME upper-cased, $dir and $stem of the file.
    pub give: String,
    /// Read underscores as dashes.
    pub dashes: Option<bool>,
}

/// One side, or several read together (a query is written for one grammar).
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Many {
    /// One side.
    One(Box<Side>),
    /// Several, read together.
    Several(Vec<Side>),
}

impl Many {
    /// The sides, one or several.
    #[must_use]
    pub fn sides(&self) -> &[Side] {
        match self {
            Self::One(side) => std::slice::from_ref(&**side),
            Self::Several(sides) => sides,
        }
    }
}

/// Lists that must agree: `same` (two or more sides), `within` or `count` (exactly two); or sides a person reads together: `reviewed`.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Check {
    /// Every side reads the same values.
    Same {
        /// The name of the check.
        name: String,
        /// The sides.
        same: Vec<Many>,
    },
    /// Every value of the first is in the second.
    Within {
        /// The name of the check.
        name: String,
        /// The two sides.
        within: (Many, Many),
    },
    /// A number the first states, and the list the second counts.
    Count {
        /// The name of the check.
        name: String,
        /// The two sides.
        count: (Many, Many),
    },
    /// What the sides read is read together by a person, who accepts it: the check is open until then, and again whenever a side reads
    /// something else than it did when it was accepted.
    Reviewed {
        /// The name of the check.
        name: String,
        /// The sides: what a document says, and what keeps it true.
        reviewed: Vec<Many>,
    },
}

impl Check {
    /// The sides a person reads together, when this is a `reviewed` check.
    #[must_use]
    pub fn reviewed(&self) -> Option<&[Many]> {
        match self {
            Self::Reviewed { reviewed, .. } => Some(reviewed),
            _ => None,
        }
    }

    /// The name of the check.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Same { name, .. } | Self::Within { name, .. } | Self::Count { name, .. } | Self::Reviewed { name, .. } => name,
        }
    }
}

/// A value of a property: text, a flag or a number.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Scalar {
    /// A flag.
    Flag(bool),
    /// A number.
    Number(i64),
    /// Text, with `$name` in it.
    Text(String),
}

/// An edge to another entity.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Link {
    /// The class it points at.
    pub to: String,
    /// The key of the entity it points at, with `$name` in it.
    pub key: String,
}

/// How to read an entity, either flat or in a `from` mapping.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum EntitySource {
    /// A selector on the entry itself.
    Flat(Box<Side>),
    /// A selector in a `from` mapping.
    Nested {
        /// The selector.
        from: Box<Side>,
    },
}

impl EntitySource {
    /// The side describing the entity.
    #[must_use]
    pub fn side(&self) -> &Side {
        match self {
            Self::Flat(side) | Self::Nested { from: side } => side,
        }
    }
}

/// What is read into the graph, then checked with the shapes.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
pub struct Entity {
    /// The class.
    pub entity: String,
    /// What to read; `give` is the entity's key: entries giving one class and key describe one thing.
    #[serde(flatten)]
    pub from: EntitySource,
    /// Property -> text with $name in it.
    pub set: Option<BTreeMap<String, Scalar>>,
    /// Properties whose text is a number word.
    pub number: Option<Vec<String>>,
    /// Edges to other entities: property -> the class and the key of the entity it points at. A shape follows them, through any number of
    /// steps with a SPARQL path such as `rx:dependsOn+`.
    pub links: Option<BTreeMap<String, Link>>,
}

/// An injected fault: one edit of a file that the shape must notice, or why no edit can.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Fault {
    /// An edit.
    Edit {
        /// The shape that must notice it.
        shape: String,
        /// The file edited, in the project.
        file: String,
        /// Where it is, exactly.
        find: String,
        /// What it becomes.
        replace: String,
    },
    /// No edit of the project can inject this fault.
    Exempt {
        /// The shape.
        shape: String,
        /// Why no edit of the project can inject the fault, and which test proves the shape instead.
        none: String,
    },
}

impl Fault {
    /// The shape the fault is for.
    #[must_use]
    pub fn shape(&self) -> &str {
        match self {
            Self::Edit { shape, .. } | Self::Exempt { shape, .. } => shape,
        }
    }
}

/// What a shape applies to.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum On {
    /// Every entity of a class.
    Class {
        /// The class.
        class: String,
    },
    /// Every entity that has a property.
    SubjectsOf {
        /// The property.
        #[serde(rename = "subjectsOf")]
        subjects_of: String,
    },
}

/// What a shape requires.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Must {
    /// A property it must have a value for.
    Has {
        /// The property.
        has: String,
        /// What is wrong when it has none.
        message: String,
    },
    /// A SPARQL query of the entities that break the rule.
    Select {
        /// A SPARQL SELECT of the entities that break the rule; `$this` is the focus entity and `rx:` prefixes the properties the entities set.
        select: String,
        /// What is wrong.
        message: String,
    },
}

/// A shape in a few words: what it applies to, and what each of those must satisfy.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    /// The shape's name; a rule is reported under it, and an injected fault names it.
    pub shape: String,
    /// What it applies to.
    pub on: On,
    /// What must hold.
    pub must: Vec<Must>,
}

/// What a capability's evidence and claims are about: its spec, and the handbook pages that explain it.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Capability {
    /// The spec.
    pub spec: String,
    /// The pages.
    pub pages: Vec<String>,
}

/// When evidence or a claim was last accepted: the commit it was read at, and a hash of what it points at.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Reviewed {
    /// The commit, as 40 hexadecimal digits.
    pub rev: String,
    /// The hash, as 12 hexadecimal digits.
    pub hash: String,
}

/// A reference: `path`, `path#item`, `path#Owner.member`, `path#::free_item`, or `path#item@@line` for a long item watched along the way to
/// one of its lines.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Ref {
    /// As a string.
    Plain(String),
    /// With what is watched.
    Watched {
        /// The reference.
        at: String,
        /// The line of a long item that the watch follows.
        shows: Option<String>,
        /// What is watched, written by `annotate`.
        watches: Option<String>,
    },
}

/// The evidence for one statement of a spec or a page.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    /// The statement it is evidence for: its id, as `evidence units` lists it.
    pub statement: String,
    /// An excerpt of the statement, written by `annotate`.
    pub says: Option<String>,
    /// Code that shows it.
    pub code: Option<Vec<Ref>>,
    /// Models that show it.
    pub model: Option<Vec<Ref>>,
    /// Tests that show it.
    pub test: Option<Vec<Ref>>,
    /// Why no code can show it.
    pub none: Option<String>,
    /// When it was accepted.
    pub reviewed: Option<Reviewed>,
}

/// One rule that several statements and several code points keep true together.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    /// The rule, as one sentence.
    pub claim: String,
    /// The statements it rests on, as `evidence units` lists them.
    pub book: Vec<String>,
    /// Code points.
    pub code: Option<Vec<String>>,
    /// Model points.
    pub model: Option<Vec<String>>,
    /// Test points.
    pub test: Option<Vec<String>>,
    /// Why it has no code, model or test.
    pub none: Option<String>,
}

/// A file of sections: any of these, whatever the file is called.
#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SectionsFile {
    /// One line: what this file is for.
    pub about: Option<String>,
    /// What a capability's evidence and claims are about.
    pub capability: Option<Capability>,
    /// Each statement of the spec and handbook pages of the capability, tied to the code, models and tests behind it.
    pub evidence: Option<Vec<Evidence>>,
    /// Each rule that several book points and several code points together keep true.
    pub claims: Option<Vec<Claim>>,
    /// Breaks that a test must notice: not read by these tools.
    pub proofs: Option<Vec<serde_json::Value>>,
    /// Requirements and selectors that discover unlisted requirements.
    pub requirements: Option<Vec<Requirement>>,
    /// Facts that can be reviewed and checked.
    pub facts: Option<Vec<Fact>>,
    /// Rules over the statements of facts.
    pub rules: Option<Vec<Rule>>,
    /// Lists that must agree.
    pub checks: Option<Vec<Check>>,
    /// What is read into the graph, then checked with the shapes.
    pub entities: Option<Vec<Entity>>,
    /// Relationships between declared entities.
    pub links: Option<Vec<LinkEntry>>,
    /// Conditions imposed on entities and relationships.
    pub constraints: Option<Vec<Constraint>>,
    /// Deliberate edits that checks must detect.
    pub mutants: Option<Vec<Mutant>>,
    /// Rules over the entities, written in a few words.
    pub shapes: Option<Vec<Shape>>,
    /// One injected fault per shape: the shape must report something it did not before.
    pub faults: Option<Vec<Fault>>,
}

/// The JSON Schema of a file of sections, as pretty-printed JSON.
///
/// # Errors
/// Never in practice: the schema is made of plain values.
pub fn json_schema() -> Result<String, serde_json::Error> {
    let schema = schemars::schema_for!(SectionsFile);
    Ok(format!("{}\n", serde_json::to_string_pretty(&schema)?))
}
