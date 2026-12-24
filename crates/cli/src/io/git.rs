//! Running git in a repository.

use std::path::Path;
use std::process::Command;

/// Why git could not be asked.
#[derive(Debug, thiserror::Error)]
pub enum GitError {
    /// Git failed.
    #[error("git {command} in {repository}: {message}")]
    Failed {
        /// The git command.
        command: String,
        /// The repository.
        repository: String,
        /// What git said.
        message: String,
    },
    /// The archive could not be read.
    #[error("the archive of {0} could not be read: {1}")]
    Archive(String, std::io::Error),
}

/// Runs git in a repository.
///
/// # Errors
/// When git cannot be run or answers with a failure.
pub fn git(repository: &Path, args: &[&str]) -> Result<Vec<u8>, GitError> {
    let fail = |message: String| GitError::Failed {
        command: args.join(" "),
        repository: repository.display().to_string(),
        message,
    };
    let output = Command::new("git")
        .arg("-C")
        .arg(repository)
        .args(args)
        .output()
        .map_err(|error| fail(error.to_string()))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(fail(String::from_utf8_lossy(&output.stderr).trim().to_owned()))
    }
}

/// The lines git printed.
///
/// # Errors
/// When git fails.
pub fn git_lines(repository: &Path, args: &[&str]) -> Result<Vec<String>, GitError> {
    Ok(String::from_utf8_lossy(&git(repository, args)?)
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect())
}
