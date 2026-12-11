use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::{Source, SourceError, matching};

/// A project held in memory: its files by path.
#[derive(Clone, Debug, Default)]
pub struct MemorySource {
    files: BTreeMap<String, String>,
}

impl MemorySource {
    /// A project with these files.
    #[must_use]
    pub fn new<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        Self {
            files: files.into_iter().map(|(path, text)| (path.to_owned(), text.to_owned())).collect(),
        }
    }
}

impl Source for MemorySource {
    fn read(&self, path: &str) -> Option<Cow<'_, str>> {
        self.files.get(path).map(|text| Cow::Borrowed(text.as_str()))
    }

    fn files(&self, globs: &[String]) -> Result<Vec<(String, Cow<'_, str>)>, SourceError> {
        let paths: Vec<String> = self.files.keys().cloned().collect();
        Ok(matching(&paths, globs)?
            .into_iter()
            .filter_map(|path| self.files.get(&path).map(|text| (path, Cow::Borrowed(text.as_str()))))
            .collect())
    }
}
