//! A tiny git repository, a rulebook beside it, and the tool run against both.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

pub const SPEC: &str = "## Requirement: Answer\nThe node SHALL answer.\n\n### Scenario: Quick\nWHEN asked\nTHEN answered\n";
pub const PAGE: &str = "Intro text.\n";
pub const LIB: &str = "/// doc\npub fn answer() -> u32 {\n    // a comment\n    let x = 1;\n    x + 41\n}\n";

/// The YAML files of a rulebook that judges the project: lists, and a graph.
pub const RULEBOOK: [(&str, &str); 2] = [
    (
        "checks.yaml",
        concat!(
            "checks:\n  - name: words\n    same:\n",
            "      - {files: [a.txt], take: '(?<w>[a-z]+)', give: '$w'}\n",
            "      - {files: [b.txt], take: '(?<w>[a-z]+)', give: '$w'}\n",
            "  - name: agree\n    same:\n",
            "      - {files: [a.txt], take: '(?<w>one)', give: '$w'}\n",
            "      - {files: [b.txt], take: '(?<w>one)', give: '$w'}\n",
        ),
    ),
    (
        "graph.yaml",
        concat!(
            "entities:\n",
            "  - entity: Word\n    from: {files: [a.txt], take: '(?<w>[a-z]+)', give: '$w'}\n    set: {name: '$w'}\n",
            "  - entity: Word\n    from: {files: [b.txt], take: '(?<w>[a-z]+)', give: '$w'}\n    set: {name: '$w', tag: yes}\n",
            "shapes:\n",
            "  - shape: WordIsTagged\n    on: {class: Word}\n    must:\n      - {has: tag, message: no tag}\n",
            "faults:\n",
            "  - {shape: WordIsTagged, file: a.txt, find: two, replace: two six}\n",
        ),
    ),
];

/// What a run of the tool said.
pub struct Run {
    pub code: Option<i32>,
    pub out: String,
    pub err: String,
}

/// A git repository with a rulebook and a cache directory beside it, all in one temporary directory.
pub struct Fixture {
    dir: TempDir,
}

impl Fixture {
    /// An empty repository, an empty rulebook directory.
    pub fn empty() -> Self {
        let fixture = Self {
            dir: TempDir::new().expect("a temporary directory"),
        };
        fs::create_dir_all(fixture.rulebook()).expect("the rulebook directory");
        fs::create_dir_all(fixture.project()).expect("the project directory");
        fixture.git(&["init", "--quiet", "--initial-branch=main"]);
        fs::write(fixture.project().join(".git/info/exclude"), "/tmp/\n").expect("ignore the project's scratch files");
        fixture
    }

    /// The project at its first commit, and the whole rulebook.
    pub fn standard() -> Self {
        let fixture = Self::empty();
        fixture.commit(
            &[
                ("spec.md", SPEC),
                ("handbook/p.md", PAGE),
                ("src/lib.rs", LIB),
                ("a.txt", "one two"),
                ("b.txt", "one three"),
            ],
            "first",
        );
        for (name, text) in RULEBOOK {
            fixture.rule(name, text);
        }
        fixture
    }

    pub fn project(&self) -> PathBuf {
        self.dir.path().join("project")
    }

    pub fn rulebook(&self) -> PathBuf {
        self.dir.path().join("rulebook")
    }

    pub fn cache(&self) -> PathBuf {
        self.dir.path().join("cache")
    }

    /// A file of the rulebook, written.
    pub fn rule(&self, name: &str, text: &str) {
        fs::write(self.rulebook().join(name), text).expect("a rulebook file");
    }

    /// A file of the rulebook, read.
    pub fn rule_text(&self, name: &str) -> String {
        fs::read_to_string(self.rulebook().join(name)).expect("a rulebook file")
    }

    /// Runs git in the project; what it printed.
    pub fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(self.project())
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Tester")
            .env("GIT_AUTHOR_EMAIL", "tester@example.com")
            .env("GIT_COMMITTER_NAME", "Tester")
            .env("GIT_COMMITTER_EMAIL", "tester@example.com")
            .env("GIT_AUTHOR_DATE", "2020-01-02T03:04:05Z")
            .env("GIT_COMMITTER_DATE", "2020-01-02T03:04:05Z")
            .output()
            .expect("git runs");
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).expect("git prints text")
    }

    /// Writes files into the project and commits all of them; the commit's full hash.
    pub fn commit(&self, files: &[(&str, &str)], subject: &str) -> String {
        for (path, text) in files {
            let at = self.project().join(path);
            fs::create_dir_all(at.parent().expect("a parent")).expect("a directory");
            fs::write(at, text).expect("a project file");
        }
        self.git(&["add", "--all"]);
        self.git(&["-c", "commit.gpgsign=false", "commit", "--quiet", "--message", subject]);
        self.head()
    }

    /// The full hash of the last commit.
    pub fn head(&self) -> String {
        self.git(&["rev-parse", "HEAD"]).trim().to_owned()
    }

    /// Runs the tool on the project and the rulebook: `args` are the command, then the flags it takes.
    pub fn judge(&self, args: &[&str]) -> Run {
        let project = self.project();
        let rulebook = self.rulebook();
        let mut all: Vec<&str> = args.to_vec();
        all.extend(["--project", path(&project), "--rulebook", path(&rulebook)]);
        run(&all)
    }
}

fn path(of: &Path) -> &str {
    of.to_str().expect("a path of text")
}

/// Runs the tool with the arguments as they are.
pub fn run(args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_tessera")).args(args).output().expect("the tool runs");
    Run {
        code: output.status.code(),
        out: String::from_utf8(output.stdout).expect("text on stdout"),
        err: String::from_utf8(output.stderr).expect("text on stderr"),
    }
}
