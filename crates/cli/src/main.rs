//! The command line: each command's flags are read here, and the function that does the work is called.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Args, CommandFactory, Parser, Subcommand};
use tessera::{
    Source, accept_project, check_graph, check_lists, check_project, collect, diff_project, list_requirements, prove_faults, replay_project, review_project,
    show_tree, summary, test_mutants,
};
use tessera_cite::Options;

#[derive(Parser)]
#[command(about = "Keeps what a project's documents say consistent with its code", version)]
struct Tessera {
    /// Print JSON instead of TOON for structured commands.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

/// The project that is judged, at a commit, and the directory of YAML files that says how.
#[derive(Args)]
struct Judged {
    /// The project's directory. Its files are read as they are on disk, uncommitted changes included; a git repository is needed only for --rev.
    #[arg(long, default_value = ".")]
    project: PathBuf,
    /// Judge the files of this commit instead of those on disk: a hash, a branch or a tag. Read from git, with no checkout.
    #[arg(long)]
    rev: Option<String>,
    /// The directory of YAML files that hold the rules and, beside them, the lock of what was accepted.
    #[arg(long, default_value = "rulebook")]
    rulebook: PathBuf,
}

/// What the rules read from each file, kept between runs: a file read before, by the same rule and the same tool, is not read again.
#[derive(Args)]
struct Cached {
    /// The directory that keeps what each rule read from each file, so that a second run reads only what changed.
    #[arg(long, default_value = "tmp/cache")]
    cache: PathBuf,
    /// Read everything again, and keep nothing.
    #[arg(long)]
    no_cache: bool,
}

impl Judged {
    fn source(self) -> Source {
        let rulebook = if self.rulebook == std::path::Path::new("rulebook") {
            self.project.join(self.rulebook)
        } else {
            self.rulebook
        };
        Source {
            project: self.project,
            rev: self.rev,
            rulebook,
            cache: None,
        }
    }

