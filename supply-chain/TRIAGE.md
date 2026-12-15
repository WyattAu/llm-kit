# Supply-chain triage

- `fetch-kit`: estate crate, published from WyattAu/fetch-kit (crates.io
  0.2.x). Reviewed at source this repo pins. Exempted until
  crates.io-audits imports are configurable in this environment; prune
  then.
- Ecosystem exemptions (reqwest tree, async-trait, serde, futures,
  tokio, etc.): bootstrap exemptions, same prune-when-importable note.
  cargo-vet's own `prune` reminder is the trigger.
