// 参考: docs/store/I69-agent-orchestration-roadmap.md R0 退出条件 — 串行 run 跑完、
// 归属键回传、失败即收口。宿主用假实现，验证编排层不依赖任何宿主能力。

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use assistant_orchestrator::{
    EdgeCondition, LaunchError, LaunchTurnSpec, LedgerError, MemoryLedger, NodeKind, NodeRunState,
    Orchestrator, RunHost, RunLedger, RunStartInput, RunState, StartedTurn, TurnNodeParams,
    TurnStatusTap, WorkflowEdge, WorkflowLayout, WorkflowNode, WorkflowTemplate, SCHEMA_VERSION,
};

#[derive(Default)]
struct FakeHost {
    clock: AtomicI64,
    counter: AtomicI64,
    busy: Mutex<Vec<String>>,
    launches: Mutex<Vec<(String, String)>>,
}

impl FakeHost {
    fn set_busy(&self, conversation_id: &str) {
        self.busy.lock().unwrap().push(conversation_id.to_string());
    }

    fn launches(&self) -> Vec<(String, String)> {
        self.launches.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl RunHost for FakeHost {
    fn now_ms(&self) -> i64 {
        self.clock.fetch_add(1, Ordering::SeqCst)
    }

    async fn launch_turn(&self, spec: LaunchTurnSpec) -> Result<StartedTurn, LaunchError> {
        if self.is_conversation_busy(&spec.conversation_id) {
            return Err(LaunchError::SessionBusy);
        }
        let n = self.counter.fetch_add(1, Ordering::SeqCst) + 1;
        self.launches
            .lock()
            .unwrap()
            .push((spec.conversation_id.clone(), spec.content.clone()));

        let turn_id = format!("{}:{n}", spec.conversation_id);
        let status = if spec.content.contains("FAIL") {
            TurnStatusTap::Failed
        } else {
            TurnStatusTap::Completed
        };
        spec.tap.on_terminated(&turn_id, status, None);
        Ok(StartedTurn {
            turn_id,
            assistant_message_id: format!("m{n}"),
            turn_index: n,
        })
    }

    fn cancel_conversation(&self, _conversation_id: &str) {}

    fn is_conversation_busy(&self, conversation_id: &str) -> bool {
        self.busy
            .lock()
            .unwrap()
            .iter()
            .any(|id| id == conversation_id)
    }

    fn workspace_root(&self, _conversation_id: &str) -> Option<String> {
        Some("/ws".to_string())
    }
}

fn node(id: &str, content: &str) -> WorkflowNode {
    WorkflowNode {
        id: id.to_string(),
        kind: NodeKind::Turn,
        title: id.to_string(),
        params: Some(TurnNodeParams {
            content: content.to_string(),
            mode_id: None,
            provider_id: None,
            model_id: None,
            tool_override: None,
        }),
        group_id: None,
    }
}

fn edge(from: &str, to: &str) -> WorkflowEdge {
    WorkflowEdge {
        id: format!("{from}->{to}"),
        from: from.to_string(),
        to: to.to_string(),
        condition: EdgeCondition::OnSuccess,
    }
}

fn chain() -> WorkflowTemplate {
    WorkflowTemplate {
        id: "tpl".to_string(),
        name: "serial".to_string(),
        version: SCHEMA_VERSION,
        nodes: vec![
            node("a", "step a"),
            node("b", "step b"),
            node("c", "step c"),
        ],
        edges: vec![edge("a", "b"), edge("b", "c")],
        groups: Vec::new(),
        layout: WorkflowLayout::default(),
    }
}

fn input(template: WorkflowTemplate, bindings: &[(&str, &str)]) -> RunStartInput {
    let mut node_conversations = BTreeMap::new();
    for (node_id, conversation_id) in bindings {
        node_conversations.insert(node_id.to_string(), conversation_id.to_string());
    }
    RunStartInput {
        run_id: "run-1".to_string(),
        template,
        origin_conversation_id: "conv-origin".to_string(),
        client_run_key: None,
        node_conversations,
        max_parallel: None,
        wall_clock_ms: None,
        max_nodes: None,
    }
}

#[tokio::test]
async fn serial_chain_runs_to_finished_in_declaration_order() {
    let host = Arc::new(FakeHost::default());
    let ledger = Arc::new(MemoryLedger::new());
    let orchestrator = Orchestrator::new(host.clone(), ledger.clone());

    let outcome = orchestrator
        .run(input(chain(), &[]))
        .await
        .expect("run 应成功");

    assert_eq!(outcome.run.state, RunState::Finished);
    assert!(outcome.run.finished_at.is_some());
    assert_eq!(outcome.nodes.len(), 3);
    for rec in &outcome.nodes {
        assert_eq!(rec.state, NodeRunState::Finished);
        assert_eq!(rec.conversation_id.as_deref(), Some("conv-origin"));
        assert_eq!(rec.attempt, 1);
        assert!(rec.turn_id.is_some());
        assert!(rec.assistant_message_id.is_some());
    }

    let launches = host.launches();
    assert_eq!(
        launches
            .iter()
            .map(|(_, content)| content.as_str())
            .collect::<Vec<_>>(),
        vec!["step a", "step b", "step c"]
    );

    let saved = ledger.get_run("run-1").unwrap().expect("run 应落台账");
    assert_eq!(saved.state, RunState::Finished);
    let rows = ledger.list_node_runs("run-1").unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|rec| rec.state == NodeRunState::Finished));
}

