//! Claims: each a rule that several statements and several code points keep true together.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use tessera_corpus::{Revisions, Source};
use tessera_manifest::{Claim, Sections};
use tessera_tidy::split_lines;

use crate::config::{ConfigError, hash_of};
use crate::lock::{Accepted, Lock, fingerprint};
use crate::resolve::resolve;
use crate::units::units;

/// The capability and the claims of a directory, borrowed from its sections.
pub struct Setup<'a> {
    /// The spec the statements are in.
    pub spec: &'a str,
    /// The handbook pages the statements are in.
    pub pages: &'a [String],
    /// The claims.
    pub claims: &'a [Claim],
}

impl<'a> Setup<'a> {
    /// The setup of a directory's sections.
    ///
    /// # Errors
    /// When there is no capability, or several.
    pub fn of(sections: &'a Sections) -> Result<Self, ConfigError> {
        match (&sections.capability, sections.capabilities.len()) {
            (Some(capability), _) => Ok(Self {
                spec: &capability.spec,
                pages: &capability.pages,
                claims: &sections.claims,
            }),
            (None, 0) => Err(ConfigError::None("claims")),
            (None, _) => Err(ConfigError::Several),
        }
    }
}

/// The references of a claim: code, model and test points.
#[must_use]
pub fn claim_refs(claim: &Claim) -> Vec<&str> {
    [&claim.code, &claim.model, &claim.test]
        .into_iter()
        .flatten()
        .flatten()
        .map(String::as_str)
        .collect()
}

/// A hash of what a claim points at: its book points, its references, and its reason for having none.
#[must_use]
pub fn hash_of_claim(claim: &Claim) -> String {
    let parts: Vec<String> = claim
        .book
        .iter()
        .map(|id| format!("book:{id}"))
        .chain(claim_refs(claim).into_iter().map(str::to_owned))
        .collect();
    hash_of(&parts, claim.none.as_deref())
}

/// What a claim's points say.
#[derive(Debug, Default)]
pub struct Snapshot {
    /// Each book point, with its text.
    pub book: Vec<(String, String)>,
    /// Each reference, with the text behind it.
    pub refs: Vec<(String, String)>,
}

impl Snapshot {
    fn book_of(&self, id: &str) -> Option<&str> {
        self.book.iter().find(|(known, _)| known == id).map(|(_, text)| text.as_str())
    }

    fn ref_of(&self, reference: &str) -> Option<&str> {
        self.refs.iter().find(|(known, _)| known == reference).map(|(_, text)| text.as_str())
    }
}

/// What the claim's points say now; the errors are the points that cannot be found.
#[must_use]
pub fn snapshot(source: &dyn Source, setup: &Setup<'_>, claim: &Claim) -> (Snapshot, Vec<String>) {
    let texts: HashMap<String, String> = units(source, setup.spec, setup.pages).into_iter().map(|unit| (unit.id, unit.text)).collect();
    let mut now = Snapshot::default();
    let mut errors = Vec::new();
    for id in &claim.book {
        match texts.get(id) {
            Some(said) => now.book.push((id.clone(), said.clone())),
            None => errors.push(format!("no book point \"{id}\"")),
        }
    }
    for reference in claim_refs(claim) {
        match resolve(source, reference) {
            Ok(text) => now.refs.push((reference.to_owned(), text)),
            Err(error) => errors.push(error),
        }
    }
    (now, errors)
}

/// What kind of thing is wrong with a claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimKind {
    /// A statement in no claim.
    Untied,
    /// A book point that is not there.
    Gone,
    /// A claim that is incomplete or points at nothing.
    Broken,
    /// A claim never accepted, or edited after it was.
    Unreviewed,
    /// A point moved since the claim was accepted.
    Moved,
}

impl ClaimKind {
    /// The word the reviewer reads.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Untied => "untied",
            Self::Gone => "gone",
            Self::Broken => "broken",
            Self::Unreviewed => "unreviewed",
            Self::Moved => "moved",
        }
    }
}

/// One thing wrong with a claim.
#[derive(Clone, Debug)]
pub struct ClaimFinding {
    /// What kind.
    pub kind: ClaimKind,
    /// The claim.
    pub claim: String,
    /// What is wrong.
    pub why: String,
}

/// What is wrong with the claims of a setup.
#[must_use]
pub fn check(source: &dyn Source, setup: &Setup<'_>, lock: &Lock) -> Vec<ClaimFinding> {
    let mut findings = Vec::new();
    let all = units(source, setup.spec, setup.pages);
    let claimed: HashSet<&str> = setup.claims.iter().flat_map(|claim| claim.book.iter().map(String::as_str)).collect();
    for unit in &all {
        if !claimed.contains(unit.id.as_str()) {
            findings.push(ClaimFinding {
                kind: ClaimKind::Untied,
                claim: unit.id.clone(),
                why: "in no claim".to_owned(),
            });
        }
    }
    for claim in setup.claims {
        let mut say = |kind: ClaimKind, why: &str| {
            findings.push(ClaimFinding {
                kind,
                claim: claim.claim.clone(),
                why: why.to_owned(),
            });
        };
        let refs = claim_refs(claim);
        if claim.book.is_empty() {
            say(ClaimKind::Broken, "no book point");
        }
        if refs.is_empty() && claim.none.as_deref().is_none_or(|none| none.trim().is_empty()) {
            say(ClaimKind::Broken, "no code, model or test, and no reason");
        }
        if !refs.is_empty() && claim.none.is_some() {
            say(ClaimKind::Broken, "has references and says it has none");
        }
        let (now, errors) = snapshot(source, setup, claim);
        for error in &errors {
            say(
                if error.starts_with("no book point") {
                    ClaimKind::Gone
                } else {
                    ClaimKind::Broken
                },
                error,
            );
        }
        let Some(accepted) = lock.accepted.get(&claim.claim) else {
            say(ClaimKind::Unreviewed, "never accepted");
            continue;
        };
        if accepted.identity != hash_of_claim(claim) {
            say(ClaimKind::Unreviewed, "its book points, references or reason were edited after it was accepted");
            continue;
        }
        for id in &claim.book {
            if let Some(text) = now.book_of(id)
                && !accepted.keeps(&format!("book:{id}"), text)
            {
                say(ClaimKind::Moved, &format!("book: {id}"));
            }
        }
        for reference in refs {
            if let Some(text) = now.ref_of(reference)
                && !accepted.keeps(reference, text)
            {
                say(ClaimKind::Moved, reference.split("@@").next().unwrap_or(reference));
            }
        }
    }
    findings
}

