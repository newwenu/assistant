// 参考: docs/store/I69a-agent-orchestration-roadmap.md §4.4 — R3 退出条件①–⑥。
// 覆盖跨会话并行、会话互斥、冲突域、并行上限排队、条件边单分支、取消幂等。

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use assistant_orchestrator::{
    EdgeCondition, LaunchError, LaunchTurnSpec, MemoryLedger, NodeKind, NodeRunState, Orchestrator,
    RunHost, RunStartInput, RunState, StartedTurn, TurnNodeParams, TurnStatusTap, TurnTap,
    WorkflowEdge, WorkflowLayout, WorkflowNode, WorkflowTemplate, SCHEMA_VERSION,
};

/// 延迟宿主：发起后立即返回归属键，到点再回调终态，用来观测真实并行重叠。
struct DelayedHost {
    delay_ms: u64,
    clock: AtomicI64,
    counter: AtomicI64,
    active: Arc<AtomicI64>,
    max_active: Arc<AtomicI64>,
    launched: Mutex<Vec<String>>,
    workspaces: Mutex<BTreeMap<String, Option<String>>>,
}

impl DelayedHost {
    fn new(delay_ms: u64) -> Self {
        Self {
            delay_ms,
            clock: AtomicI64::new(0),
            counter: AtomicI64::new(0),
            active: Arc::new(AtomicI64::new(0)),
            max_active: Arc::new(AtomicI64::new(0)),
            launched: Mutex::new(Vec::new()),
            workspaces: Mutex::new(BTreeMap::new()),
        }
    }

    fn set_workspace(&self, conversation_id: &str, workspace: Option<&str>) {
        self.workspaces
            .lock()
            .unwrap()
            .insert(conversation_id.to_string(), workspace.map(str::to_string));
    }

    fn launched(&self) -> Vec<String> {
        self.launched.lock().unwrap().clone()
    }

    fn max_active(&self) -> i64 {
        self.max_active.load(Ordering::SeqCst)
    }
}

#[async_trait::async_trait]
impl RunHost for DelayedHost {
    fn now_ms(&self) -> i64 {
        self.clock.fetch_add(1, Ordering::SeqCst)
    }

    async fn launch_turn(&self, spec: LaunchTurnSpec) -> Result<StartedTurn, LaunchError> {
        let n = self.counter.fetch_add(1, Ordering::SeqCst) + 1;
        self.launched
            .lock()
            .unwrap()
            .push(spec.conversation_id.clone());

        let active = self.active.clone();
        let max_active = self.max_active.clone();
        let now = active.fetch_add(1, Ordering::SeqCst) + 1;
        max_active.fetch_max(now, Ordering::SeqCst);

        let fail = spec.content.contains("FAIL");
        let turn_id = format!("{}:{n}", spec.conversation_id);
        let tid = turn_id.clone();
        let tap = spec.tap;
        let delay = self.delay_ms;
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(delay)).await;
            active.fetch_sub(1, Ordering::SeqCst);
            let status = if fail {
                TurnStatusTap::Failed
            } else {
                TurnStatusTap::Completed
            };
            tap.on_terminated(&tid, status, None);
        });

        Ok(StartedTurn {
            turn_id,
            assistant_message_id: format!("m{n}"),
            turn_index: n,
        })
    }

    fn cancel_conversation(&self, _conversation_id: &str) {}

    fn is_conversation_busy(&self, _conversation_id: &str) -> bool {
        false
    }

    fn workspace_root(&self, conversation_id: &str) -> Option<String> {
        self.workspaces
            .lock()
            .unwrap()
            .get(conversation_id)
            .cloned()
            .flatten()
    }
}

/// 在跑 turn 的登记项：会话 id、turn id、宿主的终态回调。
type TapEntry = (String, String, Arc<dyn TurnTap>);

/// 挂起宿主：发起后不回调终态，只有 `cancel_conversation` 才把在跑 turn 判为取消。
struct HoldHost {
    clock: AtomicI64,
    counter: AtomicI64,
    launched: Mutex<Vec<String>>,
    taps: Mutex<Vec<TapEntry>>,
    cancelled: Mutex<Vec<String>>,
}

impl HoldHost {
    fn new() -> Self {
        Self {
            clock: AtomicI64::new(0),
            counter: AtomicI64::new(0),
            launched: Mutex::new(Vec::new()),
            taps: Mutex::new(Vec::new()),
            cancelled: Mutex::new(Vec::new()),
        }
    }

    fn launch_count(&self) -> usize {
        self.launched.lock().unwrap().len()
    }