#[tokio::test]
async fn node_binding_overrides_origin_conversation() {
    let host = Arc::new(FakeHost::default());
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    let outcome = orchestrator
        .run(input(chain(), &[("b", "conv-b")]))
        .await
        .expect("run 应成功");

    assert_eq!(outcome.run.state, RunState::Finished);
    assert_eq!(
        host.launches()
            .into_iter()
            .map(|(conversation_id, _)| conversation_id)
            .collect::<Vec<_>>(),
        vec!["conv-origin", "conv-b", "conv-origin"]
    );
}

#[tokio::test]
async fn failed_node_stops_serial_run() {
    let host = Arc::new(FakeHost::default());
    let mut template = chain();
    template.nodes[1].params.as_mut().unwrap().content = "FAIL b".to_string();
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    let outcome = orchestrator
        .run(input(template, &[]))
        .await
        .expect("run 应成功收口");

    assert_eq!(outcome.run.state, RunState::Failed);
    assert_eq!(outcome.nodes[0].state, NodeRunState::Finished);
    assert_eq!(outcome.nodes[1].state, NodeRunState::Failed);
    assert_eq!(outcome.nodes[2].state, NodeRunState::Skipped);
    assert_eq!(host.launches().len(), 2);
}

#[tokio::test]
async fn busy_conversation_fails_node_with_busy_reason() {
    let host = Arc::new(FakeHost::default());
    host.set_busy("conv-origin");
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    let outcome = orchestrator
        .run(input(chain(), &[]))
        .await
        .expect("run 应成功收口");

    assert_eq!(outcome.run.state, RunState::Failed);
    assert_eq!(outcome.nodes[0].state, NodeRunState::Failed);
    assert_eq!(outcome.nodes[0].reason.as_deref(), Some("busy"));
    assert!(outcome.nodes[0].turn_id.is_none());
}

#[tokio::test]
async fn unknown_node_binding_is_rejected_before_launch() {
    let host = Arc::new(FakeHost::default());
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    let err = orchestrator
        .run(input(chain(), &[("nope", "conv-x")]))
        .await
        .expect_err("未知节点绑定应被拒");

    assert!(err.to_string().contains("nope"));
    assert!(host.launches().is_empty());
}

