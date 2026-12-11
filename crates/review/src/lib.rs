//! What a person is asked to read when what a statement rests on moves: the evidence for each statement, the claims several statements and
//! several code points keep true, the checks a person reads together, and what is wrong with them. No input or output here: the project is a
//! `Source`, and other commits are `Revisions`.

mod acceptance;
mod claims;
mod config;
mod excerpt;
mod fact_check;
mod facts;
mod findings;
mod lock;
mod requirements;
mod resolve;
mod reviewed;
mod snapshot;
mod statements;
mod units;
mod write;

pub use acceptance::{Change, accept_fact, accept_requirement, has_legacy_matches, restore_fact_matches, review_changes};
pub use claims::{
    ClaimFinding, ClaimKind, Setup, Snapshot, check as check_claims, claim_refs, hash_of_claim, moved as moved_claims, review as review_claim, snapshot,
    stamp as stamp_claims,
};
pub use config::{Config, ConfigError, KINDS, hash_of, ref_key, refs_of, split_ref};
pub use excerpt::excerpt;
pub use fact_check::{FactPlace, Facts, ReadFact, read_fact_places, read_facts};
pub use facts::StatementFacts;
pub use findings::{Finding, Kind, check as check_evidence};
pub use lock::{Accepted, AcceptedFact, Lock, LockError, VERSION as LOCK_VERSION, fingerprint, fingerprint_of};
pub use requirements::{Problem, RequirementText, Requirements, read_requirements};
pub use resolve::{resolve, watches};
pub use reviewed::{accept as accept_check, findings as review_findings, identity, moved_between, show as show_review};
pub use snapshot::{Entry, Moved, accepted, current, moved};
pub use units::{Unit, page_units, spec_units, units};
pub use write::{annotate, patch_reviewed, stamp};