    fn cancelled(&self) -> Vec<String> {
        self.cancelled.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl RunHost for HoldHost {
    fn now_ms(&self) -> i64 {
        self.clock.fetch_add(1, Ordering::SeqCst)
    }

    async fn launch_turn(&self, spec: LaunchTurnSpec) -> Result<StartedTurn, LaunchError> {
        let n = self.counter.fetch_add(1, Ordering::SeqCst) + 1;
        let conversation_id = spec.conversation_id.clone();
        let turn_id = format!("{conversation_id}:{n}");
        self.launched.lock().unwrap().push(conversation_id.clone());
        self.taps
            .lock()
            .unwrap()
            .push((conversation_id.clone(), turn_id.clone(), spec.tap));
        Ok(StartedTurn {
            turn_id,
            assistant_message_id: format!("m{n}"),
            turn_index: n,
        })
    }

    fn cancel_conversation(&self, conversation_id: &str) {
        self.cancelled
            .lock()
            .unwrap()
            .push(conversation_id.to_string());
        let mut taps = self.taps.lock().unwrap();
        let mut remaining = Vec::new();
        for (conversation, turn_id, tap) in taps.drain(..) {
            if conversation == conversation_id {
                tap.on_terminated(&turn_id, TurnStatusTap::Cancelled, None);
            } else {
                remaining.push((conversation, turn_id, tap));
            }
        }
        *taps = remaining;
    }

    fn is_conversation_busy(&self, _conversation_id: &str) -> bool {
        false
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

fn edge(from: &str, to: &str, condition: EdgeCondition) -> WorkflowEdge {
    WorkflowEdge {
        id: format!("{from}->{to}"),
        from: from.to_string(),
        to: to.to_string(),
        condition,
    }
}

fn template(nodes: Vec<WorkflowNode>, edges: Vec<WorkflowEdge>) -> WorkflowTemplate {
    WorkflowTemplate {
        id: "tpl".to_string(),
        name: "parallel".to_string(),
        version: SCHEMA_VERSION,
        nodes,
        edges,
        groups: Vec::new(),
        layout: WorkflowLayout::default(),
    }
}

fn input(
    template: WorkflowTemplate,
    bindings: &[(&str, &str)],
    max_parallel: Option<usize>,
) -> RunStartInput {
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
        max_parallel,
        wall_clock_ms: None,
        max_nodes: None,
    }
}

fn find<'a>(
    nodes: &'a [assistant_orchestrator::NodeRunRecord],
    id: &str,
) -> &'a assistant_orchestrator::NodeRunRecord {
    nodes
        .iter()
        .find(|rec| rec.node_id == id)
        .expect("节点行存在")
}

#[tokio::test]
async fn cross_conversation_nodes_run_in_parallel() {
    let host = Arc::new(DelayedHost::new(60));
    host.set_workspace("conv-a", Some("/ws/a"));
    host.set_workspace("conv-b", Some("/ws/b"));
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    let outcome = orchestrator
        .run(input(
            template(vec![node("a", "step a"), node("b", "step b")], Vec::new()),
            &[("a", "conv-a"), ("b", "conv-b")],
            None,
        ))
        .await
        .expect("并行 run 应成功");

    assert_eq!(outcome.run.state, RunState::Finished);
    assert_eq!(find(&outcome.nodes, "a").state, NodeRunState::Finished);
    assert_eq!(find(&outcome.nodes, "b").state, NodeRunState::Finished);
    assert_eq!(host.max_active(), 2, "两个不同会话的节点应真实重叠");
    assert_eq!(host.launched().len(), 2);
}

#[tokio::test]
async fn same_conversation_never_runs_two_turns_at_once() {
    let host = Arc::new(DelayedHost::new(40));
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    let outcome = orchestrator
        .run(input(
            template(vec![node("a", "step a"), node("b", "step b")], Vec::new()),
            &[("a", "conv-same"), ("b", "conv-same")],
            None,
        ))
        .await
        .expect("同会话 run 应串行完成");

    assert_eq!(outcome.run.state, RunState::Finished);
    assert_eq!(host.max_active(), 1, "同一会话不得并行出双 turn");
    assert_eq!(host.launched(), vec!["conv-same", "conv-same"]);
}

#[tokio::test]
async fn same_workspace_nodes_do_not_overlap() {
    let host = Arc::new(DelayedHost::new(40));
    host.set_workspace("conv-a", Some("/ws/shared"));
    host.set_workspace("conv-b", Some("/ws/shared"));
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    let outcome = orchestrator
        .run(input(
            template(vec![node("a", "step a"), node("b", "step b")], Vec::new()),
            &[("a", "conv-a"), ("b", "conv-b")],
            None,
        ))
        .await
        .expect("冲突域 run 应串行完成");

    assert_eq!(outcome.run.state, RunState::Finished);
    assert_eq!(host.max_active(), 1, "同工作区写节点不得并行");
}

#[tokio::test]
async fn max_parallel_caps_running_nodes_without_dropping() {
    let host = Arc::new(DelayedHost::new(40));
    host.set_workspace("conv-a", Some("/ws/a"));
    host.set_workspace("conv-b", Some("/ws/b"));
    host.set_workspace("conv-c", Some("/ws/c"));
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    let outcome = orchestrator
        .run(input(
            template(
                vec![
                    node("a", "step a"),
                    node("b", "step b"),
                    node("c", "step c"),
                ],
                Vec::new(),
            ),
            &[("a", "conv-a"), ("b", "conv-b"), ("c", "conv-c")],
            Some(2),
        ))
        .await
        .expect("并行上限 run 应完成");

    assert_eq!(outcome.run.state, RunState::Finished);
    assert!(host.max_active() <= 2, "在跑节点数不得超过并行上限");
    assert_eq!(host.launched().len(), 3, "超出上限的节点排队而非丢弃");
    for id in ["a", "b", "c"] {
        assert_eq!(find(&outcome.nodes, id).state, NodeRunState::Finished);
    }
}

#[tokio::test]
async fn condition_edge_activates_single_branch() {
    let host = Arc::new(DelayedHost::new(0));
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    let outcome = orchestrator
        .run(input(
            template(
                vec![
                    node("s", "step s"),
                    node("ok", "step ok"),
                    node("bad", "step bad"),
                ],
                vec![
                    edge("s", "ok", EdgeCondition::OnSuccess),
                    edge("s", "bad", EdgeCondition::OnFailure),
                ],
            ),
            &[],
            None,
        ))
        .await
        .expect("条件边 run 应完成");

    assert_eq!(outcome.run.state, RunState::Finished);
    assert_eq!(find(&outcome.nodes, "ok").state, NodeRunState::Finished);
    assert_eq!(find(&outcome.nodes, "bad").state, NodeRunState::Skipped);
    assert_eq!(
        find(&outcome.nodes, "bad").reason.as_deref(),
        Some("edge_not_active")
    );
    assert_eq!(host.launched().len(), 2, "跳过的分支不得发起 turn");
}

#[tokio::test]
async fn condition_edge_routes_to_failure_branch() {
    let host = Arc::new(DelayedHost::new(0));
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    let outcome = orchestrator
        .run(input(
            template(
                vec![
                    node("s", "FAIL s"),
                    node("ok", "step ok"),
                    node("bad", "step bad"),
                ],
                vec![
                    edge("s", "ok", EdgeCondition::OnSuccess),
                    edge("s", "bad", EdgeCondition::OnFailure),
                ],
            ),
            &[],
            None,
        ))
        .await
        .expect("失败分支 run 应完成");

    assert_eq!(outcome.run.state, RunState::Failed);
    assert_eq!(find(&outcome.nodes, "s").state, NodeRunState::Failed);
    assert_eq!(find(&outcome.nodes, "bad").state, NodeRunState::Finished);
    assert_eq!(find(&outcome.nodes, "ok").state, NodeRunState::Skipped);
    assert_eq!(host.launched().len(), 2);
}

#[tokio::test]
async fn cancel_run_stops_further_launches_and_is_idempotent() {
    let host = Arc::new(HoldHost::new());
    let orchestrator = Arc::new(Orchestrator::new(
        host.clone(),
        Arc::new(MemoryLedger::new()),
    ));

    let runner = orchestrator.clone();
    let handle = tokio::spawn(async move {
        runner
            .run(input(
                template(
                    vec![node("a", "step a"), node("b", "step b")],
                    vec![edge("a", "b", EdgeCondition::OnSuccess)],
                ),
                &[],
                None,
            ))
            .await
    });

    // 等第一个 turn 真正发起，再取消，避免与创建 run 的竞态。
    while host.launch_count() == 0 {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    orchestrator.cancel_run("run-1").expect("取消应成功");

    let outcome = handle
        .await
        .expect("run 任务不应 panic")
        .expect("取消应正常收口");
    assert_eq!(outcome.run.state, RunState::Cancelled);
    assert_eq!(find(&outcome.nodes, "a").state, NodeRunState::Cancelled);
    assert_eq!(find(&outcome.nodes, "b").state, NodeRunState::Cancelled);
    assert_eq!(host.launch_count(), 1, "取消后不得再发起新节点");
    assert_eq!(host.cancelled(), vec!["conv-origin".to_string()]);

    // 二次取消无副作用。
    orchestrator.cancel_run("run-1").expect("重复取消应幂等");
    assert_eq!(host.launch_count(), 1);
    assert_eq!(host.cancelled(), vec!["conv-origin".to_string()]);
}