#[tokio::test]
async fn cycle_template_is_rejected_before_launch() {
    let host = Arc::new(FakeHost::default());
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    let mut template = chain();
    template.edges.push(edge("c", "a"));

    let err = orchestrator
        .run(input(template, &[]))
        .await
        .expect_err("带环模板不得进入发起阶段");

    assert!(err.to_string().contains("validation"), "实际错误: {err}");
    assert!(host.launches().is_empty());
}

/// 台账写失败只在台账层收口：run 置 failed(ledger)，已启动的 turn 不被改写、不被回滚（A16）。
struct FailingLedger {
    inner: MemoryLedger,
    node_saves: AtomicI64,
    fail_after: i64,
}

impl FailingLedger {
    fn fail_node_save_after(fail_after: i64) -> Self {
        Self {
            inner: MemoryLedger::new(),
            node_saves: AtomicI64::new(0),
            fail_after,
        }
    }
}

impl RunLedger for FailingLedger {
    fn create_run(&self, run: &assistant_orchestrator::RunRecord) -> Result<(), LedgerError> {
        self.inner.create_run(run)
    }

    fn save_run(&self, run: &assistant_orchestrator::RunRecord) -> Result<(), LedgerError> {
        self.inner.save_run(run)
    }

    fn get_run(
        &self,
        run_id: &str,
    ) -> Result<Option<assistant_orchestrator::RunRecord>, LedgerError> {
        self.inner.get_run(run_id)
    }

    fn save_node_run(
        &self,
        node: &assistant_orchestrator::NodeRunRecord,
    ) -> Result<(), LedgerError> {
        let n = self.node_saves.fetch_add(1, Ordering::SeqCst) + 1;
        if n > self.fail_after {
            return Err(LedgerError::Backend("disk full".to_string()));
        }
        self.inner.save_node_run(node)
    }

    fn list_node_runs(
        &self,
        run_id: &str,
    ) -> Result<Vec<assistant_orchestrator::NodeRunRecord>, LedgerError> {
        self.inner.list_node_runs(run_id)
    }

    fn list_runs(
        &self,
        template_id: Option<&str>,
        origin_conversation_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<assistant_orchestrator::RunRecord>, LedgerError> {
        self.inner
            .list_runs(template_id, origin_conversation_id, limit)
    }

    fn find_run_by_key(
        &self,
        template_id: &str,
        origin_conversation_id: &str,
        client_run_key: &str,
    ) -> Result<Option<assistant_orchestrator::RunRecord>, LedgerError> {
        self.inner
            .find_run_by_key(template_id, origin_conversation_id, client_run_key)
    }

    fn message_status(&self, message_id: &str) -> Result<Option<String>, LedgerError> {
        self.inner.message_status(message_id)
    }
}

#[tokio::test]
async fn ledger_write_failure_marks_run_failed_without_touching_turn() {
    let host = Arc::new(FakeHost::default());
    // 3 条 pending + 1 条 running 写入成功，第一条终态写入失败。
    let ledger = Arc::new(FailingLedger::fail_node_save_after(4));
    let orchestrator = Orchestrator::new(host.clone(), ledger.clone());

    let outcome = orchestrator
        .run(input(chain(), &[]))
        .await
        .expect("台账失败不应把发起整体判为错误");

    assert_eq!(outcome.run.state, RunState::Failed);
    assert_eq!(outcome.run.reason.as_deref(), Some("ledger"));
    assert_eq!(
        host.launches().len(),
        1,
        "已启动的 turn 不得因台账失败被重放或取消"
    );

    let saved = ledger.get_run("run-1").unwrap().expect("run 应落台账");
    assert_eq!(saved.state, RunState::Failed);
    assert_eq!(saved.reason.as_deref(), Some("ledger"));
    assert_eq!(
        ledger.list_node_runs("run-1").unwrap().len(),
        3,
        "节点行保留最后一次成功写入的形态，不做回滚"
    );
}
