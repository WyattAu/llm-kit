//! The fetch-kit adapter (REQ-LLM-006, behind the `fetch` feature):
//! OpenAI-compatible HTTP over the estate's resilient client, with
//! retries and the breaker inherited from [`fetch_kit::Client`].
//!
//! The mapping is split from the HTTP shell: [`map_response`] is pure
//! (JSON text in, normalized events out) and fuzz/testable offline;
//! [`FetchTransport`] is the thin async shell around it. SSE streaming
//! lands with fetch-kit's response-stream surface; this increment is
//! typed non-streaming completions, which is an honest subset of the
//! normalized shape (deltas arrive as one fragment).

use crate::event::{ProviderEvent, ToolCall, Usage};
use crate::transport::{CompletionRequest, LlmError, Transport};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// Map one OpenAI-compatible chat-completion response (JSON text) into
/// the normalized event stream (REQ-LLM-001). Pure: no transport, no
/// clock; safe to fuzz.
///
/// # Errors
/// [`LlmError::Malformed`] when the JSON is unparsable, carries no
/// choices, or has malformed tool-call entries.
pub fn map_response(json: &str) -> Result<Vec<ProviderEvent>, LlmError> {
    let value: serde_json::Value = serde_json::from_str(json)
        .map_err(|e| LlmError::Malformed(format!("unparsable response: {e}")))?;
    map_value(&value)
}

/// Value-level mapping (the half [`FetchTransport`] calls after its
/// typed post): same contract as [`map_response`].
///
/// # Errors
/// [`LlmError::Malformed`] per [`map_response`].
pub fn map_value(value: &serde_json::Value) -> Result<Vec<ProviderEvent>, LlmError> {
    let choices = value
        .get("choices")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| LlmError::Malformed("response carries no choices array".into()))?;
    let choice = choices
        .first()
        .ok_or_else(|| LlmError::Malformed("response carries an empty choices array".into()))?;
    let message = choice
        .get("message")
        .ok_or_else(|| LlmError::Malformed("choice carries no message".into()))?;

    let mut events = Vec::new();
    match message.get("content") {
        Some(serde_json::Value::Null) | None => {}
        Some(content) => {
            let text = content.as_str().ok_or_else(|| {
                LlmError::Malformed("message.content is neither text nor null".into())
            })?;
            if !text.is_empty() {
                events.push(ProviderEvent::Delta(text.to_string()));
            }
        }
    }

    if let Some(tool_calls) = message
        .get("tool_calls")
        .and_then(serde_json::Value::as_array)
    {
        for call in tool_calls {
            let id = call
                .get("id")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| LlmError::Malformed("tool call carries no id".into()))?;
            let function = call
                .get("function")
                .ok_or_else(|| LlmError::Malformed("tool call carries no function".into()))?;
            let name = function
                .get("name")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| LlmError::Malformed("tool call carries no name".into()))?;
            let arguments = function
                .get("arguments")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| LlmError::Malformed("tool call carries no arguments".into()))?;
            events.push(ProviderEvent::ToolCall(ToolCall {
                id: id.to_string(),
                name: name.to_string(),
                arguments: arguments.to_string(),
            }));
        }
    }

    if let Some(usage) = value.get("usage").filter(|u| !u.is_null()) {
        let input_tokens = usage
            .get("prompt_tokens")
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| LlmError::Malformed("usage.prompt_tokens missing or not u64".into()))?;
        let output_tokens = usage
            .get("completion_tokens")
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| {
                LlmError::Malformed("usage.completion_tokens missing or not u64".into())
            })?;
        events.push(ProviderEvent::Usage(Usage {
            input_tokens,
            output_tokens,
        }));
    }

    events.push(ProviderEvent::Done);
    Ok(events)
}

/// OpenAI-compatible request body (serde keeps the wire shape honest;
/// the estate's serde version is pinned at the workspace root).
#[derive(Debug, serde::Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: [Message<'a>; 1],
}

#[derive(Debug, serde::Serialize)]
struct Message<'a> {
    role: &'a str,
    content: &'a str,
}

