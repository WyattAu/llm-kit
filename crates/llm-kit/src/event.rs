//! The normalized provider event shape (REQ-LLM-001).
//!
//! Every transport maps its provider dialect into these variants at the
//! seam; downstream code sees only this shape and [`normalize`]'s
//! output.

use alloc::string::String;
use alloc::vec::Vec;

/// One provider-streamed completion, normalized.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderEvent {
    /// A streamed fragment of assistant text.
    Delta(String),
    /// A tool invocation requested by the model.
    ToolCall(ToolCall),
    /// Token accounting for the request (feeds `model-router` budgets).
    /// Providers emit this once per completion; the last one wins.
    Usage(Usage),
    /// The provider finished the stream.
    Done,
}

/// A tool invocation requested by the model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolCall {
    /// Provider-assigned correlation id for the call.
    pub id: String,
    /// Tool name as registered by the caller.
    pub name: String,
    /// Raw JSON arguments (validated by the caller's schema, not here).
    pub arguments: String,
}

/// Token accounting for one completion (REQ-LLM-003: carried, never
/// invented).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Usage {
    /// Prompt tokens billed by the provider.
    pub input_tokens: u64,
    /// Completion tokens billed by the provider.
    pub output_tokens: u64,
}

impl Usage {
    /// Total billed tokens for this completion, saturating at `u64::MAX`
    /// (REQ-LLM-003: totals use checked arithmetic, never wrap).
    #[must_use]
    pub fn total(self) -> u64 {
        self.input_tokens.saturating_add(self.output_tokens)
    }
}

/// The normalized result of one completion: text, tool calls, usage.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Normalized {
    /// All [`ProviderEvent::Delta`] fragments, concatenated in order.
    pub text: String,
    /// Every [`ProviderEvent::ToolCall`], in request order.
    pub tool_calls: Vec<ToolCall>,
    /// The final [`ProviderEvent::Usage`], if the provider emitted one.
    pub usage: Option<Usage>,
}

/// Fold a normalized event stream into a [`Normalized`] result
/// (REQ-LLM-002). Pure: no transport, no clock, no allocation beyond
/// the result.
#[must_use]
pub fn normalize(events: &[ProviderEvent]) -> Normalized {
    let mut out = Normalized::default();
    for event in events {
        match event {
            ProviderEvent::Delta(fragment) => out.text.push_str(fragment),
            ProviderEvent::ToolCall(call) => out.tool_calls.push(call.clone()),
            ProviderEvent::Usage(usage) => out.usage = Some(*usage),
            ProviderEvent::Done => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    /// REQ-LLM-002: delta fragments concatenate in stream order.
    #[test]
    fn normalize_merges_deltas_in_order() {
        let events = [
            ProviderEvent::Delta("hel".into()),
            ProviderEvent::Delta("lo".into()),
            ProviderEvent::Done,
        ];
        let normalized = normalize(&events);
        assert_eq!(normalized.text, "hello");
        assert_eq!(normalized.tool_calls.len(), 0, "no tool calls carried");
        assert_eq!(normalized.usage, None);
    }

    /// REQ-LLM-001: tool calls pass through in request order with
    /// fields intact.
    #[test]
    fn normalize_keeps_tool_calls_in_order() {
        let calls = [
            ProviderEvent::ToolCall(ToolCall {
                id: "t1".into(),
                name: "lookup".into(),
                arguments: r#"{"q":"x"}"#.into(),
            }),
            ProviderEvent::ToolCall(ToolCall {
                id: "t2".into(),
                name: "store".into(),
                arguments: "{}".into(),
            }),
        ];
        let normalized = normalize(&calls);
        assert_eq!(normalized.tool_calls.len(), 2, "both calls carried");
        let names: Vec<&str> = normalized
            .tool_calls
            .iter()
            .map(|call| call.name.as_str())
            .collect();
        assert_eq!(names, ["lookup", "store"], "order preserved");
    }

    /// REQ-LLM-003: the last usage event wins; totals use checked
    /// arithmetic.
    #[test]
    fn usage_last_event_wins_and_total_is_checked() {
        let events = [
            ProviderEvent::Usage(Usage {
                input_tokens: 10,
                output_tokens: 5,
            }),
            ProviderEvent::Usage(Usage {
                input_tokens: 100,
                output_tokens: 20,
            }),
        ];
        let normalized = normalize(&events);
        let usage = normalized.usage.expect("last usage carried");
        assert_eq!(usage.input_tokens, 100);
        assert_eq!(usage.total(), 120);
        assert_eq!(Usage::default().total(), 0, "default usage totals to zero");
    }
}
