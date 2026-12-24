//! What each file read, kept in a directory for the next run.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use sha1::{Digest, Sha1};
use tessera_graph::Memory;

/// A directory that keeps what was read from files. What a rule read from a file depends on the file's text, the rule and the code that read
/// it, so a reading is named by the first two, and kept under the hash of the third: the tool itself, as it is on disk. A new build finds an
/// empty directory beside the old one, and nothing it kept is ever read by code that did not make it. Delete the directory to read again.
pub struct DiskMemory {
    dir: PathBuf,
}

impl DiskMemory {
    /// The memory in the directory, for the running tool.
    ///
    /// # Errors
    /// When the running tool cannot be read.
    pub fn open(dir: &Path) -> Result<Self> {
        let tool = std::env::current_exe().context("finding the running tool")?;
        let bytes = fs::read(&tool).with_context(|| format!("reading {}", tool.display()))?;
        let version = Sha1::digest(&bytes).iter().take(6).fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").expect("writing to a String cannot fail");
            hex
        });
        Ok(Self { dir: dir.join(version) })
    }

    fn path_of(&self, name: &str) -> PathBuf {
        self.dir.join(name.get(..2).unwrap_or(name)).join(format!("{name}.json"))
    }
}

impl Memory for DiskMemory {
    fn recall(&self, name: &str) -> Option<Vec<u8>> {
        fs::read(self.path_of(name)).ok()
    }

    fn keep(&self, name: &str, bytes: &[u8]) {
        let path = self.path_of(name);
        let Some(parent) = path.parent() else { return };
        // written whole under a name of its own and then renamed, so that a run that is stopped, or another beside it, never leaves half a file
        let partial = path.with_extension(format!("{}.partial", std::process::id()));
        if fs::create_dir_all(parent).is_ok() && fs::write(&partial, bytes).is_ok() && fs::rename(&partial, &path).is_err() {
            drop(fs::remove_file(&partial));
        }
    }
}
