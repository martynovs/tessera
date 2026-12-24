# Command line

| Command | What it does |
|---|---|
| `tessera check` | Reports automatic findings and items that need review. Does not run mutants. |
| `tessera requirements [id…]` | Lists selected requirements, their exact text after `take` and `except`, and their fact counts. |
| `tessera review [id or fact…]` | Lists changes since acceptance, without printing diffs. |
| `tessera diff <id>` | Shows a requirement diff or the changes to a fact and its evidence. |
| `tessera accept [id or fact…]` | Accepts the named requirements and facts. Without names or `--all`, it prints help and accepts nothing. |
| `tessera accept --all` | Accepts everything eligible and records the latest accepted revision. |
| `tessera mutants` | Applies deliberate edits in memory and checks that every named check catches them. |
| `tessera tree <file>` | Prints the file's syntax tree for writing a query. |
| `tessera history` | Shows when automatic findings first appeared or disappeared in past commits. |
| `tessera replay` | Shows what would have reopened a requirement or fact for review in past commits. |

Use `--project` for the project directory (default `.`), `--rulebook` for the YAML files (default `rulebook`), and `--rev` to select a
commit other than HEAD. The lock is `review.lock` beside the YAML. Tessera checks committed inputs and reads the current rulebook.

## Check and review

The commands emit TOON by default or JSON with `--json`. `diff` prints a unified diff. With `--json`, `history run` streams one JSON record
per commit; `history summary` reads either TOON or that JSON Lines stream.

`check` exits 0 when there are no findings, 1 when there are findings, and 2 when the rulebook or a query cannot be run. Findings include:

| Kind | What happened |
|---|---|
| `untied` | A requirement has no fact. |
| `no evidence` | A fact names a requirement but supplies no evidence. |
| `not in text` | A statement names a term that was not selected from its document sources. |
| `gone` | A referenced place, requirement, or entity did not resolve. |
| `contradiction` | Two facts contain conflicting statements. |
| `fewer facts` | A requirement has fewer facts than it did at acceptance. |
| `changed` | A requirement, fact, or place has changed, or has not yet been accepted. |
| `unlisted` | A requirement block was discovered but has no named entry. |
| A rule, check, or constraint name | The named condition failed. |

On an accepted copy of Tessera's files, `tessera check --json` printed `{"findings":[]}`. Changing the formatter width prompted review of the
line-width fact, but the selected requirement text had not changed. See the [walkthrough](using.md) for the corresponding diff.

## Accept and diff

`accept` reports each skipped item that has uncommitted inputs and accepts the rest. It doesn't edit the YAML. `accept --all` records the
latest accepted revision. Each requirement and fact also has a revision of its own: the commit at which different content was last accepted.
An unchanged item keeps its revision, and accepting named items does not move the global revision. `accept`, `check`, and `review` use a
local cache keyed by Git's blob ids. A warm cache only fetches changed or newly selected blobs from Git. Delete the cache or use `--no-cache`
to have Tessera fetch the selected inputs again.

The lock stores the selected requirement text verbatim. It does not duplicate code, tests, or models: a fact's diff reads the old evidence
from Git at its own accepted revision and re-runs the old selectors. The text shown is what those selectors selected, not the full files.

For older locks, Tessera recovers the original selected matches from the accepted Git revision. If it cannot verify them, it asks you to review
and accept the fact again. Accepting an unchanged fact with recoverable matches upgrades its fingerprints without moving its accepted revision.

## Mutants

Exit code 0 means every mutant was caught, 1 means at least one survived or could not be applied, and 2 means the rules could not be run.
A check which already failed before the edit doesn't count as having caught the mutant unless it produces a new finding.

## History and replay

`history` runs the **current** YAML against past commits. It identifies the commit where a finding first appeared or disappeared in the
sampled range. Use `--step 1` if you need to inspect every commit:

```sh
tessera history run --count 50 --step 1 --json > history.jsonl
tessera history summary --file history.jsonl
```

`replay` answers a different question: what would have reopened a review if the current requirements and facts had been used in the past?
It neither needs nor writes `review.lock`. In a scratch history made from Tessera's files, a change from `max_width = 160` to `120` reopened
review, but an unrelated comment added to the same file did not.
