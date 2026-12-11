use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use tessera_corpus::{Source, SourceError, matching};
use tessera_graph::Memory;

use super::{GitRevision, git};

/// The paths and blob identities of a commit. File contents are fetched only on demand; the disposable cache can reuse unchanged blobs.
pub(crate) struct Committed<'a> {
    reader: GitRevision,
    files: BTreeMap<String, String>,
    paths: Vec<String>,
    memory: Option<&'a dyn Memory>,
}

impl<'a> Committed<'a> {
    pub(crate) fn open(root: &Path, rev: &str, memory: Option<&'a dyn Memory>) -> Result<Self> {
        let listing = git(root, &["ls-tree", "-r", "-z", "--full-tree", rev])?;
        let files = String::from_utf8_lossy(&listing).split('\0').filter_map(record).collect::<BTreeMap<_, _>>();
        let paths = files.keys().cloned().collect();
        Ok(Self {
            reader: GitRevision::new(root, rev),
            files,
            paths,
            memory,
        })
    }
}

fn record(line: &str) -> Option<(String, String)> {
    let (meta, path) = line.split_once('\t')?;
    let (kind, blob) = meta.split_once(" blob ")?;
    kind.starts_with("100").then(|| (path.to_owned(), blob.to_owned()))
}

impl Source for Committed<'_> {
    fn read(&self, path: &str) -> Option<Cow<'_, str>> {
        let blob = self.files.get(path)?;
        let Some(memory) = self.memory else { return self.reader.blob(blob) };
        let key = format!("blob-{blob}");
        if let Some(text) = memory.recall(&key).and_then(|bytes| serde_json::from_slice::<String>(&bytes).ok()) {
            return Some(Cow::Owned(text));
        }
        let text = self.reader.blob(blob)?;
        if let Ok(bytes) = serde_json::to_vec(text.as_ref()) {
            memory.keep(&key, &bytes);
        }
        Some(text)
    }

    fn files(&self, globs: &[String]) -> Result<Vec<(String, Cow<'_, str>)>, SourceError> {
        Ok(matching(&self.paths, globs)?
            .into_iter()
            .filter_map(|path| self.read(&path).map(|text| (path, text)))
            .collect())
    }
}
