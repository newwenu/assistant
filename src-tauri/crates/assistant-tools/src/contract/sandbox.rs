//! 隔离强度档位：`Tool` 契约与 `sandbox` 实现两侧都要用它，故归口 `contract`。

use serde::{Deserialize, Serialize};

/// 隔离强度档位。判据固定为维度集合（`missing`），不由后端自报。
///
/// `Serialize` / `Deserialize` 只服务审批键 JSON（`ApprovalScope::Command.enforcement`），
/// 与 `as_str()` 同形（`full` / `partial` / `none`）；不进 wire DTO。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SandboxEnforcement {
    /// `missing` 为空：四项维度全部系统强制。
    Full,
    /// 写边界与进程树均被强制，但至少缺 `FsRead` / `Network`。
    Partial,
    /// 不存在写边界。
    None,
}

impl SandboxEnforcement {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Partial => "partial",
            Self::None => "none",
        }
    }
}
