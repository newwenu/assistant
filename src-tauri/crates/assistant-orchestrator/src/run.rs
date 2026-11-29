// 参考: docs/store/I69a-agent-orchestration-base-spec.md §8.2 — 状态闭集与迁移表。
// R0–R3 落串行 / 并行 / 取消所需迁移；R4 追加 run 的 waiting 往返与 `hitl` 节点的 waiting 两向，
// 非法迁移一律不得落地。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunState {
    Pending,
    Running,
    Waiting,
    Finished,
    Failed,
    Cancelled,
    Orphaned,
}

impl RunState {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            RunState::Finished | RunState::Failed | RunState::Cancelled | RunState::Orphaned
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeRunState {
    Pending,
    Running,
    Waiting,
    Finished,
    Failed,
    Cancelled,
    Skipped,
}

impl NodeRunState {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            NodeRunState::Finished
                | NodeRunState::Failed
                | NodeRunState::Cancelled
                | NodeRunState::Skipped
        )
    }
}

/// run 迁移表（§8.2）：`waiting` 表示「无节点可推进且存在 `hitl` 等待」，
/// gate 解决后可从 `waiting` 回到 `running`；终态不再迁移。
fn run_transition_allowed(from: RunState, to: RunState) -> bool {
    matches!(
        (from, to),
        (RunState::Pending, RunState::Running)
            | (RunState::Pending, RunState::Cancelled)
            | (RunState::Running, RunState::Waiting)
            | (RunState::Running, RunState::Finished)
            | (RunState::Running, RunState::Failed)
            | (RunState::Running, RunState::Cancelled)
            | (RunState::Running, RunState::Orphaned)
            | (RunState::Waiting, RunState::Running)
            | (RunState::Waiting, RunState::Failed)
            | (RunState::Waiting, RunState::Cancelled)
            | (RunState::Waiting, RunState::Orphaned)
    )
}

/// 节点迁移表（§8.2）：`hitl` 从 `pending` 直接进 `waiting`，不进入 `running`（INV5）。
/// `pending → failed` 只服务节点数超限：已激活却未发起的节点按 §9.6 置 `failed(node_limit)`。
fn node_transition_allowed(from: NodeRunState, to: NodeRunState) -> bool {
    matches!(
        (from, to),
        (NodeRunState::Pending, NodeRunState::Running)
            | (NodeRunState::Pending, NodeRunState::Waiting)
            | (NodeRunState::Pending, NodeRunState::Skipped)
            | (NodeRunState::Pending, NodeRunState::Failed)
            | (NodeRunState::Pending, NodeRunState::Cancelled)
            | (NodeRunState::Running, NodeRunState::Finished)
            | (NodeRunState::Running, NodeRunState::Failed)
            | (NodeRunState::Running, NodeRunState::Cancelled)
            | (NodeRunState::Waiting, NodeRunState::Finished)
            | (NodeRunState::Waiting, NodeRunState::Failed)
            | (NodeRunState::Waiting, NodeRunState::Cancelled)
    )
}

/// 非法迁移在测试构建下 panic，生产构建记 error 并保持原状态（失败不回灌）。
pub fn transition_run(from: RunState, to: RunState) -> RunState {
    if run_transition_allowed(from, to) {
        return to;
    }
    debug_assert!(false, "非法 run 状态迁移: {from:?} -> {to:?}");
    log::error!("非法 run 状态迁移: {from:?} -> {to:?}，保持原状态");
    from
}

/// 与 `transition_run` 同口径：非法迁移不落地，只降级自身视图。
pub fn transition_node(from: NodeRunState, to: NodeRunState) -> NodeRunState {
    if node_transition_allowed(from, to) {
        return to;
    }
    debug_assert!(false, "非法节点状态迁移: {from:?} -> {to:?}");
    log::error!("非法节点状态迁移: {from:?} -> {to:?}，保持原状态");
    from
}