/// The estate HTTP transport: fetch-kit's resilient client pointed at
/// an OpenAI-compatible endpoint.
#[derive(Clone, Debug)]
pub struct FetchTransport {
    client: fetch_kit::Client,
    endpoint: String,
}

impl FetchTransport {
    /// Build the adapter: `endpoint` is the full chat-completions URL
    /// (e.g. `https://provider.example/v1/chat/completions`); client
    /// defaults carry the estate retry/timeout/breaker posture.
    #[must_use]
    pub fn new(endpoint: impl Into<String>) -> Self {
        Self {
            client: fetch_kit::Client::default(),
            endpoint: endpoint.into(),
        }
    }

    /// Swap in a tuned client (auth headers, breaker thresholds).
    #[must_use]
    pub fn with_client(mut self, client: fetch_kit::Client) -> Self {
        self.client = client;
        self
    }
}

#[async_trait::async_trait]
impl Transport for FetchTransport {
    async fn complete(&self, request: &CompletionRequest) -> Result<Vec<ProviderEvent>, LlmError> {
        let body = ChatRequest {
            model: &request.model,
            messages: [Message {
                role: "user",
                content: &request.prompt,
            }],
        };
        let response: serde_json::Value = self
            .client
            .post_json(&self.endpoint, &body)
            .await
            .map_err(|e| LlmError::Transport(format!("{e}")))?;
        map_value(&response)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use crate::transport::CompletionRequest;

    const TEXT_RESPONSE: &str = r#"{
        "choices": [{"message": {"role": "assistant", "content": "hello"}}],
        "usage": {"prompt_tokens": 10, "completion_tokens": 3}
    }"#;

    const TOOL_RESPONSE: &str = r#"{
        "choices": [{"message": {"role": "assistant", "content": null,
            "tool_calls": [{"id": "t1", "type": "function",
                "function": {"name": "lookup", "arguments": "{\"q\":\"x\"}"}}]}}],
        "usage": {"prompt_tokens": 7, "completion_tokens": 0}
    }"#;

    /// REQ-LLM-006: text responses map to one delta + usage + done.
    #[test]
    fn maps_text_response_to_delta() {
        let events = map_response(TEXT_RESPONSE).expect("well-formed response");
        assert_eq!(events.len(), 3, "delta, usage, done");
        assert_eq!(events.first(), Some(&ProviderEvent::Delta("hello".into())));
        assert!(matches!(events.last(), Some(ProviderEvent::Done)));
    }

    /// REQ-LLM-006: null content with tool calls maps to a tool call,
    /// not a delta.
    #[test]
    fn maps_tool_calls_without_content() {
        let events = map_response(TOOL_RESPONSE).expect("well-formed response");
        assert_eq!(events.len(), 3, "tool call, usage, done");
        assert!(matches!(
            events.first(),
            Some(ProviderEvent::ToolCall(call)) if call.name == "lookup"
        ));
    }

    /// REQ-LLM-001: malformed provider output is a Malformed error at
    /// the seam, never a silent empty stream.
    #[test]
    fn rejects_malformed_output() {
        assert!(matches!(
            map_response("{not json"),
            Err(LlmError::Malformed(_))
        ));
        assert!(matches!(
            map_response(r#"{"choices": []}"#),
            Err(LlmError::Malformed(_))
        ));
        assert!(matches!(map_response("{}"), Err(LlmError::Malformed(_))));
    }

    /// REQ-LLM-006: the adapter is Transport; request bodies carry the
    /// model and prompt verbatim. Offline: nothing listens on port 1,
    /// and reqwest needs a real reactor, so this runs on tokio's test
    /// runtime; the adapter must surface the failure as
    /// `LlmError::Transport`, not panic.
    #[tokio::test]
    async fn adapter_surfaces_transport_failures() {
        let adapter = FetchTransport::new("http://127.0.0.1:1/v1/chat/completions");
        let request = CompletionRequest {
            model: "m".into(),
            prompt: "p".into(),
        };
        let result = adapter.complete(&request).await;
        assert!(matches!(result, Err(LlmError::Transport(_))));
    }
}
