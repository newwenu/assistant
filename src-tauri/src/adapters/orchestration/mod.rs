// 参考: docs/store/I69a-agent-orchestration-base-spec.md §5.5 / 项目拆分原则 —
// 本文件只放模块声明与重导出，不承载任何映射或实现。

mod event;
mod host;
mod input;
mod node;
mod run;
mod template;

pub use event::TauriRunEventSink;
pub use host::{TappedSink, TauriRunHost};
pub use input::{start_input, StartInputError};
pub use node::{node_tokens, to_node_run_dto};
pub use run::{to_run_dto, RunDtoContext};
pub use template::{from_save_input, issue_dto, to_summary_dto, to_template_dto};
