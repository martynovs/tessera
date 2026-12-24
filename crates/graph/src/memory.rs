use std::collections::BTreeMap;

use serde_json::value::{RawValue, to_raw_value};
use sha1::{Digest, Sha1};
use tessera_manifest::Side;

use crate::GraphError;
use crate::terms::hex_digit;
use crate::values::Item;

/// Where what a run read from files is kept for the next run, under names of its own making. The place is the caller's: a directory, say.
pub trait Memory {
    /// What was kept under the name.
    fn recall(&self, name: &str) -> Option<Vec<u8>>;
    /// Keeps bytes under the name, replacing what was there. A place that cannot keep them loses a speed-up and nothing else.
    fn keep(&self, name: &str, bytes: &[u8]);
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(hex_digit(byte >> 4));
        text.push(hex_digit(byte & 15));
    }
    text
}

/// Names a side as it is written: what it reads from a file depends on the file's text, its path and this, and on nothing else.
#[must_use]
pub fn key_of(side: &Side) -> String {
    hex(&Sha1::digest(format!("{side:?}").as_bytes()))
}

/// What the sides read from one file, as the memory held it and as this run adds to it. The file is named by the hash of its text.
pub struct Reading<'a> {
    memory: Option<(&'a dyn Memory, String)>,
    known: BTreeMap<String, Box<RawValue>>,
    changed: bool,
}

impl<'a> Reading<'a> {
    /// What is known of a file's text. Without a memory, nothing is, and nothing is hashed.
    #[must_use]
    pub fn of(memory: Option<&'a dyn Memory>, text: &str) -> Self {
        let memory = memory.map(|memory| (memory, hex(&Sha1::digest(text.as_bytes()))));
        let known = memory
            .as_ref()
            .and_then(|(memory, name)| memory.recall(name))
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self { memory, known, changed: false }
    }

    /// What the side, named by its key, reads from the file at the path: as it was kept, or else as `read` finds it.
    ///
    /// # Errors
    /// When `read` fails: a failure is not kept.
    pub fn items(&mut self, path: &str, key: &str, read: impl FnOnce() -> Result<Vec<Item>, GraphError>) -> Result<Vec<Item>, GraphError> {
        if self.memory.is_none() {
            return read();
        }
        let name = format!("{key}@{path}");
        if let Some(items) = self.known.get(&name).and_then(|kept| serde_json::from_str(kept.get()).ok()) {
            return Ok(items);
        }
        let items = read()?;
        if let Ok(kept) = to_raw_value(&items) {
            self.known.insert(name, kept);
            self.changed = true;
        }
        Ok(items)
    }

    /// Hands what is new to the memory.
    pub fn keep(self) {
        if let (Some((memory, name)), true) = (self.memory, self.changed)
            && let Ok(bytes) = serde_json::to_vec(&self.known)
        {
            memory.keep(&name, &bytes);
        }
    }
}
