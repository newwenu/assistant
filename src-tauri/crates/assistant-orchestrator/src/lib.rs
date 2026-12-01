// 参考: docs/store/I69a-agent-orchestration-base-spec.md §5.5 — 纯门面：
// 只放 `mod` 声明、`pub use` 重导出、跨模块共享常量与 `OrchestratorError`。

mod compile;
mod drive;
mod event;
mod ledger;
mod model;
mod orchestrator;
mod port;
mod reconcile;
mod run;
mod schedule;
mod tap;
mod template_compat;
mod template_store;
mod transition;
mod validate;

pub use compile::{compile_turns, CompileError, CompiledTurn};
pub use drive::{RunDrive, RunOutcome, RunStarted};
pub use event::{NoopEventSink, RunEvent, RunEventSink};
pub use ledger::{LedgerError, MemoryLedger, NodeRunRecord, RunLedger, RunRecord, StorageLedger};
pub use model::{
    EdgeCondition, NodeKind, Position, TurnNodeParams, WorkflowEdge, WorkflowGroup, WorkflowLayout,
    WorkflowNode, WorkflowTemplate, SCHEMA_VERSION,
};
pub use orchestrator::{Orchestrator, RunBudgets, RunStartInput};
pub use port::{LaunchError, LaunchTurnSpec, RunHost, StartedTurn, TurnStatusTap, TurnTap};
pub use run::{transition_node, transition_run, NodeRunState, RunState};
pub use schedule::{admit, edge_holds, plan, ReadySet, Slot, Verdict};
pub use template_compat::{TemplateIncompatibility, TemplateSummary};
pub use template_store::{TemplateError, TemplateStore};
pub use validate::{
    load_template, validate, LoadError, ValidateError, ValidateErrorKind, VALIDATE_ERROR_KINDS,
};

/// 台账写失败时 run 的 `reason` 取值（失败矩阵 F7：只降级自身视图，不回灌 turn 终态）。
pub const LEDGER_REASON: &str = "ledger";

/// 条件边不成立时节点进入 `skipped` 的 `reason`（调度阻断，不是失败）。
pub const SKIP_REASON: &str = "edge_not_active";

/// 取消导致节点进入 `cancelled` 的 `reason`。
pub const CANCELLED_REASON: &str = "cancelled";

/// `hitl` 节点被 reject 时节点的 `reason`（§9.5）。
pub const REJECTED_REASON: &str = "rejected";

/// run 墙钟超限收口时 run 的 `reason`（§9.6）。
pub const TIMEOUT_REASON: &str = "timeout";

/// 节点数超限收口时 run / 未发起节点的 `reason`（§9.6）。
pub const NODE_LIMIT_REASON: &str = "node_limit";

/// `reconcile` 校正：消息 `failed` 的节点 `reason`（§8.7）。
pub const MESSAGE_FAILED_REASON: &str = "message_failed";

/// `reconcile` 校正：消息 `interrupted` 的节点 `reason`（§8.7）。
pub const INTERRUPTED_REASON: &str = "interrupted";

/// `reconcile` 校正：消息停在 `streaming` 但会话已空闲，节点 `reason`（§8.7）。
pub const ORPHANED_REASON: &str = "orphaned";

/// 并行上限缺省值（§9.2 / R3 退出条件⑥）。
pub const DEFAULT_MAX_PARALLEL: usize = 4;

#[derive(Debug, Clone, thiserror::Error)]
pub enum OrchestratorError {
    #[error("template {template_id} has no nodes")]
    EmptyTemplate { template_id: String },
    #[error("node {node_id} has no turn params")]
    MissingParams { node_id: String },
    #[error("node {node_id} kind {kind:?} is not supported in this wave")]
    UnsupportedNodeKind { node_id: String, kind: NodeKind },
    #[error("node binding references unknown node {node_id}")]
    UnknownNodeBinding { node_id: String },
    #[error("run stalled at node {node_id}")]
    Stalled { node_id: String },
    #[error("template failed validation ({} error(s))", .errors.len())]
    InvalidTemplate { errors: Vec<ValidateError> },
    #[error("run {run_id} not found")]
    RunNotFound { run_id: String },
    #[error("node {node_id} not found in this run")]
    NodeNotFound { node_id: String },
    #[error("node {node_id} is not waiting for a decision")]
    GateNotPending { node_id: String },
    #[error(transparent)]
    Ledger(#[from] LedgerError),
}
