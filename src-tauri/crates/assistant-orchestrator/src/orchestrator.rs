// 参考: docs/store/I69a-agent-orchestration-base-spec.md §5.5 / §9.6 — `Orchestrator` 结构与控制表。
// 本文件只放字段与构造、控制块、`cancel_run` / `resolve_gate` 入口；循环推进与台账迁移写分别属
// `drive.rs` / `transition.rs`。

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use tokio::sync::Notify;

use crate::event::{NoopEventSink, RunEvent, RunEventSink};
use crate::ledger::{NodeRunRecord, RunLedger, RunRecord};
use crate::model::WorkflowTemplate;
use crate::port::RunHost;
use crate::run::{transition_node, transition_run, NodeRunState, RunState};
use crate::schedule::Slot;
use crate::{OrchestratorError, REJECTED_REASON};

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
    /// run 墙钟上限（毫秒）；`None` = 未配置、不设闸门（INV11，不得用 `0` 表示无限）。
    pub wall_clock_ms: Option<i64>,
    /// 节点数上限（已发起过的节点数，含 `failed`、不含 `skipped`）；`None` = 未配置。
    pub max_nodes: Option<usize>,
}

/// 预算快照：只在进程内控制块持有、不落库；非本进程 / 已终态 run 回 `None`（§9.6）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RunBudgets {
    pub wall_clock_ms: Option<i64>,
    pub max_nodes: Option<usize>,
    pub max_parallel: Option<usize>,
}

/// 单条 run 的取消树控制块：`cancelled` 是 run → 节点 → turn 的幂等取消开关，
/// `running` 记录在跑节点槽位，供 `cancel_run` 精确定位要取消的会话。
pub(crate) struct RunControl {
    pub(crate) cancelled: AtomicBool,
    pub(crate) running: Mutex<Vec<Slot>>,
    /// 已发起过的节点数（含 `failed`，不含 `skipped` 与 `hitl`），节点数闸门的唯一口径。
    pub(crate) launched_nodes: AtomicUsize,
    /// 预算快照（`None` = 未配置）。
    pub(crate) budgets: RunBudgets,
    /// gate 唤醒通道：单值、多次 resolve 合并为一次重算（§9.7）。
    pub(crate) gate: Notify,
}

impl RunControl {
    pub(crate) fn new(budgets: RunBudgets) -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            running: Mutex::new(Vec::new()),
            launched_nodes: AtomicUsize::new(0),
            budgets,
            gate: Notify::new(),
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

    pub(crate) fn mark_launched(&self) {
        self.launched_nodes.fetch_add(1, Ordering::SeqCst);
    }

