//! What a review has accepted, as the lock file keeps it: for each accepted check, a fingerprint of the check as it was written and of what each
//! of its sides read. The lock is machine-written and committed with the project; the rules themselves stay as people wrote them.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

/// Why a lock file could not be read.
#[derive(Debug, thiserror::Error)]
pub enum LockError {
    /// The text is not a lock.
    #[error("not a review lock: {0}")]
    Invalid(serde_json::Error),
    /// The lock was written by a version of the tool that this one does not understand.
    #[error("the review lock is of version {0}, and this tool reads version {VERSION}")]
    Version(u32),
}

/// The version of the lock this tool writes and reads.
pub const VERSION: u32 = 1;

/// What was accepted of one claim, one statement of evidence or one reviewed check.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Accepted {
    /// What was accepted as it was written: an edit after the acceptance shows as a different identity.
    pub identity: String,
    /// The commit the project was on when it was accepted, where it was in a git repository: where the old text of a point can be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev: Option<String>,
    /// The fingerprint of the text of each point: `book:<statement>` for a book point, the reference for a code, model or test point, and the
    /// place of a side and the files it names for a side of a reviewed check.
    #[serde(alias = "sides")]
    pub points: BTreeMap<String, String>,
}

/// Everything that was accepted, by name: a rule can move to another file and stay accepted.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Lock {
    /// The version of the lock.
    pub version: u32,
    /// What was accepted, by name.
    pub accepted: BTreeMap<String, Accepted>,
    /// The revision recorded by the latest full acceptance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_accepted_rev: Option<String>,
    /// Accepted requirement texts and their evidence counts, by id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub requirements: BTreeMap<String, AcceptedRequirement>,
    /// Accepted fact fingerprints, by fact name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub facts: BTreeMap<String, AcceptedFact>,
}

/// The baseline of a requirement, including its exact text for a diff.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct AcceptedRequirement {
    /// The last revision at which different requirement text was accepted.
    pub rev: String,
    /// The exact selected text.
    pub text: String,
    /// The number of facts naming this requirement at acceptance.
    pub facts: usize,
}

/// The baseline of a fact. Its cited code is kept in Git, not here.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct AcceptedFact {
    /// The last revision at which different content was accepted.
    pub rev: String,
    /// The fingerprint of the fact declaration.
    pub identity: String,
    /// The YAML file that held the declaration at that revision.
    pub origin: String,
    /// Fingerprints by selector and file.
    pub places: BTreeMap<String, String>,
}

impl Default for Lock {
    fn default() -> Self {
        Self {
            version: VERSION,
            accepted: BTreeMap::new(),
            latest_accepted_rev: None,
            requirements: BTreeMap::new(),
            facts: BTreeMap::new(),
        }
    }
}

impl Lock {
    /// A lock from its text; no text at all is a lock that has accepted nothing.
    ///
    /// # Errors
    /// When the text is not a lock, or is of another version.
    pub fn parse(text: &str) -> Result<Self, LockError> {
        if text.trim().is_empty() {
            return Ok(Self::default());
        }
        let lock: Self = serde_json::from_str(text).map_err(LockError::Invalid)?;
        if lock.version == VERSION {
            Ok(lock)
        } else {
            Err(LockError::Version(lock.version))
        }
    }

    /// The text of the lock: sorted, one line to a point, so that a diff of it shows what was accepted.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).unwrap_or_default();
        text.push('\n');
        text
    }
}

/// A fingerprint of lines of text, as if joined by newlines: the first 12 hexadecimal digits of their SHA-1.
#[must_use]
pub fn fingerprint_of<'a>(lines: impl IntoIterator<Item = &'a str>) -> String {
    let mut hasher = Sha1::new();
    for (index, line) in lines.into_iter().enumerate() {
        if index > 0 {
            hasher.update(b"\n");
        }
        hasher.update(line.as_bytes());
    }
    short_hash(hasher)
}

/// The prefix distinguishes a match-aware fingerprint from a previous newline-joined fingerprint.
pub(crate) const MATCH_FINGERPRINT: &str = "matches:";

pub(crate) fn fingerprint_matches(matches: &[&str]) -> String {
    let mut hasher = Sha1::new();
    for text in matches {
        let length = u64::try_from(text.len()).expect("a string length fits in u64");
        hasher.update(length.to_be_bytes());
        hasher.update(text.as_bytes());
    }
    format!("{MATCH_FINGERPRINT}{}", short_hash(hasher))
}

fn short_hash(hasher: Sha1) -> String {
    hasher.finalize().iter().take(6).fold(String::with_capacity(12), |mut hex, byte| {
        write!(hex, "{byte:02x}").expect("writing to a String cannot fail");
        hex
    })
}

impl Accepted {
    /// Whether the point still says what it said when it was accepted.
    #[must_use]
    pub fn keeps(&self, point: &str, text: &str) -> bool {
        self.points.get(point).is_some_and(|accepted| *accepted == fingerprint(text))
    }
}

/// A fingerprint of a text: the first 12 hexadecimal digits of its SHA-1.
#[must_use]
pub fn fingerprint(text: &str) -> String {
    fingerprint_of([text])
}
