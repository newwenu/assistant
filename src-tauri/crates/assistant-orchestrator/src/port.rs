// 参考: docs/store/I69a-agent-orchestration-base-spec.md §5.2 — 控制端口。
// 编排层只经这两个端口接触宿主：发起 turn 与接收终态；turn 的唯一发射点仍在宿主 `start_turn`。

use std::sync::Arc;

use async_trait::async_trait;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnStatusTap {
    Completed,
    Cancelled,
    Failed,
    Interrupted,
}

/// 终态观察点：宿主在 `Terminated` 事件旁路里同步回调，实现方必须非阻塞、不得 panic。
pub trait TurnTap: Send + Sync {
    fn on_terminated(&self, turn_id: &str, status: TurnStatusTap, error: Option<&str>);
}

/// 一次 turn 的受理结果（归属键）：`turn_id` 只在进程内用于把回调对回节点，
/// 审计与 token 归因一律走 `assistant_message_id`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartedTurn {
    pub turn_id: String,
    pub assistant_message_id: String,
    /// 轮内序号；`0` = 无坐标（分支点位于存量行，与 `messages.iteration` 的哨兵同口径）。
    pub turn_index: i64,
}

/// 宿主发起 turn 的最小入参；工具装配与策略由宿主自行补齐，编排层不感知。
/// `tool_override` 为不透明 JSON（I90 §4 P7）：编排层只搬运，解码与收紧在宿主。
pub struct LaunchTurnSpec {
    pub conversation_id: String,
    pub content: String,
    pub mode_id: Option<String>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub tool_override: Option<serde_json::Value>,
    pub tap: Arc<dyn TurnTap>,
}

impl std::fmt::Debug for LaunchTurnSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LaunchTurnSpec")
            .field("conversation_id", &self.conversation_id)
            .field("content", &self.content)
            .field("mode_id", &self.mode_id)
            .field("provider_id", &self.provider_id)
            .field("model_id", &self.model_id)
            .field("tool_override", &self.tool_override)
            .finish_non_exhaustive()
    }
}

/// 发起失败分类：`SessionBusy` 对应失败矩阵 F1，其余为参数或存储问题。
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LaunchError {
    #[error("conversation is busy")]
    SessionBusy,
    #[error("invalid launch input")]
    InvalidInput,
    #[error("storage failure")]
    Storage,
}

impl LaunchError {
    /// 台账 `reason` 列取值（R2 起冻结），本层只提供标签、不写 wire。
    pub fn reason_label(self) -> &'static str {
        match self {
            LaunchError::SessionBusy => "busy",
            LaunchError::InvalidInput => "invalid_input",
            LaunchError::Storage => "storage",
        }
    }
}

#[async_trait]
pub trait RunHost: Send + Sync {
    fn now_ms(&self) -> i64;
    async fn launch_turn(&self, spec: LaunchTurnSpec) -> Result<StartedTurn, LaunchError>;
    fn cancel_conversation(&self, conversation_id: &str);
    fn is_conversation_busy(&self, conversation_id: &str) -> bool;
    fn workspace_root(&self, conversation_id: &str) -> Option<String>;
}
