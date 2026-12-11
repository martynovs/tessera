//! Tessera checking its own repository with its own rulebook: what the README and AGENTS.md name must exist.

use std::fs;
use std::path::PathBuf;

use crate::support::{Fixture, run};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn tessera_finds_its_own_repository_consistent() {
    let root = root();
    let project = root.to_str().expect("a path of text");
    let rulebook = root.join("rulebook");
    let run = run(&[
        "checks",
        "--project",
        project,
        "--rulebook",
        rulebook.to_str().expect("a path of text"),
        "--no-cache",
    ]);
    assert_eq!(run.code, Some(0), "{}", run.out);
}

#[test]
fn tessera_rules_find_a_recipe_and_a_flag_that_do_not_exist() {
    let fixture = Fixture::empty();
    fixture.commit(
        &[
            (
                "README.md",
                "Run `just gate` and `just ghost`, with `--known`, `--ghost` or `--plain`, or `--help`.\n",
            ),
            ("AGENTS.md", "Nothing named here.\n"),
            ("justfile", "gate:\n    echo gate\n"),
            (
                "crates/cli/src/main.rs",
                "struct Flags {\n    #[arg(long)]\n    known: bool,\n    #[arg(long)]\n    undocumented: bool,\n    plain: bool,\n}\n",
            ),
        ],
        "first",
    );
    fixture.rule("checks.yaml", &fs::read_to_string(root().join("rulebook/checks.yaml")).expect("the rulebook"));
    let run = fixture.judge(&["checks", "--no-cache"]);
    assert_eq!(run.code, Some(1), "{}", run.out);
    assert!(run.out.contains("README.md:1  ghost  — no such thing"), "{}", run.out);
    assert!(
        run.out.contains("README.md:1  --ghost  — not in crates/cli/src/main.rs"),
        "a flag the tool lacks: {}",
        run.out
    );
    assert!(
        run.out.contains("README.md:1  --plain  — not in crates/cli/src/main.rs"),
        "a field that is not a flag: {}",
        run.out
    );
    assert!(
        run.out.contains("main.rs:4  --undocumented  — not in README.md"),
        "a flag the README lacks: {}",
        run.out
    );
    assert!(!run.out.contains("--help") && !run.out.contains("--known  —"), "{}", run.out);
}

#[test]
fn tessera_describes_every_recipe_of_its_justfile_and_proves_the_shape_that_asks_for_it() {
    let root = root();
    let project = root.to_str().expect("a path of text");
    let rulebook = root.join("rulebook");
    let rulebook = rulebook.to_str().expect("a path of text");
    let graph = run(&["graph", "--project", project, "--rulebook", rulebook, "--no-cache"]);
    assert_eq!(graph.code, Some(0), "{}", graph.out);
    let faults = run(&["graph", "--faults", "--project", project, "--rulebook", rulebook, "--no-cache"]);
    assert_eq!(faults.code, Some(0), "{}", faults.out);
}
