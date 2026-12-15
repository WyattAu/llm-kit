# Requirements — llm-kit

Numbered, testable requirements. Every requirement maps to at least one
named test; doc comments on implementing items carry `REQ-LLM-NNN`
tags. Provenance: ADR-0038; consumers per ADR-0040.

## Interface requirements

| ID | Requirement | Priority |
|----|-------------|----------|
| REQ-LLM-001 | One normalized event shape; every transport maps its provider dialect into `ProviderEvent` at the seam; vendor types never leak | MUST |
| REQ-LLM-002 | Delta fragments concatenate in stream order; tool calls pass through in request order | MUST |
| REQ-LLM-003 | The transport seam is one trait; `FakeTransport` and real adapters are structurally indistinguishable to callers | MUST |
| REQ-LLM-004 | Usage is carried from provider events, never invented; totals use checked arithmetic | MUST |
| REQ-LLM-005 | Consumer tests run offline by construction (the fake needs no network) | MUST |
| REQ-LLM-006 | The fetch adapter maps OpenAI-compatible responses at the seam; malformed output is `Malformed`, transport failures are `Transport`; the mapping is pure and offline-testable | MUST |

## Template (toolchain) requirements

| ID | Requirement | Priority |
|----|-------------|----------|
| REQ-T-001 | `make ci` runs the same scripts CI runs; no CI-only steps | MUST |
| REQ-T-002 | Fresh clone reaches green `make ci` with zero manual steps | MUST |
| REQ-T-003 | Monorepo layout: exactly one published crate (`llm-kit`) plus the xtask runner | MUST |
