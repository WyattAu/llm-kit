# llm-kit

The WyattAu estate's typed LLM provider interface (ADR-0038).

- **One seam**: `transport::Transport` — adapters map provider dialects
  into the normalized shape; `FakeTransport` runs every consumer test
  offline.
- **One shape**: `event::ProviderEvent` — deltas, tool calls, usage,
  done. `normalize` folds a stream into text + tool calls + usage.
- **One ledger feed**: usage events are the input to `model-router`'s
  budget tracking; tokens are carried, never invented.

Status: typed contract scaffold (0.1.0-dev). The fetch-kit streaming
adapter lands with the January MVP (ADR-0038). Consumers per ADR-0040:
`model-router`, clawdius. Semver per ADR-0041: 0.x, breaking = MINOR.

```sh
make ci   # contract + fmt-check + lint + test + vet
```
