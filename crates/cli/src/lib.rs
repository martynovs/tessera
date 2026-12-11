//! The commands of Tessera: what each does, as a function over a project and a rulebook; and `io`, through which they read the project
//! (git) and the rulebook (the file system). The logic is in the crates below this one, which do no input or output.

mod commands;
mod io;

pub use commands::{
    accept_checks, accept_project, check_graph, check_lists, check_project, collect, diff_project, list_requirements, prove_faults, replay_project,
    replay_reviews, review_project, show_reviews, show_tree, summary, test_mutants,
};
pub use io::{GitRevision, Project, Source, Worktree, listed};
