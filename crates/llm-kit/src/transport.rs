//! The transport seam (REQ-LLM-003, io-lanes lane 3): IO behind one
//! async trait. The fetch-kit adapter (behind the `fetch` feature) and
//! the in-memory [`FakeTransport`] are structurally indistinguishable
//! to callers, so consumer tests run offline by construction. The
//! trait is async from day one (ADR-0038 streaming-first): making it
//! sync now and async later would break every consumer inside 0.x,
//! which is exactly what ADR-0041 forbids.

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

/// The transport seam: one async method (`#[async_trait]` keeps
/// `dyn Transport` object-safe for routing, retries, recording).
#[async_trait::async_trait]
pub trait Transport: core::fmt::Debug + Send + Sync {
    /// Run one completion and return the normalized event stream.
    ///
    /// # Errors
    /// [`LlmError::Transport`] on transport failure;
    /// [`LlmError::Malformed`] when the provider stream cannot be
    /// mapped to the normalized shape.
    async fn complete(&self, request: &CompletionRequest) -> Result<Vec<ProviderEvent>, LlmError>;
}

/// In-memory transport for offline consumer tests (REQ-LLM-004):
/// returns a canned event stream for every request.
#[derive(Clone, Debug, Default)]
pub struct FakeTransport {
    /// The canned event stream every call returns.
    pub events: Vec<ProviderEvent>,
}

#[async_trait::async_trait]
impl Transport for FakeTransport {
    async fn complete(&self, _request: &CompletionRequest) -> Result<Vec<ProviderEvent>, LlmError> {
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
        let events = futures::executor::block_on(transport.complete(&request))
            .expect("the fake transport never fails");
        let normalized = crate::normalize(&events);
        assert_eq!(normalized.text, "ok");
        assert_eq!(normalized.usage.expect("carried").total(), 2);
    }

    /// REQ-LLM-004: the trait is object safe, so adapters compose
    /// behind `dyn Transport` (routing, retries, recording).
    #[test]
    fn transport_is_object_safe() {
        let transport: &dyn Transport = &FakeTransport::default();
        let request = CompletionRequest::default();
        let result = futures::executor::block_on(transport.complete(&request));
        assert!(result.is_ok());
    }
}
