//! A project at a commit, read straight from its git repository: no checkout and no copy on disk. `git archive` gives the files of a commit in one
//! go and they stay in the archive's own bytes.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;

use tar::Archive;
use tessera_corpus::{Source, SourceError, matching};

use super::git::{GitError, git};
use super::worktree::listed;

/// A project at a commit.
pub struct Project {
    archive: Vec<u8>,
    ranges: HashMap<String, (usize, usize)>,
    paths: Vec<String>,
    listed: RefCell<HashMap<String, Vec<String>>>,
}

impl Project {
    /// Opens `repository` at `revision` (a hash, a branch or a tag).
    ///
    /// # Errors
    /// When the revision does not exist or its files cannot be read.
    pub fn open(repository: &Path, revision: &str) -> Result<Self, GitError> {
        let rev = String::from_utf8_lossy(&git(repository, &["rev-parse", "--verify", &format!("{revision}^{{commit}}")])?)
            .trim()
            .to_owned();
        let archive = git(repository, &["archive", "--format=tar", &rev])?;
        let fail = |error| GitError::Archive(repository.display().to_string(), error);
        let mut ranges = HashMap::new();
        {
            let mut reader = Archive::new(Cursor::new(archive.as_slice()));
            for entry in reader.entries().map_err(fail)? {
                let entry = entry.map_err(fail)?;
                if !entry.header().entry_type().is_file() {
                    continue;
                }
                let path = entry.path().map_err(fail)?.to_string_lossy().into_owned();
                let start = usize::try_from(entry.raw_file_position()).unwrap_or(usize::MAX);
                let length = usize::try_from(entry.size()).unwrap_or(0);
                ranges.insert(path, (start, length));
            }
        }
        let mut paths: Vec<String> = ranges.keys().cloned().collect();
        paths.sort();
        Ok(Self {
            archive,
            ranges,
            paths,
            listed: RefCell::new(HashMap::new()),
        })
    }

    /// The project in the directory `root` as it is on disk, uncommitted changes included: its files are read once into one buffer, as an archive
    /// of a commit is.
    ///
    /// # Errors
    /// When the files cannot be listed.
    pub fn from_dir(root: &Path) -> std::io::Result<Self> {
        let mut archive = Vec::new();
        let mut ranges = HashMap::new();
        for path in listed(root)? {
            if let Ok(bytes) = std::fs::read(root.join(&path)) {
                ranges.insert(path, (archive.len(), bytes.len()));
                archive.extend_from_slice(&bytes);
            }
        }
        let mut paths: Vec<String> = ranges.keys().cloned().collect();
        paths.sort();
        Ok(Self {
            archive,
            ranges,
            paths,
            listed: RefCell::new(HashMap::new()),
        })
    }

    fn text(&self, path: &str) -> Option<&str> {
        let &(start, length) = self.ranges.get(path)?;
        std::str::from_utf8(self.archive.get(start..start.checked_add(length)?)?).ok()
    }
}

impl Source for Project {
    fn read(&self, path: &str) -> Option<Cow<'_, str>> {
        self.text(path).map(Cow::Borrowed)
    }

    fn files(&self, globs: &[String]) -> Result<Vec<(String, Cow<'_, str>)>, SourceError> {
        let key = globs.join("\0");
        let known = self.listed.borrow().get(&key).cloned();
        let paths = if let Some(paths) = known {
            paths
        } else {
            let paths = matching(&self.paths, globs)?;
            self.listed.borrow_mut().insert(key, paths.clone());
            paths
        };
        Ok(paths
            .into_iter()
            .filter_map(|path| self.text(&path).map(|text| (path, Cow::Borrowed(text))))
            .collect())
    }
}