    fn cached(self, cache: Cached) -> Source {
        let directory = if cache.cache == std::path::Path::new("tmp/cache") {
            self.project.join(cache.cache)
        } else {
            cache.cache
        };
        Source {
            cache: (!cache.no_cache).then_some(directory),
            ..self.source()
        }
    }
}

#[derive(Subcommand)]
enum Command {
    /// Check the project's requirements, facts, lists and graph.
    Check {
        #[command(flatten)]
        judged: Judged,
        #[command(flatten)]
        cache: Cached,
    },
    /// Test that deliberate edits cause their named checks to fail.
    Mutants {
        #[command(flatten)]
        judged: Judged,
        #[command(flatten)]
        cache: Cached,
    },
    /// List requirements and their selected text.
    Requirements {
        #[command(flatten)]
        judged: Judged,
        /// The requirement ids to list; omit to list all.
        ids: Vec<String>,
    },
    /// Compare the lists that the documents copy from the code.
    Checks {
        #[command(flatten)]
        judged: Judged,
        #[command(flatten)]
        cache: Cached,
    },
    /// Read the documents and the code into a graph and check it with the shapes.
    Graph {
        #[command(flatten)]
        judged: Judged,
        #[command(flatten)]
        cache: Cached,
        /// Instead, prove that every shape reports the fault injected for it.
        #[arg(long)]
        faults: bool,
    },
    /// Report which requirements and facts changed since acceptance.
    Review {
        #[command(flatten)]
        judged: Judged,
        #[command(flatten)]
        cache: Cached,
        /// The requirement ids or fact names to review; omit to review all.
        ids: Vec<String>,
    },
    /// Show the diff of the selected requirement or fact.
    Diff {
        #[command(flatten)]
        judged: Judged,
        /// The requirement id or fact name.
        id: String,
    },
    /// Accept requirements and facts into the review lock.
    Accept {
        #[command(flatten)]
        judged: Judged,
        #[command(flatten)]
        cache: Cached,
        /// The requirement ids or fact names to accept.
        checks: Vec<String>,
        /// Accept all requirements and facts.
        #[arg(long)]
        all: bool,
    },
    /// How often requirements or facts would have reopened for review over past commits.
    Replay {
        #[command(flatten)]
        judged: Judged,
        /// How many commits back.
        #[arg(long, default_value_t = 300)]
        count: usize,
    },
    /// The rules over the history of the project: when each finding first shows and when it goes.
    #[command(subcommand)]
    History(History),
    /// Show the syntax tree of a file, to write a query against.
    Tree {
        /// The file: a path in the project when --project is given, else a path on disk.
        file: String,
        /// The project's directory, to read the file from.
        #[arg(long)]
        project: Option<PathBuf>,
        /// Read the file as it is in this commit of the project, from git, instead of on disk.
        #[arg(long)]
        rev: Option<String>,
        /// Markdown: the tree of the inline grammar (code spans, emphasis, links).
        #[arg(long)]
        inline: bool,
        /// Also show the anonymous nodes (punctuation and keywords).
        #[arg(long)]
        anonymous: bool,
        /// Show only the nodes from this line.
        #[arg(long)]
        from: Option<usize>,
        /// Show only the nodes up to this line (by default the same line as --from).
        #[arg(long)]
        to: Option<usize>,
    },
    /// Write the JSON Schema of the YAML files, from the types that read them.
    Schema {
        /// Where to write it; by default it is printed.
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum History {
    /// Run the rules over past commits, oldest first; --json streams JSON Lines.
    Run {
        #[command(flatten)]
        judged: Judged,
        #[command(flatten)]
        cache: Cached,
        /// How many commits back.
        #[arg(long)]
        count: usize,
        /// Read every nth of them.
        #[arg(long, default_value_t = 1)]
        step: usize,
    },
    /// The findings that came and went, with the commits that did it.
    Summary {
        /// The output of `run`.
        #[arg(long)]
        file: PathBuf,
    },
}

fn run(command: Command, json: bool) -> Result<ExitCode> {
    match command {
        Command::Check { judged, cache } => check_project(&judged.cached(cache), json),
        Command::Mutants { judged, cache } => test_mutants(&judged.cached(cache), json),
        Command::Requirements { judged, ids } => list_requirements(&judged.source(), &ids, json),
        Command::Checks { judged, cache } => check_lists(&judged.cached(cache)),
        Command::Graph { judged, cache, faults } => {
            let source = judged.cached(cache);
            if faults { prove_faults(&source) } else { check_graph(&source) }
        }
        Command::Review { judged, cache, ids } => review_project(&judged.cached(cache), &ids, json),
        Command::Diff { judged, id } => diff_project(&judged.source(), &id),
        Command::Accept { judged, cache, checks, all } => {
            if checks.is_empty() && !all {
                if let Some(command) = Tessera::command().find_subcommand_mut("accept") {
                    command.print_help()?;
                }
                return Ok(ExitCode::SUCCESS);
            }
            accept_project(&judged.cached(cache), &checks, all, json)
        }
        Command::Replay { judged, count } => replay_project(&judged.source(), count, json),
        Command::History(history) => match history {
            History::Run { judged, cache, count, step } => collect(&judged.cached(cache), count, step, json).map(|()| ExitCode::SUCCESS),
            History::Summary { file } => summary(&file, json).map(|()| ExitCode::SUCCESS),
        },
        Command::Tree {
            file,
            project,
            rev,
            inline,
            anonymous,
            from,
            to,
        } => {
            let options = Options {
                inline,
                anonymous,
                from,
                to: to.or(from),
            };
            show_tree(&file, project.as_deref(), rev.as_deref(), options, json)
        }
        Command::Schema { out } => {
            let schema = tessera_manifest::json_schema()?;
            match out {
                Some(path) => std::fs::write(path, schema)?,
                None => print!("{schema}"),
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn main() -> ExitCode {
    let args = Tessera::parse();
    match run(args.command, args.json) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::from(2)
        }
    }
}
