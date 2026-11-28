// 参考: docs/store/I69b-agent-orchestration-contract-spec.md §2.3 #3 — 事件与台账同粒度键控。
// R0 只定义端口与事件值，不接 wire、不接宿主广播（R4 一次性接线）。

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
        state: NodeRunState,
        reason: Option<String>,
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
