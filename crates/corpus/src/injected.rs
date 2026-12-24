use std::borrow::Cow;

use crate::{Source, SourceError};

/// A project with one file changed, in memory: how a fault is injected.
pub struct Injected<'a> {
    inner: &'a dyn Source,
    path: String,
    text: String,
}

impl<'a> Injected<'a> {
    /// `inner` with `path` holding `text`.
    #[must_use]
    pub fn new(inner: &'a dyn Source, path: &str, text: String) -> Self {
        Self {
            inner,
            path: path.to_owned(),
            text,
        }
    }
}

impl Source for Injected<'_> {
    fn read(&self, path: &str) -> Option<Cow<'_, str>> {
        if path == self.path {
            Some(Cow::Borrowed(self.text.as_str()))
        } else {
            self.inner.read(path)
        }
    }

    fn files(&self, globs: &[String]) -> Result<Vec<(String, Cow<'_, str>)>, SourceError> {
        Ok(self
            .inner
            .files(globs)?
            .into_iter()
            .map(|(path, text)| {
                if path == self.path {
                    (path, Cow::Borrowed(self.text.as_str()))
                } else {
                    (path, text)
                }
            })
            .collect())
    }
}
