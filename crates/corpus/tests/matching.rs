use tessera_corpus::matching;

fn paths() -> Vec<String> {
    ["src/a.rs", "src/deep/b.rs", "docs/c.md", ".github/d.yml", "src/.hidden/e.rs"]
        .iter()
        .map(|path| (*path).to_owned())
        .collect()
}

fn globs(patterns: &[&str]) -> Vec<String> {
    patterns.iter().map(|pattern| (*pattern).to_owned()).collect()
}

#[test]
fn matching_star_stays_inside_a_directory() {
    assert_eq!(matching(&paths(), &globs(&["src/*.rs"])).expect("valid"), ["src/a.rs"]);
}

#[test]
fn matching_double_star_crosses_directories() {
    assert_eq!(matching(&paths(), &globs(&["src/**/*.rs"])).expect("valid"), ["src/a.rs", "src/deep/b.rs"]);
}

#[test]
fn matching_does_not_find_a_hidden_path_unless_the_glob_says_so() {
    assert_eq!(matching(&paths(), &globs(&["**/*.yml"])).expect("valid"), Vec::<String>::new());
    assert_eq!(matching(&paths(), &globs(&[".github/*.yml"])).expect("valid"), [".github/d.yml"]);
    assert_eq!(matching(&paths(), &globs(&["src/**/.hidden/*.rs"])).expect("valid"), ["src/.hidden/e.rs"]);
}

#[test]
fn matching_sorts_and_joins_what_several_globs_name() {
    let found = matching(&paths(), &globs(&["docs/*.md", "src/*.rs", "src/*.rs"])).expect("valid");
    assert_eq!(found, ["docs/c.md", "src/a.rs"]);
}

#[test]
fn matching_of_no_globs_is_nothing() {
    assert_eq!(matching(&paths(), &[]).expect("valid").len(), 0);
}

#[test]
fn matching_refuses_a_glob_that_is_not_valid() {
    matching(&paths(), &globs(&["src/[a"])).expect_err("an invalid glob");
}
