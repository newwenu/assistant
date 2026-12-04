pub mod anthropic;
pub mod base;
pub mod capability;
pub mod client;
mod core_bridge;
pub use core_bridge::{
    chat_delta_to_events, chat_message_to_core, core_to_chat_message, failure_to_provider_error,
    finish_event, finish_to_str, normalize_chat_message, project_stream_event, retry_event,
    unified_responses_to_events, unified_usage_to_core, usage_to_dto, StreamEventPayload,
};
pub mod diagnostics;
mod dto_bridge;
pub mod gemini;
pub mod model_catalog;
pub mod openai;
pub mod sse_log;
pub mod stream;
pub mod trace;
pub mod types;
pub mod vision;
