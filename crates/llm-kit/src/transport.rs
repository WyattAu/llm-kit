//! The transport seam (REQ-LLM-003, io-lanes lane 3): IO behind one
//! trait. The fetch-kit adapter (January) and the in-memory
//! [`FakeTransport`] are structurally indistinguishable to callers, so
//! consumer tests run offline by construction.

use crate::event::ProviderEvent;
use alloc::string::String;
use alloc::vec::Vec;
use thiserror::Error;

/// Failures raised at the transport seam.
#[derive(Debug, Error)]
pub enum LlmError {
    /// The transport failed before or during the provider call.
    #[error("transport failure: {0}")]
    Transport(String),
    /// The provider stream violated the normalized shape.
    #[error("malformed event stream: {0}")]
    Malformed(String),
}

/// One completion request, provider-agnostic.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CompletionRequest {
    /// Provider/model identifier (routing stays in `model-router`).
    pub model: String,
    /// The prompt text.
    pub prompt: String,
}

/// The transport seam: one method until streaming lands (January MVP
/// adds the stream variant alongside; this signature never breaks
/// inside 0.MINOR per ADR-0041).
pub trait Transport: core::fmt::Debug {
    /// Run one completion and return the normalized event stream.
    ///
    /// # Errors
    /// [`LlmError::Transport`] on transport failure;
    /// [`LlmError::Malformed`] when the provider stream cannot be
    /// mapped to the normalized shape.
    fn complete(&self, request: &CompletionRequest) -> Result<Vec<ProviderEvent>, LlmError>;
}

/// In-memory transport for offline consumer tests (REQ-LLM-004):
/// returns a canned event stream for every request.
#[derive(Clone, Debug, Default)]
pub struct FakeTransport {
    /// The canned event stream every call returns.
    pub events: Vec<ProviderEvent>,
}

impl Transport for FakeTransport {
    fn complete(&self, _request: &CompletionRequest) -> Result<Vec<ProviderEvent>, LlmError> {
        Ok(self.events.clone())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use crate::event::{ProviderEvent, Usage};

    /// REQ-LLM-003: the seam is object-safe and swappable; callers
    /// cannot tell the fake from a real adapter.
    #[test]
    fn fake_roundtrip_is_provider_agnostic() {
        let transport = FakeTransport {
            events: vec![
                ProviderEvent::Delta("ok".into()),
                ProviderEvent::Usage(Usage {
                    input_tokens: 1,
                    output_tokens: 1,
                }),
                ProviderEvent::Done,
            ],
        };
        let request = CompletionRequest {
            model: "test-model".into(),
            prompt: "ping".into(),
        };
        let Ok(events) = transport.complete(&request) else {
            panic!("the fake transport never fails");
        };
        let normalized = crate::normalize(&events);
        assert_eq!(normalized.text, "ok");
        assert_eq!(
            normalized.usage.map(Usage::total),
            Some(2),
            "usage carried through the seam"
        );
    }

    /// REQ-LLM-004: the trait is object safe, so adapters compose
    /// behind `dyn Transport` (routing, retries, recording).
    #[test]
    fn transport_is_object_safe() {
        let transport: &dyn Transport = &FakeTransport::default();
        let request = CompletionRequest::default();
        assert!(transport.complete(&request).is_ok());
    }
}
