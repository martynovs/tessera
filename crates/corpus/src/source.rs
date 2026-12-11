use std::borrow::Cow;

/// Why the files of a project could not be listed.
#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    /// A glob is not valid.
    #[error("{0}: not a glob: {1}")]
    Glob(String, globset::Error),
}

/// What the tools read of a project: a file by its path, and the files a list of globs names.
pub trait Source {
    /// The text of a file, or `None` where there is none.
    fn read(&self, path: &str) -> Option<Cow<'_, str>>;

    /// The files the globs name, each with its text, sorted by path.
    ///
    /// # Errors
    /// When a glob is not valid.
    fn files(&self, globs: &[String]) -> Result<Vec<(String, Cow<'_, str>)>, SourceError>;
}

/// A project at other commits than the one being judged: what evidence was accepted at.
pub trait Revisions {
    /// The files of the project at a commit.
    fn at(&self, revision: &str) -> Box<dyn Source + '_>;
}
