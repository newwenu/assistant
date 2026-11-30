//! 工具内部唯一标识的闭集。

/// 工具内部唯一标识（注册表键、白名单匹配、审批与审计）。
///
/// 模型可见调用名默认与它同名。字符串值是对外身份：改动等于同时破坏白名单、
/// 审计记录与前端审批表，故只允许在 `as_str` 里出现一次。
///
/// 真源地位：`ToolId::ALL` 是工具 id 的唯一清单，`src/types/tools.contract.ts`
/// 由它渲染（见 `src-tauri/tests/tool_id_bindings.rs`），前端不得另写一份。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ToolId {
    AskUser,
    Delete,
    Edit,
    FsLink,
    Glob,
    Grep,
    Ls,
    Mkdir,
    Move,
    Read,
    RequestTool,
    Shell,
    SuperEdit,
    SuperRead,
    Write,
}

impl ToolId {
    /// 全集（顺序即对外 id 顺序，也是生成物里条目的顺序）。
    ///
    /// 新增工具时必须在此登记，否则前端闭集静默缩小；漏登记由
    /// `approvalPresentation.test.ts` 的差集断言点名。
    pub const ALL: [Self; 15] = [
        Self::AskUser,
        Self::Delete,
        Self::Edit,
        Self::FsLink,
        Self::Glob,
        Self::Grep,
        Self::Ls,
        Self::Mkdir,
        Self::Move,
        Self::Read,
        Self::RequestTool,
        Self::Shell,
        Self::SuperEdit,
        Self::SuperRead,
        Self::Write,
    ];

    /// 变体序号，仅用于 `ToolId::ALL` 的完整性自检。
    ///
    /// 穷举 `match` 是这里的唯一目的：新增变体而漏改本函数会直接编译失败，
    /// 从而强制登记到 `ALL`；`ALL` 顺序与序号无关（生成物顺序取 `ALL`）。
    pub const fn ordinal(self) -> usize {
        match self {
            Self::AskUser => 0,
            Self::Delete => 1,
            Self::Edit => 2,
            Self::FsLink => 3,
            Self::Glob => 4,
            Self::Grep => 5,
            Self::Ls => 6,
            Self::Mkdir => 7,
            Self::Move => 8,
            Self::Read => 9,
            Self::RequestTool => 10,
            Self::Shell => 11,
            Self::SuperEdit => 12,
            Self::SuperRead => 13,
            Self::Write => 14,
        }
    }

    /// 对外 id 字面量。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AskUser => "ask_user",
            Self::Delete => "delete",
            Self::Edit => "edit",
            Self::FsLink => "fs_link",
            Self::Glob => "glob",
            Self::Grep => "grep",
            Self::Ls => "ls",
            Self::Mkdir => "mkdir",
            Self::Move => "move",
            Self::Read => "read",
            Self::RequestTool => "request_tool",
            Self::Shell => "shell",
            Self::SuperEdit => "super_edit",
            Self::SuperRead => "super_read",
            Self::Write => "write",
        }
    }
}

impl std::fmt::Display for ToolId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}
