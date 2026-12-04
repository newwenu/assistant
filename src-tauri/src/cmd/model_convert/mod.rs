// 参考: I95-model-convert-spec.md §5.3 — 事件名与发射点都在特性目录内，core 事件表零改动

mod convert;
mod inspect;

pub use convert::*;
pub use inspect::*;

/// 进度事件：节流后推送（§5.3）。发射点在 B4 作业槽接入，P1 只登记名字。
#[allow(dead_code)]
pub const MODEL_CONVERT_PROGRESS: &str = "model_convert:progress";

/// 状态事件：`running` / `cancelling` / 终态（§5.3）。发射点在 B4 作业槽接入。
#[allow(dead_code)]
pub const MODEL_CONVERT_STATE: &str = "model_convert:state";
