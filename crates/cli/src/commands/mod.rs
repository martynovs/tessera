//! One module for each command of the tool: what it does, as a function over a project and a rulebook.

mod checks;
mod graph;
mod history;
mod mutants;
mod project_check;
mod project_review;
mod recover_matches;
mod replay;
mod review;
mod tree;

pub use checks::check_lists;
pub use graph::{check_graph, prove_faults};
pub use history::{collect, summary};
pub use mutants::test_mutants;
pub use project_check::{check_project, list_requirements};
pub use project_review::{accept_project, diff_project, review_project};
pub use replay::{replay_project, replay_reviews};
pub use review::{accept_checks, show_reviews};
pub use tree::show_tree;
