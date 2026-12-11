//! Input and output: the project is read from disk or through git, the rulebook through the file system, what files read is kept in a
//! directory, and the output is written. Everything else in the tool runs on what is read here.

mod cache;
mod committed;
mod git;
mod print;
mod project;
mod revision;
mod sections;
mod source;
mod worktree;

pub(crate) use cache::DiskMemory;
pub(crate) use committed::Committed;
pub(crate) use git::{git, git_lines};
pub(crate) use print::{finish, out};
pub use project::Project;
pub use revision::GitRevision;
pub use source::Source;
pub(crate) use source::sections_of;
pub use worktree::{Worktree, listed};
