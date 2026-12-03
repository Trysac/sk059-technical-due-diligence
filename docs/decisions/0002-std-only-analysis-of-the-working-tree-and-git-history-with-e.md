# Std-only analysis of the working tree and git history with explicit cost assumptions

Status: accepted (generated, pending human review)

## Context

The tool must be deterministic and offline, never print secret values, and present cost as a range. Adding crates for git access, YAML or JSON would enlarge the supply chain of a tool meant for sensitive due diligence.

## Decision

Use only the standard library. History is read through one read-only `git log` call. The working tree is scanned with bounded depth and file count. Secret patterns live in a data file that is parsed and never executed, and findings carry paths only. Staleness is measured against the latest commit rather than the clock. The cost is computed with integer arithmetic from a documented assumptions model. Exit 1 means a high-severity risk.

## Consequences

Output is reproducible and needs no network. Git must be installed. Heuristics produce false positives and negatives, documented per rule. Bus factor counts commits per author name, so a person using several names looks like several authors.
