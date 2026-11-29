// 参考: docs/store/I69a-agent-orchestration-base-spec.md §5.4 — 命令层按域分文件。
// 本文件只放模块声明与重导出，不承载任何命令体，也不放集中错误映射（§2.3 落在各命令文件内）。
// 用 glob 重导出：`#[tauri::command]` 会同时生成 `__cmd__*` 名称宏，
// 逐个点名会漏掉它们，`generate_handler!` 便解析不到 `cmd::__cmd__*`。

mod node;
mod origin;
mod reconcile;
mod run;
mod template;

pub use node::*;
pub use origin::*;
pub use reconcile::*;
pub use run::*;
pub use template::*;
