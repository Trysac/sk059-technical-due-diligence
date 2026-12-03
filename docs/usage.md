# Usage

The binaries `dd` and `technical-due-diligence` are the same program.

## Commands

- `dd scan <repo> [--assumptions file] [--format json|md]` runs every rule and prints metrics,
  risks, a cost range and a verdict.
- `dd busfactor <repo> [--format json|md]` prints the bus factor from git history.
- `dd rules [--format json|md]` lists the rules.
- `dd help` prints the usage text.

The default format is `json`. Options may be written `--format md` or `--format=md`.

## Output

JSON keys of `scan`: `tool`, `metrics`, `risks` (rule, severity, optional path, message),
`cost_range` (currency, low, expected, high, hours, assumptions, note) and `verdict`
(`buy`, `buy-with-conditions`, `do-not-buy`). Authors are never named; only counts and shares.
The verdict is `do-not-buy` with two or more high risks, `buy-with-conditions` with one high
risk or two or more medium risks, otherwise `buy`.

## Assumptions file

A flat file of `key: whole number` lines, with `#` comments. Defaults in parentheses:

- `hourly_rate` (75) USD per hour
- `hours_per_kloc_year` (6) maintenance hours per 1000 source lines per year
- `hours_high` (40), `hours_medium` (16), `hours_low` (4) remediation hours per finding
- `low_permille` (700) and `high_permille` (1600): the low and high ends of the range as a
  share of the central estimate, in thousandths

The central estimate is (maintenance hours + remediation hours) times the hourly rate. It is a
planning range for the first 12 months, not a quote. Unknown keys, non-numbers and values above
1000000 are rejected. The file is limited to 64 KiB.

## Limits

At most 100000 files and 40 directory levels are scanned; files over 1 MiB are not searched for
secret content; the git history is limited to 100000 non-merge commits. Symbolic links and the
directories `.git`, `node_modules`, `target`, `vendor`, `__pycache__`, `.venv` and `venv` are
skipped.

## Exit codes

- `0`: no high-severity risks
- `1`: at least one high-severity risk (`busfactor`: bus factor is 1)
- `2`: usage error, a path without `.git`, unreadable input, invalid assumptions or a failing git

Errors go to standard error as `error: <code>: <message>`.
