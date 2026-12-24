//! What the tools read of a project, as a trait: no input or output here, so the logic over it runs on files held in memory.

mod injected;
mod matching;
mod memory;
mod source;

pub use injected::Injected;
pub use matching::matching;
pub use memory::MemorySource;
pub use source::{Revisions, Source, SourceError};
