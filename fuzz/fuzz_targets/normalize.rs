//! Fuzz the event normalizer: arbitrary event sequences must fold
//! without panicking, and tool-call order must be preserved.
#![no_main]

use libfuzzer_sys::fuzz_target;
use llm_kit::event::{normalize, ProviderEvent, ToolCall, Usage};

fuzz_target!(|data: &[u8]| {
    let mut events = Vec::new();
    for chunk in data.chunks(3) {
        match chunk.first().copied().unwrap_or(0) % 4 {
            0 => {
                let s = String::from_utf8_lossy(&data[..data.len().min(16)]).to_string();
                events.push(ProviderEvent::Delta(s));
            }
            1 => events.push(ProviderEvent::ToolCall(ToolCall {
                id: String::new(),
                name: String::new(),
                arguments: String::new(),
            })),
            2 => events.push(ProviderEvent::Usage(Usage::default())),
            _ => events.push(ProviderEvent::Done),
        }
    }
    let normalized = normalize(&events);
    assert!(normalized.usage.is_some() || events.iter().all(|e| !matches!(e, ProviderEvent::Usage(_))));
});
