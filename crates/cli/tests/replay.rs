use crate::support::Fixture;

/// A project with `count` functions, each its own file, and one reviewed check that reads all of them; then a commit that changes every one.
fn many(count: usize) -> Fixture {
    let fixture = Fixture::empty();
    let files: Vec<(String, String)> = (0..count)
        .map(|number| (format!("src/f{number}.rs"), format!("pub fn f{number}() -> u32 {{\n    {number}\n}}\n")))
        .collect();
    let borrowed: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
    fixture.commit(&borrowed, "first");
    fixture.rule(
        "reviewed.yaml",
        concat!(
            "checks:\n  - name: Many functions\n    reviewed:\n",
            "      - files: ['src/*.rs']\n        query: '(function_item) @f'\n        give: '$f'\n",
        ),
    );
    let changed: Vec<(String, String)> = (0..count)
        .map(|number| (format!("src/f{number}.rs"), format!("pub fn f{number}() -> u32 {{\n    {number} + 1\n}}\n")))
        .collect();
    let borrowed: Vec<(&str, &str)> = changed.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
    fixture.commit(&borrowed, "change them all");
    fixture
}

#[test]
fn replay_shows_each_reviewed_check_that_moved_in_a_commit() {
    let fixture = many(3);
    let run = fixture.judge(&["replay", "--count", "10"]);
    assert_eq!(run.code, Some(0), "{}", run.err);
    assert!(
        run.out
            .contains(" 2020-01-02 change them all\n        1 checks\n          Many functions  [1 src/*.rs]\n"),
        "{}",
        run.out
    );
    assert!(
        run.out
            .ends_with("\n1 of 2 commits ask for review; checks per such commit: median 1, most 1, all 1\n"),
        "{}",
        run.out
    );
}

#[test]
fn replay_counts_the_commits_that_leave_every_side_as_it_was() {
    let fixture = many(2);
    for number in 0..6 {
        fixture.commit(&[("c.txt", &number.to_string())], &format!("step {number}"));
    }
    let run = fixture.judge(&["replay", "--count", "8"]);
    assert_eq!(run.code, Some(0), "{}", run.err);
    assert!(
        run.out
            .ends_with("1 of 8 commits ask for review; checks per such commit: median 1, most 1, all 1\n"),
        "{}",
        run.out
    );
}

#[test]
fn replay_names_a_revision_that_does_not_exist() {
    let fixture = many(1);
    let run = fixture.judge(&["replay", "--rev", "nowhere"]);
    assert_eq!(run.code, Some(2));
    assert!(run.err.contains("rev-list"), "{}", run.err);
}
