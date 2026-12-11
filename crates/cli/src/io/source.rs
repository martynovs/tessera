//! Where the rules and the lock of what was accepted are, and what they are judged against.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::DiskMemory;
use super::project::Project;
use super::revision::GitRevision;
use super::sections::load_sections;
use anyhow::{Context, Result};
use tessera_graph::Memory;
use tessera_manifest::Sections;
use tessera_review::Lock;

/// A project, on disk or at a commit, and the directory of YAML files that says how it is judged.
pub struct Source {
    /// The project's directory: where its files are, and its git repository when a commit is read.
    pub project: PathBuf,
    /// The commit to judge instead of the files on disk: a hash, a branch or a tag. None judges the files as they are, uncommitted changes included.
    pub rev: Option<String>,
    /// The directory of YAML files that says how the project is judged: its rules, entities, shapes and faults. It lives in the project's
    /// repository, and is what the tool writes: `review.lock` beside the rules is the one file it creates.
    pub rulebook: PathBuf,
    /// Where what was read from each file is kept between runs; none keeps nothing.
    pub cache: Option<PathBuf>,
}

impl Source {
    /// The whole project, read into memory: the files on disk, or those of the commit.
    pub(crate) fn open(&self) -> Result<Project> {
        match &self.rev {
            Some(rev) => Project::open(&self.project, rev).with_context(|| format!("opening {} at {rev}", self.project.display())),
            None => Project::from_dir(&self.project).with_context(|| format!("reading {}", self.project.display())),
        }
    }

    /// The rulebook's sections.
    pub(crate) fn sections(&self) -> Result<Sections> {
        sections_of(&self.rulebook)
    }
}

/// The sections of a file or a directory.
pub(crate) fn sections_of(path: &Path) -> Result<Sections> {
    load_sections(path).with_context(|| format!("reading {}", path.display()))
}

impl Source {
    /// The full hash of the commit that is judged, or, for the files on disk, of the commit they are on: what an acceptance records.
    ///
    /// # Errors
    /// When the project is not a git repository, or the commit does not exist.
    pub(crate) fn commit(&self) -> Result<String> {
        let rev = self.rev.as_deref().unwrap_or("HEAD");
        GitRevision::resolve(&self.project, rev)
            .map(|(_, full)| full)
            .with_context(|| format!("finding the commit {rev} of {}: an acceptance records it", self.project.display()))
    }
}

impl Source {
    /// The lock file: `review.lock` in the rulebook's directory, or beside the rulebook's file.
    pub(crate) fn lock_path(&self) -> PathBuf {
        let directory = if self.rulebook.is_dir() {
            self.rulebook.as_path()
        } else {
            self.rulebook.parent().unwrap_or(Path::new("."))
        };
        directory.join(LOCK_FILE)
    }

    /// What has been accepted: the lock file, or nothing accepted when there is none yet.
    pub(crate) fn lock(&self) -> Result<Lock> {
        let path = self.lock_path();
        match fs::read_to_string(&path) {
            Ok(text) => Lock::parse(&text).with_context(|| format!("reading {}", path.display())),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Lock::default()),
            Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
        }
    }

    /// Writes the lock file whole, through a temporary file so that an interrupted write leaves the old lock.
    pub(crate) fn save_lock(&self, lock: &Lock) -> Result<()> {
        let path = self.lock_path();
        let temporary = path.with_extension("lock.tmp");
        fs::write(&temporary, lock.to_text()).with_context(|| format!("writing {}", temporary.display()))?;
        fs::rename(&temporary, &path).with_context(|| format!("writing {}", path.display()))
    }

    /// The commit an acceptance records, when the project has one: the judged commit, or HEAD for the files on disk.
    pub(crate) fn accepted_at(&self) -> Option<String> {
        self.commit().ok()
    }
}

/// The name of the lock file.
const LOCK_FILE: &str = "review.lock";

impl Source {
    /// The memory of what files read, when the run keeps one.
    pub(crate) fn memory(&self) -> Result<Option<Box<dyn Memory>>> {
        self.cache
            .as_deref()
            .map(|dir| DiskMemory::open(dir).map(|memory| Box::new(memory) as Box<dyn Memory>))
            .transpose()
    }
}
