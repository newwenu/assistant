// 参考: docs/store/I69a-agent-orchestration-base-spec.md §8.1 — 台账行结构。
// R0 落内存实现；R2 落 `StorageLedger`（`assistant-storage` 三表），
// `RunLedger` 签名不因落库而改变，编排层其余逻辑不感知实现差异。

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use assistant_storage::orchestration as store;
use assistant_storage::orchestration::{NodeRunRow, RunRow, SharedConn};
use serde::{Deserialize, Serialize};

use crate::model::NodeKind;
use crate::run::{NodeRunState, RunState};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRecord {
    pub id: String,
    pub template_id: String,
    pub template_version: i64,
    pub origin_conversation_id: String,
    pub client_run_key: Option<String>,
    pub state: RunState,
    pub reason: Option<String>,
    pub started_at: i64,
    pub updated_at: i64,
    pub finished_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeRunRecord {
    pub run_id: String,
    pub node_id: String,
    pub kind: NodeKind,
    /// run 内会话快照：模板不绑会话，发起时解析一次，后续模板编辑不影响已发起 run。
    pub conversation_id: Option<String>,
    /// 只在进程内把 tap 回调对回节点，不作审计依据（重启后可指向不存在的东西）。
    pub turn_id: Option<String>,
    /// 审计与 token 归因的唯一稳定键（数据库主键）。
    pub assistant_message_id: Option<String>,
    pub state: NodeRunState,
    pub attempt: i64,
    pub note: Option<String>,
    pub reason: Option<String>,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LedgerError {
    #[error("run {run_id} not found")]
    RunNotFound { run_id: String },
    #[error("ledger backend failure: {0}")]
    Backend(String),
}

/// 台账写入端口：实现方不得回灌错误到 turn 终态，只由编排层把自身视图降级。
pub trait RunLedger: Send + Sync {
    fn create_run(&self, run: &RunRecord) -> Result<(), LedgerError>;
    fn save_run(&self, run: &RunRecord) -> Result<(), LedgerError>;
    fn save_node_run(&self, node: &NodeRunRecord) -> Result<(), LedgerError>;
    fn get_run(&self, run_id: &str) -> Result<Option<RunRecord>, LedgerError>;
    fn list_node_runs(&self, run_id: &str) -> Result<Vec<NodeRunRecord>, LedgerError>;
    /// 过滤查询（wire `list_workflow_runs`）：`None` = 该条件不过滤，`limit` 由调用方收敛。
    fn list_runs(
        &self,
        template_id: Option<&str>,
        origin_conversation_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<RunRecord>, LedgerError>;
    /// 幂等键查既有 run（§8.3）：发起前置查，命中即不产生新 run。
    fn find_run_by_key(
        &self,
        template_id: &str,
        origin_conversation_id: &str,
        client_run_key: &str,
    ) -> Result<Option<RunRecord>, LedgerError>;
    /// 只读：`messages.status`（闭集 `streaming` / `completed` / `interrupted` / `failed`）。
    /// `reconcile` 的第二处事实来源（§8.7）；`None` = 消息行已删除或未知，校正按「未知」不动。
    fn message_status(&self, message_id: &str) -> Result<Option<String>, LedgerError>;
}

/// R0 内存台账：串行 run 的可验收实现，键控与将来 SQLite 版一致。
#[derive(Default)]
pub struct MemoryLedger {
    runs: Mutex<BTreeMap<String, RunRecord>>,
    nodes: Mutex<BTreeMap<(String, String), NodeRunRecord>>,
    statuses: Mutex<BTreeMap<String, String>>,
}

impl MemoryLedger {
    pub fn new() -> Self {
        Self::default()
    }

    /// 测试注入消息状态：`MemoryLedger` 没有 `messages` 表，`reconcile` 的读通道靠这里喂。
    pub fn set_message_status(&self, message_id: &str, status: &str) {
        self.statuses
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(message_id.to_string(), status.to_string());
    }

    fn runs(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, RunRecord>> {
        self.runs.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn nodes(&self) -> std::sync::MutexGuard<'_, BTreeMap<(String, String), NodeRunRecord>> {
        self.nodes.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl RunLedger for MemoryLedger {
    fn create_run(&self, run: &RunRecord) -> Result<(), LedgerError> {
        self.runs().insert(run.id.clone(), run.clone());
        Ok(())
    }

    fn save_run(&self, run: &RunRecord) -> Result<(), LedgerError> {
        let mut runs = self.runs();
        if !runs.contains_key(&run.id) {
            return Err(LedgerError::RunNotFound {
                run_id: run.id.clone(),
            });
        }
        runs.insert(run.id.clone(), run.clone());
        Ok(())
    }

    fn save_node_run(&self, node: &NodeRunRecord) -> Result<(), LedgerError> {
        self.nodes()
            .insert((node.run_id.clone(), node.node_id.clone()), node.clone());
        Ok(())
    }

    fn get_run(&self, run_id: &str) -> Result<Option<RunRecord>, LedgerError> {
        Ok(self.runs().get(run_id).cloned())
    }

    fn list_node_runs(&self, run_id: &str) -> Result<Vec<NodeRunRecord>, LedgerError> {
        Ok(self
            .nodes()
            .iter()
            .filter(|((id, _), _)| id == run_id)
            .map(|(_, rec)| rec.clone())
            .collect())
    }

    fn list_runs(
        &self,
        template_id: Option<&str>,
        origin_conversation_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<RunRecord>, LedgerError> {
        let mut runs: Vec<RunRecord> = self
            .runs()
            .values()
            .filter(|rec| template_id.is_none_or(|id| rec.template_id == id))
            .filter(|rec| origin_conversation_id.is_none_or(|id| rec.origin_conversation_id == id))
            .cloned()
            .collect();
        runs.sort_by(|a, b| {
            b.started_at
                .cmp(&a.started_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        runs.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        Ok(runs)
    }

    fn find_run_by_key(
        &self,
        template_id: &str,
        origin_conversation_id: &str,
        client_run_key: &str,
    ) -> Result<Option<RunRecord>, LedgerError> {
        Ok(self
            .runs()
            .values()
            .find(|rec| {
                rec.template_id == template_id
                    && rec.origin_conversation_id == origin_conversation_id
                    && rec.client_run_key.as_deref() == Some(client_run_key)
            })
            .cloned())
    }

    fn message_status(&self, message_id: &str) -> Result<Option<String>, LedgerError> {
        Ok(self
            .statuses
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(message_id)
            .cloned())
    }
}

/// 落库版台账：与 `MemoryLedger` 键控完全一致，只把行写进 `assistant-storage` 三表。
///
/// **时间列不由本实现取时钟**：`RunRecord` / `NodeRunRecord` 里的时间来自调用方的
/// `RunHost::now_ms()`（宿主单调毫秒，§9.6），这里只原样落库。唯一的例外是启动扫描
/// 补写 `finished_at`，它用本实例构造时的进程单调锚点（同样是 `Instant` 口径）。
pub struct StorageLedger {
    conn: SharedConn,
    started: Instant,
}

impl StorageLedger {
    pub fn new(conn: SharedConn) -> Self {
        Self {
            conn,
            started: Instant::now(),
        }
    }

    /// 进程单调毫秒：与 `RunHost::now_ms` 同口径（`Instant` 起点为进程启动期装配点）。
    pub fn now_ms(&self) -> i64 {
        self.started.elapsed().as_millis() as i64
    }

    /// 启动扫描收口（I69a §8.4 / A14）：活跃判定**只**来自调用方回调
    /// （宿主 `TurnTasks::is_busy`），本实现不读时间戳、不做周期轮询。
    pub fn recover_orphaned(
        &self,
        is_busy: &dyn Fn(&str) -> bool,
    ) -> Result<Vec<String>, LedgerError> {
        let now = self.now_ms();
        self.call(|conn| store::recover_orphaned(conn, now, is_busy))
    }

    /// 连接句柄：模板存储与台账共用同一份连接，不另开库。
    pub fn conn(&self) -> SharedConn {
        Arc::clone(&self.conn)
    }

    fn call<T>(&self, f: impl FnOnce(&store::Conn) -> Result<T, String>) -> Result<T, LedgerError> {
        store::with_conn(&self.conn, f).map_err(LedgerError::Backend)
    }
}

impl RunLedger for StorageLedger {
    fn create_run(&self, run: &RunRecord) -> Result<(), LedgerError> {
        let row = run_row(run);
        let stored = self.call(|conn| store::create_run(conn, &row))?;
        // 幂等键命中时存储层返回既有行（§8.3）：本次不产生新 run，但要让调用方
        // 在日志里看得到「这次发起被幂等吸收」。
        if stored.id != run.id {
            log::warn!("run {} 被幂等键吸收为既有 run {}", run.id, stored.id);
        }
        Ok(())
    }

    fn save_run(&self, run: &RunRecord) -> Result<(), LedgerError> {
        let row = run_row(run);
        let updated = self.call(|conn| store::save_run(conn, &row))?;
        if !updated {
            return Err(LedgerError::RunNotFound {
                run_id: run.id.clone(),
            });
        }
        Ok(())
    }

    fn save_node_run(&self, node: &NodeRunRecord) -> Result<(), LedgerError> {
        let row = node_row(node);
        self.call(|conn| store::save_node_run(conn, &row))
    }

    fn get_run(&self, run_id: &str) -> Result<Option<RunRecord>, LedgerError> {
        let row = self.call(|conn| store::get_run(conn, run_id))?;
        row.map(run_record).transpose()
    }

    fn list_node_runs(&self, run_id: &str) -> Result<Vec<NodeRunRecord>, LedgerError> {
        let rows = self.call(|conn| store::list_node_runs(conn, run_id))?;
        rows.into_iter().map(node_record).collect()
    }

    fn list_runs(
        &self,
        template_id: Option<&str>,
        origin_conversation_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<RunRecord>, LedgerError> {
        let rows =
            self.call(|conn| store::list_runs(conn, template_id, origin_conversation_id, limit))?;
        rows.into_iter().map(run_record).collect()
    }

    fn find_run_by_key(
        &self,
        template_id: &str,
        origin_conversation_id: &str,
        client_run_key: &str,
    ) -> Result<Option<RunRecord>, LedgerError> {
        let row = self.call(|conn| {
            store::find_run_by_key(
                conn,
                template_id,
                origin_conversation_id,
                Some(client_run_key),
            )
        })?;
        row.map(run_record).transpose()
    }

    fn message_status(&self, message_id: &str) -> Result<Option<String>, LedgerError> {
        self.call(|conn| {
            assistant_storage::conversations::msg_ops::get_message_status(conn, message_id)
        })
    }
}

fn run_row(rec: &RunRecord) -> RunRow {
    RunRow {
        id: rec.id.clone(),
        template_id: rec.template_id.clone(),
        template_version: rec.template_version,
        origin_conversation_id: rec.origin_conversation_id.clone(),
        client_run_key: rec.client_run_key.clone(),
        state: run_state_str(rec.state).to_string(),
        reason: rec.reason.clone(),
        started_at: rec.started_at,
        updated_at: rec.updated_at,
        finished_at: rec.finished_at,
    }
}

fn node_row(rec: &NodeRunRecord) -> NodeRunRow {
    NodeRunRow {
        run_id: rec.run_id.clone(),
        node_id: rec.node_id.clone(),
        kind: node_kind_str(rec.kind).to_string(),
        conversation_id: rec.conversation_id.clone(),
        turn_id: rec.turn_id.clone(),
        assistant_message_id: rec.assistant_message_id.clone(),
        state: node_state_str(rec.state).to_string(),
        attempt: rec.attempt,
        note: rec.note.clone(),
        reason: rec.reason.clone(),
        started_at: rec.started_at,
        finished_at: rec.finished_at,
    }
}

fn run_record(row: RunRow) -> Result<RunRecord, LedgerError> {
    Ok(RunRecord {
        id: row.id,
        template_id: row.template_id,
        template_version: row.template_version,
        origin_conversation_id: row.origin_conversation_id,
        client_run_key: row.client_run_key,
        state: parse_run_state(&row.state)?,
        reason: row.reason,
        started_at: row.started_at,
        updated_at: row.updated_at,
        finished_at: row.finished_at,
    })
}

fn node_record(row: NodeRunRow) -> Result<NodeRunRecord, LedgerError> {
    Ok(NodeRunRecord {
        run_id: row.run_id,
        node_id: row.node_id,
        kind: parse_node_kind(&row.kind)?,
        conversation_id: row.conversation_id,
        turn_id: row.turn_id,
        assistant_message_id: row.assistant_message_id,
        state: parse_node_state(&row.state)?,
        attempt: row.attempt,
        note: row.note,
        reason: row.reason,
        started_at: row.started_at,
        finished_at: row.finished_at,
    })
}

/// 落库串：与 serde `camelCase` 同名（闭集全是单词，camelCase 即小写），
/// 保证 wire 与库内文本同一份拼写，避免出现第三种写法。
fn run_state_str(state: RunState) -> &'static str {
    match state {
        RunState::Pending => "pending",
        RunState::Running => "running",
        RunState::Waiting => "waiting",
        RunState::Finished => "finished",
        RunState::Failed => "failed",
        RunState::Cancelled => "cancelled",
        RunState::Orphaned => "orphaned",
    }
}

fn node_state_str(state: NodeRunState) -> &'static str {
    match state {
        NodeRunState::Pending => "pending",
        NodeRunState::Running => "running",
        NodeRunState::Waiting => "waiting",
        NodeRunState::Finished => "finished",
        NodeRunState::Failed => "failed",
        NodeRunState::Cancelled => "cancelled",
        NodeRunState::Skipped => "skipped",
    }
}

fn node_kind_str(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Turn => "turn",
        NodeKind::Hitl => "hitl",
    }
}

fn parse_run_state(value: &str) -> Result<RunState, LedgerError> {
    match value {
        "pending" => Ok(RunState::Pending),
        "running" => Ok(RunState::Running),
        "waiting" => Ok(RunState::Waiting),
        "finished" => Ok(RunState::Finished),
        "failed" => Ok(RunState::Failed),
        "cancelled" => Ok(RunState::Cancelled),
        "orphaned" => Ok(RunState::Orphaned),
        other => Err(LedgerError::Backend(format!("unknown run state: {other}"))),
    }
}

fn parse_node_state(value: &str) -> Result<NodeRunState, LedgerError> {
    match value {
        "pending" => Ok(NodeRunState::Pending),
        "running" => Ok(NodeRunState::Running),
        "waiting" => Ok(NodeRunState::Waiting),
        "finished" => Ok(NodeRunState::Finished),
        "failed" => Ok(NodeRunState::Failed),
        "cancelled" => Ok(NodeRunState::Cancelled),
        "skipped" => Ok(NodeRunState::Skipped),
        other => Err(LedgerError::Backend(format!("unknown node state: {other}"))),
    }
}

fn parse_node_kind(value: &str) -> Result<NodeKind, LedgerError> {
    match value {
        "turn" => Ok(NodeKind::Turn),
        "hitl" => Ok(NodeKind::Hitl),
        other => Err(LedgerError::Backend(format!("unknown node kind: {other}"))),
    }
}
