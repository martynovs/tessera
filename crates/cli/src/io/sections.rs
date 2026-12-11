//! The sections of the rulebook: every YAML file of its directory, in the order of their paths.

use std::fs;
use std::path::{Path, PathBuf};

use tessera_manifest::{Sections, YamlError};

/// Why the sections could not be read.
#[derive(Debug, thiserror::Error)]
pub enum SectionsError {
    /// A file or directory could not be read.
    #[error("{path}: {source}")]
    Io {
        /// What was read.
        path: String,
        /// Why not.
        source: std::io::Error,
    },
    /// A file is not a valid file of sections.
    #[error(transparent)]
    Yaml(#[from] YamlError),
}

/// One file, or every YAML file of a directory (and of the directories in it).
///
/// # Errors
/// When a file cannot be read or is not a valid file of sections.
pub fn load_sections(path: &Path) -> Result<Sections, SectionsError> {
    let io = |at: &Path| {
        let shown = at.display().to_string();
        move |source| SectionsError::Io { path: shown, source }
    };
    let mut sections = Sections::default();
    if fs::metadata(path).map_err(io(path))?.is_file() {
        let text = fs::read_to_string(path).map_err(io(path))?;
        sections.add(&text, &path.to_string_lossy())?;
        return Ok(sections);
    }
    let mut files = Vec::new();
    collect_yaml(path, &mut files)?;
    files.sort();
    for file in files {
        let text = fs::read_to_string(&file).map_err(io(&file))?;
        sections.add(&text, &file.to_string_lossy())?;
    }
    Ok(sections)
}

fn collect_yaml(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), SectionsError> {
    let shown = directory.display().to_string();
    let io = |source| SectionsError::Io { path: shown.clone(), source };
    for entry in fs::read_dir(directory).map_err(io)? {
        let path = entry.map_err(io)?.path();
        if path.is_dir() {
            collect_yaml(&path, files)?;
        } else if matches!(path.extension().and_then(|extension| extension.to_str()), Some("yaml" | "yml")) {
            files.push(path);
        }
    }
    Ok(())
}
