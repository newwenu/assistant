//! 受管目录的纯磁盘事实：命名空间拼法、整树统计、按龄回收与落盘引用（I61 / I73 / I77）。
//!
//! 只依赖 `std` 与 `contract::path`，不读 DB、不碰工具实现，故 `os`（索引统计）与
//! `runtime`（结果落盘 / 临时区回收）两侧都能直接复用，无需任一侧反向依赖另一侧。

use std::path::Path;

mod naming;
mod retention;
mod tree;

pub(crate) use naming::{result_file_name, safe_component, unique_prefix};
pub use naming::{scratch_root_for, session_namespace};

pub(crate) use tree::{dir_tree_stats, purge_tree_files};
pub use tree::{result_stats, DirStats, PurgeReport};

pub use retention::{
    cleanup_expired_results, collect_expired, delete_candidates, CleanupReport, DeleteReport,
    ExpiredCandidate,
};

/// 落盘结果的引用（I73）：`ToolResult::persisted` 与落盘接口共用，故归口 `contract`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedRef {
    /// 绝对路径：内部 IO、条目统计与测试都以它为入口（I73 §3.6 R4）。
    pub path: String,
    pub bytes: usize,
}

impl PersistedRef {
    /// 模型可见的引用（I73 §3.6 R1）：由 `path` 的文件名派生，不新增字段、不改落盘格式。
    ///
    /// 映射是结构性恒等式而非查表——落盘文件平铺在会话命名空间目录下，
    /// 因此 `tool_output_root.join(file_name)` 就是原路径（I73 §3.7）。
    pub fn model_ref(&self) -> String {
        let file_name = Path::new(&self.path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.clone());
        super::path::tool_output_ref(&file_name)
    }
}
