//! A project as it is on disk: the list of its files, and the files themselves as they are asked for.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use tessera_corpus::{Source, SourceError};

use super::git::git;

/// The files of a project, relative to `root` and sorted. In a git repository they are the tracked files and the untracked ones that are not
/// ignored, as `git ls-files` says; elsewhere every file below `root` but those under `.git`.
///
/// # Errors
/// When a directory cannot be read.
pub fn listed(root: &Path) -> io::Result<Vec<String>> {
    if let Ok(out) = git(root, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"]) {
        let mut paths: Vec<String> = out
            .split(|byte| *byte == 0)
            .filter(|name| !name.is_empty())
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .filter(|path| root.join(path).is_file())
            .collect();
        paths.sort();
        paths.dedup();
        return Ok(paths);
    }
    let mut paths = Vec::new();
    walk(root, root, &mut paths)?;
    paths.sort();
    Ok(paths)
}

fn walk(root: &Path, directory: &Path, paths: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_name() == ".git" {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            walk(root, &entry.path(), paths)?;
        } else if kind.is_file()
            && let Ok(relative) = entry.path().strip_prefix(root)
        {
            paths.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

/// The files of a project on disk, read as they are asked for. Another commit of it is read from git.
pub struct Worktree {
    root: PathBuf,
    kept: RefCell<HashMap<String, Option<String>>>,
}

impl Worktree {
    /// The project in the directory `root`.
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            kept: RefCell::new(HashMap::new()),
        }
    }

    /// A path that stays inside the project: relative, with no `..`.
    fn inside(&self, path: &str) -> Option<PathBuf> {
        Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
            .then(|| self.root.join(path))
    }
}

impl Source for Worktree {
    fn read(&self, path: &str) -> Option<Cow<'_, str>> {
        if let Some(known) = self.kept.borrow().get(path) {
            return known.clone().map(Cow::Owned);
        }
        let text = self.inside(path).and_then(|file| fs::read_to_string(file).ok());
        self.kept.borrow_mut().insert(path.to_owned(), text.clone());
        text.map(Cow::Owned)
    }

    fn files(&self, _globs: &[String]) -> Result<Vec<(String, Cow<'_, str>)>, SourceError> {
        Ok(Vec::new())
    }
}
