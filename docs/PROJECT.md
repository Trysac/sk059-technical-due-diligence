# Project record

## Objective

Run an offline technical due diligence on a local repo: debt hotspots, dependency and test health, bus factor from git history, and a continuity cost range with stated assumptions

## Scope

- In scope: the public API documented in [README.md](../README.md), documented and tested.
- Out of scope: anything that needs dependencies or I/O without an accepted ADR.

## Timeline

| Date | Event |
|---|---|
| 2026 | Repository created from the factory utility template. |

## Effort metrics

Measured values only; a value that has not been measured stays "pending measurement".

| Metric | Value |
|---|---|
| Tokens (input / output) | 349000 / 246924 |
| Hours (human) | pending measurement |
| Cost (USD) | 1.4343 |

## Factory run sk059 (measured from API usage)

| Date (UTC) | Phase | Model | Batch | Input | Output | Cache write | Cache read | Cost (USD) |
|---|---|---|---|---|---|---|---|---|
| 2026-12-03 | generation | claude-sonnet-5-5 | yes | 4754 | 128000 | 5845 | 0 | 0.6564 |
| 2026-12-03 | generation | claude-sonnet-5-5 | yes | 4754 | 101744 | 0 | 5845 | 0.5138 |
| 2026-12-03 | fix-1 | claude-sonnet-5-5 | no | 6 | 3242 | 18395 | 54599 | 0.0839 |
| 2026-12-03 | fix-2 | claude-sonnet-5-5 | no | 8 | 1870 | 12869 | 72297 | 0.0581 |
| 2026-12-03 | fix-3 | claude-sonnet-5-5 | no | 8 | 1948 | 12503 | 72003 | 0.0580 |
| 2026-12-03 | fix-4 | claude-sonnet-5-5 | no | 10 | 1143 | 13878 | 95900 | 0.0557 |
| 2026-12-03 | docs | claude-haiku-5-5 | no | 38816 | 8977 | 0 | 0 | 0.0084 |

Total: $1.4343. Prices: Anthropic list prices. Providers serve the current version of each model id, so the date tells which version answered; versions, launch stages and price sources per line are in the factory's model register (docs/MODELS.md).
