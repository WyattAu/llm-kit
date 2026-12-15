#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "std"), no_std)]
//! Typed LLM provider interface (ADR-0038).
//!
//! One transport seam ([`transport::Transport`]), one normalized event
//! shape ([`event::ProviderEvent`]), usage accounting that feeds
//! `model-router` budgets. Vendor dialects never leak past this crate:
//! adapters map provider responses into the event shape at the seam,
//! and everything downstream is provider-agnostic (REQ-LLM-001).

extern crate alloc;

pub mod event;
pub mod transport;

#[cfg(feature = "fetch")]
pub mod adapter;

pub use event::{normalize, Normalized, ProviderEvent, ToolCall, Usage};
pub use transport::{CompletionRequest, FakeTransport, LlmError, Transport};

#[cfg(feature = "fetch")]
pub use adapter::{map_response, FetchTransport};
