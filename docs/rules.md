# Rules

All rules are heuristics over the working tree and the git history. Output lists at most 10
findings for rules that can match many files.

## SK059-R01

- What: bus factor 1 (high). The fewest authors whose commits cover at least half of all non-merge
  commits is one author.
- Why: knowledge sits with one person; if they leave, the project stalls.
- Fix: pair on core modules, document, and have a second maintainer commit regularly.
- Caveat: commit counts ignore size and quality; squashed or imported history skews the result;
  one person committing with several names counts as several authors.

## SK059-R02

- What: no test files (high), or tests without any coverage configuration (low).
- Why: untested code makes every change risky and raises the cost of continuity.
- Fix: add tests around the critical paths and configure coverage reporting.
- Caveat: tests are found by directory and file name conventions; unusual layouts are missed.

## SK059-R03

- What: a dependency manifest or lock file last changed more than 2 years before the latest commit
  (medium).
- Why: dependencies not touched for years usually carry known vulnerabilities and upgrade debt.
- Fix: update and re-lock dependencies, then run the tests.
- Caveat: age is measured against the latest commit, not the current date, and only from git history
  of the file, not from a package registry.

## SK059-R04

- What: a source file over 2000 lines, or a file changed in at least 10 commits and at least 20% of
  all commits (medium). Markdown, text and lock files are exempt from the change check.
- Why: giant and constantly edited files concentrate defects and merge conflicts.
- Fix: split the file by responsibility and add tests before refactoring.
- Caveat: generated sources count as source; the line limit is fixed.

## SK059-R05

- What: no README and no known build file at the repository root (medium).
- Why: a new owner cannot learn what the code is or how to build it.
- Fix: add a README with build and run steps, or a build file such as a Makefile.
- Caveat: only the repository root is checked; the build file list is fixed.

## SK059-R06

- What: a committed file whose name (such as `.env`, `id_rsa`, `*.pem`) or content (private key
  headers, well known token prefixes) looks like a secret (high). Only the path is reported.
- Why: versioned secrets stay in history even after deletion.
- Fix: rotate the secret, remove it from the tree and history, and load it from a secret store.
- Caveat: this is pattern matching, not a scanner; public certificates and placeholders can match,
  and secrets deleted from the working tree are not seen. Patterns live in `src/patterns.yaml`.

## SK059-R07

- What: no `LICENSE`, `LICENCE` or `COPYING` file at the root, or one whose text matches no known
  license wording (medium).
- Why: without a clear license the right to use and change the code is uncertain.
- Fix: add the license text the owner intends.
- Caveat: keyword matching only; this is not a legal review.
