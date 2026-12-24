use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Write as _;

use sha1::{Digest, Sha1};
use tessera_manifest::{Evidence, Ref, Sections};

/// The kinds of reference evidence has.
pub const KINDS: [&str; 3] = ["code", "model", "test"];

/// Why the evidence or the claims of a directory cannot be read.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// Several directories declare a capability, and none was named.
    #[error("several capabilities here: name the directory of one")]
    Several,
    /// No capability is declared.
    #[error("no `capability:` section: it names the spec and the handbook pages the {0} are about")]
    None(&'static str),
}

/// The capability and the evidence of a directory, borrowed from its sections.
pub struct Config<'a> {
    /// The spec the statements are in.
    pub spec: &'a str,
    /// The handbook pages the statements are in.
    pub pages: &'a [String],
    /// The evidence, in the order of the files.
    pub evidence: &'a [Evidence],
    index: HashMap<&'a str, usize>,
}

impl<'a> Config<'a> {
    /// The config of a directory's sections.
    ///
    /// # Errors
    /// When there is no capability, or several.
    pub fn of(sections: &'a Sections, what: &'static str) -> Result<Self, ConfigError> {
        let capability = match (&sections.capability, sections.capabilities.len()) {
            (Some(capability), _) => capability,
            (None, 0) => return Err(ConfigError::None(what)),
            (None, _) => return Err(ConfigError::Several),
        };
        let index = sections
            .evidence
            .iter()
            .enumerate()
            .map(|(at, evidence)| (evidence.statement.as_str(), at))
            .collect();
        Ok(Self {
            spec: &capability.spec,
            pages: &capability.pages,
            evidence: &sections.evidence,
            index,
        })
    }

    /// The evidence for a statement.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&'a Evidence> {
        self.index.get(id).and_then(|&at| self.evidence.get(at))
    }
}

/// A reference as a key: `path#item`, with `@@line` when the watch follows a line.
#[must_use]
pub fn ref_key(reference: &Ref) -> Cow<'_, str> {
    match reference {
        Ref::Plain(text) => Cow::Borrowed(text),
        Ref::Watched { at, shows: Some(shows), .. } if !shows.is_empty() => Cow::Owned(format!("{at}@@{shows}")),
        Ref::Watched { at, .. } => Cow::Borrowed(at),
    }
}

/// The references of evidence, of every kind.
#[must_use]
pub fn refs_of(evidence: &Evidence) -> Vec<Cow<'_, str>> {
    [&evidence.code, &evidence.model, &evidence.test]
        .into_iter()
        .flatten()
        .flatten()
        .map(ref_key)
        .collect()
}

/// A reference as its location and the line it shows, if it names one.
#[must_use]
pub fn split_ref(reference: &Ref) -> (&str, Option<&str>, Option<&str>) {
    match reference {
        Ref::Plain(text) => match text.split_once("@@") {
            Some((at, shows)) => (at, Some(shows), None),
            None => (text, None, None),
        },
        Ref::Watched { at, shows, watches } => (at, shows.as_deref(), watches.as_deref()),
    }
}

/// A hash of what evidence points at: editing the evidence after it was reviewed is seen as such. The first 12 hexadecimal digits of a SHA-1.
#[must_use]
pub fn hash_of<S: AsRef<str>>(parts: &[S], none: Option<&str>) -> String {
    let mut hasher = Sha1::new();
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            hasher.update(b"\n");
        }
        hasher.update(part.as_ref().as_bytes());
    }
    hasher.update(b"\0");
    hasher.update(none.unwrap_or_default().as_bytes());
    let digest = hasher.finalize();
    digest.iter().take(6).fold(String::with_capacity(12), |mut hex, byte| {
        write!(hex, "{byte:02x}").expect("writing to a String cannot fail");
        hex
    })
}
