//! What the commands print.

use std::io::{self, BufWriter, Write};

/// A buffered writer on the standard output.
pub(crate) fn out() -> BufWriter<io::Stdout> {
    BufWriter::new(io::stdout())
}

/// Writes lines, ignoring a closed pipe.
pub(crate) fn finish(out: &mut impl Write) {
    drop(out.flush());
}
