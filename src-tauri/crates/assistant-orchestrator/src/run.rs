// 参考: docs/store/I69a-agent-orchestration-base-spec.md §9 — R0 只落串行所需迁移；
// 汇合 / 跳过 / 取消传播在 R1–R3 追加，非法迁移一律不得落地。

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

fn run_transition_allowed(from: RunState, to: RunState) -> bool {
    matches!(
        (from, to),
        (RunState::Pending, RunState::Running)
            | (RunState::Running, RunState::Finished)
            | (RunState::Running, RunState::Failed)
            | (RunState::Running, RunState::Cancelled)
    )
}

fn node_transition_allowed(from: NodeRunState, to: NodeRunState) -> bool {
    matches!(
        (from, to),
        (NodeRunState::Pending, NodeRunState::Running)
            | (NodeRunState::Pending, NodeRunState::Skipped)
            | (NodeRunState::Pending, NodeRunState::Cancelled)
            | (NodeRunState::Running, NodeRunState::Finished)
            | (NodeRunState::Running, NodeRunState::Failed)
            | (NodeRunState::Running, NodeRunState::Cancelled)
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
