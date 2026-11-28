// 参考: docs/store/I69b-agent-orchestration-contract-spec.md §1.1 — 事件与台账同粒度键控。
// 节点级事件携带「台账迁移后的节点行快照」，适配层直接映射，不为发事件再读一次台账。

use crate::model::NodeKind;
use crate::run::{NodeRunState, RunState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunEvent {
    RunStateChanged {
        run_id: String,
        state: RunState,
        reason: Option<String>,
        at: i64,
    },
    NodeStateChanged {
        run_id: String,
        node_id: String,
        kind: NodeKind,
        state: NodeRunState,
        reason: Option<String>,
        turn_id: Option<String>,
        assistant_message_id: Option<String>,
        note: Option<String>,
        at: i64,
    },
}

pub trait RunEventSink: Send + Sync {
    fn publish(&self, event: RunEvent);
}

pub struct NoopEventSink;

impl RunEventSink for NoopEventSink {
    fn publish(&self, _event: RunEvent) {}
}
