//! What the documents and the code say, read by queries into facts, and the shapes those facts must satisfy. No input or output here: the
//! project is a `Source`, and everything below runs on it as it is given.

mod checks;
mod entities;
mod error;
mod extract;
mod faults;
mod memory;
mod regexes;
mod relationships;
mod selection;
mod shapes;
mod store;
mod terms;
mod values;

pub use checks::{check, check_all, evaluate, number, read_all};
pub use entities::{FactSource, build};
pub use error::GraphError;
pub use extract::{extract, extract_file, extract_file_as};
pub use faults::{Verdict, judge, unproven};
pub use memory::{Memory, Reading, key_of};
pub use relationships::judge_relationships;
pub use selection::{Block, Taken, blocks, files as selected_files, take};
pub use shapes::{Violation, validate};
pub use store::Graph;
pub use terms::{NS, Object, Triple, encode_uri_component, node, term};
pub use values::{Item, Lines};
