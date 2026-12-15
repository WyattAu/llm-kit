# AGENTS.md — instructions for AI coding agents

Project: **llm-kit** — the estate's typed LLM provider interface
(ADR-0038). One transport seam, one normalized event shape, usage
accounting that feeds `model-router` budgets.

Provenance: scope ADR-0038 · namespace ADR-0037 (`crates_planned`:
`llm-kit`, measured free 2026-12-15) · consumers ADR-0040 (model-router
budget ledger; clawdius evaluator) · semver ADR-0041 (0.x, breaking =
MINOR bump; 1.0 is earned).

## Non-negotiable contract

1. **Scripts are canonical.** `scripts/*` do the work; `make` wraps
   them; CI runs the same scripts. NEVER add CI-only steps.
2. **Vendor dialects never leak.** Provider response shapes are mapped
   into `crate::event::ProviderEvent` at the transport seam; nothing
   downstream sees vendor types (REQ-LLM-001).
3. **No network in tests.** `FakeTransport` is the test double; live
   provider tests are feature-gated and never default.
4. **Never weaken the gates.** Coverage, lints, and policy lower only
   via an ADR with justification.
5. **Decisions get ADRs.** Layout, gate, or tooling changes require
   `docs/adr/NNNN-*.md` (Status/Context/Decision/Consequences).

## Stack

Rust (edition 2021, MSRV 1.85), `thiserror`, `no_std`-capable core
behind the default-on `std` feature. Lane 3 (IO behind a trait): the
fetch-kit adapter is the January transport; wasm status is build-only
until adapters prove otherwise.

## Commands

- `make ci` — contract + fmt-check + lint + test + vet (the merge gate)
- `make build` / `make test` / `make lint` / `make fmt-check`
- `make vet` — cargo-vet supply chain; keep `supply-chain/` committed
- `./scripts/check-contract.sh` — the OMNI-CORE contract gate

## Requirements

`REQUIREMENTS.md` maps REQ-LLM-NNN ids to named tests; doc comments on
implementing items carry the tags.
