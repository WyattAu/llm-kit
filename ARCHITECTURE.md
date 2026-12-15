# Architecture

Lane 3 (io-lanes): IO behind a trait, so the crate carries a native
adapter and test doubles without branching.

```
            crate::transport::Transport   (the seam)
               /                        \
   FakeTransport (tests, offline)    fetch-kit adapter (January)
               \                        /
            crate::event::ProviderEvent (the normalized shape)
                        |
             normalize() -> Normalized  (text, tool_calls, usage)
                        |
              model-router budget ledger (consumer, ADR-0040)
```

- `event` is pure logic (io-lanes lane 4): no transport, no clock.
- `transport` defines the seam and the offline double; it performs no
  IO itself.
- Streaming adds a second trait method beside `complete` in the 0.x
  window; the current signature never breaks before 1.0 (ADR-0041).