    pub(crate) fn launched(&self) -> usize {
        self.launched_nodes.load(Ordering::SeqCst)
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

    pub(crate) fn control_for(&self, run_id: &str, budgets: RunBudgets) -> Arc<RunControl> {
        let mut controls = self.controls.lock().unwrap_or_else(|e| e.into_inner());
        controls
            .entry(run_id.to_string())
            .or_insert_with(|| Arc::new(RunControl::new(budgets)))
            .clone()
    }

    /// 只在控制块存在时取：取消 / 唤醒不得为不存在的 run 造一个空控制块。
    pub(crate) fn control(&self, run_id: &str) -> Option<Arc<RunControl>> {
        self.controls
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(run_id)
            .cloned()
    }

    pub(crate) fn drop_control(&self, run_id: &str) {
        self.controls
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(run_id);
    }

    /// 预算读侧：`None` = 非本进程 / 已终态（控制块已收），前端渲染「未配置」（§9.6）。
    pub fn budgets(&self, run_id: &str) -> Option<RunBudgets> {
        self.control(run_id).map(|control| control.budgets)
    }

    /// 读时钟：命令层算 `elapsedMs`、写模板时间列必须与循环同一锚点（§2.5 时间纪律）。
    pub fn now_ms(&self) -> i64 {
        self.host.now_ms()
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

        let control = self.control_for(run_id, RunBudgets::default());
        control.cancelled.store(true, Ordering::SeqCst);
        for slot in control.running_slots() {
            self.host.cancel_conversation(&slot.conversation_id);
        }
        // 循环可能正停在 `waiting`（无在跑节点，等不到 turn 终态）：必须唤醒它收口。
        control.gate.notify_one();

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

    /// gate 解决（§9.5）：**只改台账**（`note` 列 + 节点终态），然后唤醒循环；
    /// 事件由循环在唤醒后补发（§9.7 单发射点）。重复解决已终态节点返回既有行，不二次改写。
    pub fn resolve_gate(
        &self,
        run_id: &str,
        node_id: &str,
        proceed: bool,
        note: Option<String>,
    ) -> Result<NodeRunRecord, OrchestratorError> {
        if self.ledger.get_run(run_id)?.is_none() {
            return Err(OrchestratorError::RunNotFound {
                run_id: run_id.to_string(),
            });
        }
        let Some(mut rec) = self
            .ledger
            .list_node_runs(run_id)?
            .into_iter()
            .find(|rec| rec.node_id == node_id)
        else {
            return Err(OrchestratorError::NodeNotFound {
                node_id: node_id.to_string(),
            });
        };
        if rec.state.is_terminal() {
            return Ok(rec);
        }
        if rec.state != NodeRunState::Waiting {
            return Err(OrchestratorError::GateNotPending {
                node_id: node_id.to_string(),
            });
        }

        rec.note = note;
        rec.state = transition_node(
            rec.state,
            if proceed {
                NodeRunState::Finished
            } else {
                NodeRunState::Failed
            },
        );
        rec.reason = if proceed {
            None
        } else {
            Some(REJECTED_REASON.to_string())
        };
        rec.finished_at = Some(self.host.now_ms());
        self.ledger.save_node_run(&rec)?;

        if let Some(control) = self.control(run_id) {
            control.gate.notify_one();
        }
        Ok(rec)
    }

    /// 单查（wire `get_workflow_run`）：不存在即 `RunNotFound`。
    pub fn get_run(&self, run_id: &str) -> Result<RunRecord, OrchestratorError> {
        self.ledger
            .get_run(run_id)?
            .ok_or_else(|| OrchestratorError::RunNotFound {
                run_id: run_id.to_string(),
            })
    }

    /// 过滤列表（wire `list_workflow_runs`）：过滤条件不校验存在性，未命中回空表。
    pub fn list_runs(
        &self,
        template_id: Option<&str>,
        origin_conversation_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<RunRecord>, OrchestratorError> {
        Ok(self
            .ledger
            .list_runs(template_id, origin_conversation_id, limit)?)
    }

    /// 列表快照（wire `list_workflow_runs` 的出参所需）：每条 run 连同节点行一次取齐，
    /// 避免命令层逐条再查 run 行。
    pub fn list_run_snapshots(
        &self,
        template_id: Option<&str>,
        origin_conversation_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<(RunRecord, Vec<NodeRunRecord>)>, OrchestratorError> {
        let runs = self.list_runs(template_id, origin_conversation_id, limit)?;
        runs.into_iter()
            .map(|run| {
                let nodes = self.ledger.list_node_runs(&run.id)?;
                Ok((run, nodes))
            })
            .collect()
    }

    /// run 与节点行的整体快照：run 不存在即 `RunNotFound`。
    pub fn snapshot(
        &self,
        run_id: &str,
    ) -> Result<(RunRecord, Vec<NodeRunRecord>), OrchestratorError> {
        let run = self.get_run(run_id)?;
        let nodes = self.ledger.list_node_runs(run_id)?;
        Ok((run, nodes))
    }

    /// 节点明细（wire `list_workflow_node_runs`）：run 不存在即 `RunNotFound`。
    pub fn node_runs(&self, run_id: &str) -> Result<Vec<NodeRunRecord>, OrchestratorError> {
        self.snapshot(run_id).map(|(_, nodes)| nodes)
    }
}
