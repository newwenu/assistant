// 参考: docs/store/I69a-agent-orchestration-base-spec.md §5.5 — `Orchestrator` 结构与控制表。
// 本文件只放字段与构造、控制块、`cancel_run` 入口；循环推进与台账迁移写分别属
// `drive.rs` / `transition.rs`。

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::event::{NoopEventSink, RunEvent, RunEventSink};
use crate::ledger::RunLedger;
use crate::model::WorkflowTemplate;
use crate::port::RunHost;
use crate::run::{transition_run, RunState};
use crate::schedule::Slot;
use crate::OrchestratorError;

/// 发起一次 run 的入参；`run_id` 由调用方生成，台账据此幂等键控。
#[derive(Debug, Clone)]
pub struct RunStartInput {
    pub run_id: String,
    pub template: WorkflowTemplate,
    pub origin_conversation_id: String,
    pub client_run_key: Option<String>,
    pub node_conversations: BTreeMap<String, String>,
    /// 并行上限；缺省取 [`crate::DEFAULT_MAX_PARALLEL`]，最小收敛为 1。
    pub max_parallel: Option<usize>,
}

/// 单条 run 的取消树控制块：`cancelled` 是 run → 节点 → turn 的幂等取消开关，
/// `running` 记录在跑节点槽位，供 `cancel_run` 精确定位要取消的会话。
pub(crate) struct RunControl {
    pub(crate) cancelled: AtomicBool,
    pub(crate) running: Mutex<Vec<Slot>>,
}

impl RunControl {
    pub(crate) fn new() -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            running: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn running_slots(&self) -> Vec<Slot> {
        self.running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub(crate) fn mark_running(&self, slot: Slot) {
        self.running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(slot);
    }

    pub(crate) fn forget_running(&self, node_id: &str) {
        self.running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|slot| slot.node_id != node_id);
    }

    pub(crate) fn take_running(&self) -> Vec<Slot> {
        let mut guard = self.running.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }
}

/// 编排器：只经端口接触宿主，全部业务逻辑在本层，命令层不得复述。
pub struct Orchestrator {
    pub(crate) host: Arc<dyn RunHost>,
    pub(crate) ledger: Arc<dyn RunLedger>,
    pub(crate) events: Arc<dyn RunEventSink>,
    pub(crate) controls: Mutex<BTreeMap<String, Arc<RunControl>>>,
}

impl Orchestrator {
    pub fn new(host: Arc<dyn RunHost>, ledger: Arc<dyn RunLedger>) -> Self {
        Self {
            host,
            ledger,
            events: Arc::new(NoopEventSink),
            controls: Mutex::new(BTreeMap::new()),
        }
    }

    pub fn with_events(mut self, events: Arc<dyn RunEventSink>) -> Self {
        self.events = events;
        self
    }

    pub(crate) fn control_for(&self, run_id: &str) -> Arc<RunControl> {
        let mut controls = self.controls.lock().unwrap_or_else(|e| e.into_inner());
        controls
            .entry(run_id.to_string())
            .or_insert_with(|| Arc::new(RunControl::new()))
            .clone()
    }

    pub(crate) fn drop_control(&self, run_id: &str) {
        self.controls
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(run_id);
    }

    /// run 级取消（§9.5）：取消全部在跑 turn，重复调用无副作用（幂等）。
    ///
    /// 先置取消开关，再逐个 `cancel_conversation`；run 终态由 run 循环收口，
    /// 这里只做即时兜底，保证「取消后 run 不再发起新节点」。
    pub fn cancel_run(&self, run_id: &str) -> Result<(), OrchestratorError> {
        let Some(mut run) = self.ledger.get_run(run_id)? else {
            return Ok(());
        };
        if run.state.is_terminal() {
            return Ok(());
        }

        let control = self.control_for(run_id);
        control.cancelled.store(true, Ordering::SeqCst);
        for slot in control.running_slots() {
            self.host.cancel_conversation(&slot.conversation_id);
        }

        let now = self.host.now_ms();
        run.reason = None;
        run.state = transition_run(run.state, RunState::Cancelled);
        run.updated_at = now;
        if run.finished_at.is_none() {
            run.finished_at = Some(now);
        }
        self.ledger.save_run(&run)?;
        self.events.publish(RunEvent::RunStateChanged {
            run_id: run.id.clone(),
            state: run.state,
            reason: run.reason.clone(),
            at: now,
        });
        Ok(())
    }
}
