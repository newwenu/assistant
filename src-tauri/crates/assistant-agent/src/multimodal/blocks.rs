/// 块读写只有一份实现，位于 `assistant_providers::types::message`；
/// 本模块仅作为 `multimodal` 内部的转发入口，避免各子模块直接依赖 providers。
pub(super) use assistant_providers::types::{blocks_of, set_blocks as apply_blocks};