/// Accepts the named claims as they are now: what to write into the lock, and the claims refused because a point cannot be found. `rev` is the
/// commit the text was read at, when there is one: what a later review reads the old text from.
#[must_use]
pub fn stamp(source: &dyn Source, setup: &Setup<'_>, names: &[String], rev: Option<&str>) -> (HashMap<String, Accepted>, Vec<String>) {
    let mut accepted = HashMap::new();
    let mut refused = Vec::new();
    for name in names {
        let Some(claim) = setup.claims.iter().find(|claim| claim.claim == *name) else {
            refused.push(name.clone());
            continue;
        };
        let (now, errors) = snapshot(source, setup, claim);
        if !errors.is_empty() {
            refused.push(name.clone());
            continue;
        }
        let points = now
            .book
            .iter()
            .map(|(id, text)| (format!("book:{id}"), fingerprint(text)))
            .chain(now.refs.iter().map(|(reference, text)| (reference.clone(), fingerprint(text))))
            .collect();
        accepted.insert(
            name.clone(),
            Accepted {
                identity: hash_of_claim(claim),
                rev: rev.map(str::to_owned),
                points,
            },
        );
    }
    (accepted, refused)
}

/// What a reviewer reads: the sentence, then only what moved, as old and new lines. The old lines come from the commit the claim was accepted
/// at; without one (or without a repository) a moved point is named, and its old text is said to be unavailable.
#[must_use]
pub fn review(source: &dyn Source, revisions: Option<&dyn Revisions>, setup: &Setup<'_>, claim: &Claim, lock: &Lock) -> String {
    let (now, _) = snapshot(source, setup, claim);
    let accepted = lock.accepted.get(&claim.claim).filter(|accepted| accepted.identity == hash_of_claim(claim));
    let was = accepted
        .and_then(|accepted| accepted.rev.as_deref())
        .zip(revisions)
        .map(|(rev, revisions)| snapshot(&*revisions.at(rev), setup, claim).0);
    let mut out = format!("## {}", claim.claim);
    let diff = |out: &mut String, label: &str, before: &str, after: &str| {
        let old: HashSet<&str> = split_lines(before).into_iter().collect();
        let fresh: HashSet<&str> = split_lines(after).into_iter().collect();
        write!(out, "\n-- {label}").expect("writing to a String cannot fail");
        for line in split_lines(before).into_iter().filter(|line| !fresh.contains(line)) {
            write!(out, "\n   - {line}").expect("writing to a String cannot fail");
        }
        for line in split_lines(after).into_iter().filter(|line| !old.contains(line)) {
            write!(out, "\n   + {line}").expect("writing to a String cannot fail");
        }
    };
    // the book points stay in view whole: they are what the code has to satisfy
    for (id, body) in &now.book {
        let shown: String = body.chars().take(400).collect();
        write!(out, "\nbook: {id}\n   {shown}{}", if body.chars().count() > 400 { " …" } else { "" }).expect("writing to a String cannot fail");
    }
    let Some(accepted) = accepted else {
        return out;
    };
    let mut show = |key: String, label: &str, text: &str, before: Option<&str>| {
        if accepted.keeps(&key, text) {
            return;
        }
        // the commit may not hold what was accepted (a file edited on disk, then accepted): its text is shown only when it is that text
        match before.filter(|before| accepted.keeps(&key, before)) {
            Some(before) => diff(&mut out, label, before, text),
            None => write!(out, "\n-- {label}\n   moved since it was accepted; its old text is not available").expect("writing to a String cannot fail"),
        }
    };
    for (id, text) in &now.book {
        show(format!("book:{id}"), &format!("book: {id}"), text, was.as_ref().and_then(|was| was.book_of(id)));
    }
    for (reference, text) in &now.refs {
        show(reference.clone(), reference, text, was.as_ref().and_then(|was| was.ref_of(reference)));
    }
    out
}

/// Between two versions of the sources: per claim, which book points and which references moved.
#[must_use]
pub fn moved(before: &dyn Source, after: &dyn Source, setup: &Setup<'_>) -> Vec<(String, Vec<String>, Vec<String>)> {
    setup
        .claims
        .iter()
        .filter_map(|claim| {
            let (a, _) = snapshot(before, setup, claim);
            let (b, _) = snapshot(after, setup, claim);
            let book: Vec<String> = claim.book.iter().filter(|id| a.book_of(id) != b.book_of(id)).cloned().collect();
            let refs: Vec<String> = claim_refs(claim)
                .into_iter()
                .filter(|reference| a.ref_of(reference) != b.ref_of(reference))
                .map(str::to_owned)
                .collect();
            (!book.is_empty() || !refs.is_empty()).then(|| (claim.claim.clone(), book, refs))
        })
        .collect()
}
