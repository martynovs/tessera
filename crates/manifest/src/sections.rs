//! Every YAML file of a rulebook is read the same way: a mapping whose top-level keys say what each part is, never the file's name. A directory
//! is all its files together (one `capability` to a directory). This reads text; finding the files is the caller's.

use std::collections::HashMap;
use std::path::Path;

use crate::schema::{Capability, Check, Claim, Entity, Evidence, Fault, SectionsFile, Shape};
use crate::{Constraint, Fact, LinkEntry, Mutant, Requirement, Rule};

/// Why a file or a directory of sections could not be read.
#[derive(Debug, thiserror::Error)]
pub enum YamlError {
    /// The file is not a mapping of sections.
    #[error("{0}: a file of sections is a mapping")]
    NotMapping(String),
    /// The file does not follow the schema.
    #[error("{file}: does not follow the schema: {source}")]
    Schema {
        /// The file.
        file: String,
        /// What is wrong, and where.
        source: serde_yaml_ng::Error,
    },
    /// Two files declare the same thing.
    #[error("{file}: {what} \"{name}\" is already declared")]
    Duplicate {
        /// The file that declares it again.
        file: String,
        /// What is declared.
        what: &'static str,
        /// Its name.
        name: String,
    },
    /// A directory declares its capability twice.
    #[error("{file}: the capability of {dir} is already declared")]
    CapabilityTwice {
        /// The second file.
        file: String,
        /// The directory.
        dir: String,
    },
}

/// Every section of a file or of a directory of files, and where each came from.
#[derive(Debug, Default)]
pub struct Sections {
    /// The one line each file says about itself.
    pub about: Vec<String>,
    /// The capability, when exactly one directory declares one.
    pub capability: Option<Capability>,
    /// Each directory that declares a capability, with it.
    pub capabilities: Vec<(String, Capability)>,
    /// The evidence of all the files.
    pub evidence: Vec<Evidence>,
    /// The claims of all the files.
    pub claims: Vec<Claim>,
    /// The requirements and discovery selectors, with the file each comes from.
    pub requirements: Vec<Located<Requirement>>,
    /// The facts, with the file each comes from.
    pub facts: Vec<Located<Fact>>,
    /// Rules over statements, with the file each comes from.
    pub rules: Vec<Located<Rule>>,
    /// The checks of all the files.
    pub checks: Vec<Check>,
    /// The entities of all the files.
    pub entities: Vec<Entity>,
    /// Links of all the files.
    pub links: Vec<Located<LinkEntry>>,
    /// Constraints of all the files.
    pub constraints: Vec<Located<Constraint>>,
    /// Mutants of all the files.
    pub mutants: Vec<Located<Mutant>>,
    /// The shapes of all the files.
    pub shapes: Vec<Shape>,
    /// The injected faults of all the files.
    pub faults: Vec<Fault>,
    /// The files read.
    pub files: Vec<String>,
    /// For each statement with evidence, the file that has it.
    pub evidence_origin: HashMap<String, String>,
    /// For each claim, the file that has it.
    pub claims_origin: HashMap<String, String>,
}

/// An entry and the YAML file that declares it.
#[derive(Debug)]
pub struct Located<T> {
    /// The path of the YAML file.
    pub file: String,
    /// The parsed entry.
    pub entry: T,
}

impl Sections {
    /// Adds one file's text; `file` names it in an error.
    ///
    /// # Errors
    /// When the text is not a mapping of sections, does not follow the schema, or declares something another file declared.
    pub fn add(&mut self, text: &str, file: &str) -> Result<(), YamlError> {
        let value: serde_yaml_ng::Value = serde_yaml_ng::from_str(text).map_err(|source| YamlError::Schema { file: file.to_owned(), source })?;
        match value {
            serde_yaml_ng::Value::Null => return Ok(()),
            serde_yaml_ng::Value::Mapping(_) => {}
            _ => return Err(YamlError::NotMapping(file.to_owned())),
        }
        let parsed: SectionsFile = serde_yaml_ng::from_value(value).map_err(|source| YamlError::Schema { file: file.to_owned(), source })?;
        self.files.push(file.to_owned());
        if let Some(about) = parsed.about.filter(|about| !about.is_empty()) {
            self.about.push(about);
        }
        if let Some(capability) = parsed.capability {
            let dir = Path::new(file)
                .parent()
                .map_or_else(String::new, |parent| parent.to_string_lossy().into_owned());
            if self.capabilities.iter().any(|(known, _)| *known == dir) {
                return Err(YamlError::CapabilityTwice { file: file.to_owned(), dir });
            }
            self.capabilities.push((dir, capability));
            self.capability = match self.capabilities.as_slice() {
                [(_, only)] => Some(only.clone()),
                _ => None,
            };
        }
        for evidence in parsed.evidence.unwrap_or_default() {
            declare(
                &self.evidence,
                |known| known.statement.as_str(),
                &evidence.statement,
                file,
                "evidence for the statement",
            )?;
            self.evidence_origin.insert(evidence.statement.clone(), file.to_owned());
            self.evidence.push(evidence);
        }
        for claim in parsed.claims.unwrap_or_default() {
            declare(&self.claims, |known| known.claim.as_str(), &claim.claim, file, "a claim named")?;
            self.claims_origin.insert(claim.claim.clone(), file.to_owned());
            self.claims.push(claim);
        }
        for entry in parsed.requirements.unwrap_or_default() {
            if let Some(id) = &entry.id {
                declare(
                    &self.requirements,
                    |known| known.entry.id.as_deref().unwrap_or_default(),
                    id,
                    file,
                    "a requirement with id",
                )?;
            }
            self.requirements.push(Located { file: file.to_owned(), entry });
        }
        for entry in parsed.facts.unwrap_or_default() {
            declare(&self.facts, |known| &known.entry.name, &entry.name, file, "a fact named")?;
            self.facts.push(Located { file: file.to_owned(), entry });
        }
        for entry in parsed.rules.unwrap_or_default() {
            declare(&self.rules, |known| &known.entry.name, &entry.name, file, "a rule named")?;
            self.rules.push(Located { file: file.to_owned(), entry });
        }
        for check in parsed.checks.unwrap_or_default() {
            declare(&self.checks, Check::name, check.name(), file, "a check named")?;
            self.checks.push(check);
        }
        for shape in parsed.shapes.unwrap_or_default() {
            declare(&self.shapes, |known| known.shape.as_str(), &shape.shape, file, "a shape named")?;
            self.shapes.push(shape);
        }
        for entry in parsed.constraints.unwrap_or_default() {
            declare(&self.constraints, |known| &known.entry.name, &entry.name, file, "a constraint named")?;
            self.constraints.push(Located { file: file.to_owned(), entry });
        }
        self.links.extend(
            parsed
                .links
                .unwrap_or_default()
                .into_iter()
                .map(|entry| Located { file: file.to_owned(), entry }),
        );
        self.mutants.extend(
            parsed
                .mutants
                .unwrap_or_default()
                .into_iter()
                .map(|entry| Located { file: file.to_owned(), entry }),
        );
        self.entities.extend(parsed.entities.unwrap_or_default());
        self.faults.extend(parsed.faults.unwrap_or_default());
        Ok(())
    }
}

fn declare<T>(known: &[T], name: impl Fn(&T) -> &str, wanted: &str, file: &str, what: &'static str) -> Result<(), YamlError> {
    if known.iter().any(|item| name(item) == wanted) {
        return Err(YamlError::Duplicate {
            file: file.to_owned(),
            what,
            name: wanted.to_owned(),
        });
    }
    Ok(())
}
