---
name: technical-due-diligence
description: "Run an offline technical due diligence on a local repo: debt hotspots, dependency and test health, bus factor from git history, and a continuity cost range with stated assumptions. Use when inheriting or acquiring a codebase and its technical risk must be assessed."
metadata:
  version: "1.0.0"
---

# Technical due diligence (Lite)

## When to use

- "Do a technical due diligence of this repo."
- "We inherited this code; what is the risk?"
- "What is the bus factor?"
- "Estimate the cost of maintaining it."
- A local repository with git history.

Use it only on code you own or are entitled to review. It is not a legal, IP or valuation review
and not an in-depth security audit.

## When NOT to use

- Repos without git history: bus factor and churn come from the log, so those figures will be missing.
- Known CVEs in dependencies: run a vulnerability scanner; this review is offline.
- Choosing between building and buying a replacement: use build-vs-buy-decision.
- A valuation or legal opinion: the cost range rests on stated assumptions and is an engineering estimate.
- Planning the incremental rewrite once risks are known: use strangler-refactor-plan.

## Agent flow

1. Confirm the scope and the context of the acquisition with the user.
2. Run `sh scripts/gitstats.sh <repo>` for the bus factor (rule SK059-R01).
3. Walk through `references/checklist.md` for activity, tests, dependencies, size, README, build,
   secrets (names only) and license.
4. Inspect the flagged files with the user.
5. Turn findings into risks with a severity (high, medium, low).
6. Estimate the continuity cost as a range with explicit assumptions (rate, hours per risk).
7. Recommend one of: buy, buy with conditions, do not buy.

## Scripts

`scripts/gitstats.sh <repo>` needs only `git`, `awk` and POSIX sh. It prints findings as
`file:line: RULE message` and exits 0 (no finding), 1 (finding) or 2 (usage error). It never
prints author names.

## Rules

- Never print secret values; report only paths.
- State every cost assumption; present cost as a range, never a single number.
- No network access is needed or allowed.
