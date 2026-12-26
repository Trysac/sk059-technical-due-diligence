# trysac-technical-due-diligence

Offline technical due diligence for a local git repository: debt hotspots, test and dependency
health, bus factor from git history and a continuity cost range with stated assumptions.
No network, no environment reads, and the analysed code is never executed. Findings about
secrets report file paths only, never values.

## Install

```sh
cargo install --path .
```

The crate builds two binaries with the same behavior: `dd` and `technical-due-diligence`.
It needs `git` on the path. The agent skill in `skill/technical-due-diligence/` works without
building the CLI.

## Use it in an agent

The skill is the folder `skill/technical-due-diligence/`. Copy it to where your agent looks for skills; for Claude Code:

```sh
git clone --depth 1 https://github.com/Trysac/sk059-technical-due-diligence.git
mkdir -p ~/.claude/skills
cp -r sk059-technical-due-diligence/skill/technical-due-diligence ~/.claude/skills/
```

Start a new session and ask for the task ("Do a technical due diligence of this repo.") or call it by name: `/technical-due-diligence`.

## Usage

```sh
dd scan <repo> [--assumptions file] [--format json|md]
dd busfactor <repo> [--format json|md]
dd rules [--format json|md]
```

Example run and its output:

```sh
dd busfactor ./acquired-repo --format md
```

```text
# Bus factor

- Bus factor: 1
- Commits: 42
- Authors: 1
- Top author share: 100%
```

`scan` prints `metrics`, `risks`, `cost_range` and a `verdict`. The cost is a range with its
assumptions; override them with a flat `key: number` file (see `docs/usage.md`). Rules are
in `docs/rules.md`.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | No high-severity risks (lower severities may still be listed) |
| 1 | At least one high-severity risk |
| 2 | Usage error, not a git repository, unreadable input or invalid assumptions |

Output is byte-identical across runs on the same input.
