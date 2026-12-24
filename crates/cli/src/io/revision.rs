//! The files of one commit, read from git through one long-lived `git cat-file --batch` process: a file costs a line written and a blob read,
//! not a process started.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use tessera_corpus::{Source, SourceError};

/// A running `git cat-file --batch`.
struct Blobs {
    child: Child,
    requests: ChildStdin,
    answers: BufReader<ChildStdout>,
}

impl Blobs {
    fn spawn(repository: &Path) -> Option<Self> {
        let mut child = Command::new("git")
            .arg("-C")
            .arg(repository)
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let requests = child.stdin.take()?;
        let answers = BufReader::new(child.stdout.take()?);
        Some(Self { child, requests, answers })
    }

    /// The bytes of `<revision>:<path>`, or `None` where git has no such blob.
    fn read(&mut self, spec: &str) -> Option<Vec<u8>> {
        writeln!(self.requests, "{spec}").ok()?;
        self.requests.flush().ok()?;
        let mut header = String::new();
        self.answers.read_line(&mut header).ok()?;
        let mut words = header.split_whitespace();
        let (_, kind, size) = (words.next()?, words.next()?, words.next()?);
        if kind != "blob" {
            return None;
        }
        let mut content = vec![0; size.parse().ok()?];
        self.answers.read_exact(&mut content).ok()?;
        let mut newline = [0_u8; 1];
        self.answers.read_exact(&mut newline).ok()?;
        Some(content)
    }
}

impl Drop for Blobs {
    fn drop(&mut self) {
        drop(self.child.kill());
        drop(self.child.wait());
    }
}

/// Whether the process that answers for blobs has been started, and how it went.
enum Spawned {
    Waiting,
    Failed,
    Running(Blobs),
}

/// The files of one commit of a repository.
pub struct GitRevision {
    repository: PathBuf,
    revision: String,
    blobs: RefCell<Spawned>,
    kept: RefCell<HashMap<String, Option<String>>>,
}

impl GitRevision {
    /// A revision of a repository.
    #[must_use]
    pub fn new(repository: &Path, revision: &str) -> Self {
        Self {
            repository: repository.to_path_buf(),
            revision: revision.to_owned(),
            blobs: RefCell::new(Spawned::Waiting),
            kept: RefCell::new(HashMap::new()),
        }
    }

    fn fetch(&self, spec: &str) -> Option<String> {
        let mut blobs = self.blobs.borrow_mut();
        if matches!(*blobs, Spawned::Waiting) {
            *blobs = Blobs::spawn(&self.repository).map_or(Spawned::Failed, Spawned::Running);
        }
        let Spawned::Running(running) = &mut *blobs else { return None };
        String::from_utf8(running.read(spec)?).ok()
    }

    fn kept(&self, spec: &str) -> Option<Cow<'_, str>> {
        if let Some(known) = self.kept.borrow().get(spec) {
            return known.clone().map(Cow::Owned);
        }
        let text = self.fetch(spec);
        self.kept.borrow_mut().insert(spec.to_owned(), text.clone());
        text.map(Cow::Owned)
    }

    pub(crate) fn blob(&self, oid: &str) -> Option<Cow<'_, str>> {
        self.kept(oid)
    }
}

impl Source for GitRevision {
    fn read(&self, path: &str) -> Option<Cow<'_, str>> {
        self.kept(&format!("{}:{path}", self.revision))
    }

    fn files(&self, _globs: &[String]) -> Result<Vec<(String, Cow<'_, str>)>, SourceError> {
        Ok(Vec::new())
    }
}

impl GitRevision {
    /// The revision `revision` of a repository, with its full hash: nothing is read until a file is asked for.
    ///
    /// # Errors
    /// When the revision does not exist.
    pub fn resolve(repository: &Path, revision: &str) -> Result<(Self, String), super::git::GitError> {
        let full = String::from_utf8_lossy(&super::git::git(repository, &["rev-parse", "--verify", &format!("{revision}^{{commit}}")])?)
            .trim()
            .to_owned();
        Ok((Self::new(repository, &full), full))
    }
}

impl tessera_corpus::Revisions for GitRevision {
    fn at(&self, revision: &str) -> Box<dyn Source + '_> {
        Box::new(Self::new(&self.repository, revision))
    }
}
