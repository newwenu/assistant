// 参考: docs/store/I69a-agent-orchestration-base-spec.md §9.6 / §13 A23 / A24 — 预算闸门。
// A23：墙钟耗尽 → 在跑节点被取消、run 收口 `failed(timeout)`。
// A24：节点数超限 → 后续节点不再发起，run 收口 `failed(node_limit)`。

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use assistant_orchestrator::{
    EdgeCondition, LaunchError, LaunchTurnSpec, MemoryLedger, NodeKind, NodeRunState, Orchestrator,
    RunHost, RunStartInput, RunState, StartedTurn, TurnNodeParams, TurnStatusTap, TurnTap,
    WorkflowEdge, WorkflowLayout, WorkflowNode, WorkflowTemplate, NODE_LIMIT_REASON,
    SCHEMA_VERSION, TIMEOUT_REASON,
};

/// 挂起型宿主：发起后不回调终态，只有 `cancel_conversation` 才把在跑 turn 判为取消。
type TapEntry = (String, String, Arc<dyn TurnTap>);

struct HoldHost {
    clock: AtomicI64,
    counter: AtomicI64,
    taps: Mutex<Vec<TapEntry>>,
    cancelled: Mutex<Vec<String>>,
}

impl HoldHost {
    fn new() -> Self {
        Self {
            clock: AtomicI64::new(0),
            counter: AtomicI64::new(0),
            taps: Mutex::new(Vec::new()),
            cancelled: Mutex::new(Vec::new()),
        }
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
        self.taps
            .lock()
            .unwrap()
            .push((conversation_id, turn_id.clone(), spec.tap));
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

/// 立即完成型宿主：用来把节点数闸门与「墙钟」解耦，只观察发起次数。
#[derive(Default)]
struct InstantHost {
    clock: AtomicI64,
    counter: AtomicI64,
    launches: Mutex<Vec<String>>,
}

impl InstantHost {
    fn launches(&self) -> Vec<String> {
        self.launches.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl RunHost for InstantHost {
    fn now_ms(&self) -> i64 {
        self.clock.fetch_add(1, Ordering::SeqCst)
    }

    async fn launch_turn(&self, spec: LaunchTurnSpec) -> Result<StartedTurn, LaunchError> {
        let n = self.counter.fetch_add(1, Ordering::SeqCst) + 1;
        self.launches.lock().unwrap().push(spec.content.clone());
        let turn_id = format!("conv:{n}");
        spec.tap
            .on_terminated(&turn_id, TurnStatusTap::Completed, None);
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
        name: "budget".to_string(),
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

fn input(
    template: WorkflowTemplate,
    wall_clock_ms: Option<i64>,
    max_nodes: Option<usize>,
) -> RunStartInput {
    RunStartInput {
        run_id: "run-1".to_string(),
        template,
        origin_conversation_id: "conv-origin".to_string(),
        client_run_key: None,
        node_conversations: BTreeMap::new(),
        max_parallel: None,
        wall_clock_ms,
        max_nodes,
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
async fn a23_wall_clock_exhaustion_cancels_running_nodes_and_fails_run() {
    let host = Arc::new(HoldHost::new());
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    // 墙钟取 40ms：`now_ms` 每次 +1，`deadline` 只随发起时刻推移，测试等待时长可控。
    let outcome = orchestrator
        .run(input(chain(), Some(40), None))
        .await
        .expect("超限也必须正常收口而不是报错");

    assert_eq!(outcome.run.state, RunState::Failed);
    assert_eq!(outcome.run.reason.as_deref(), Some(TIMEOUT_REASON));
    assert!(outcome.run.finished_at.is_some());
    assert_eq!(
        find(&outcome.nodes, "a").state,
        NodeRunState::Cancelled,
        "在跑节点必须被取消"
    );
    assert_eq!(host.cancelled(), vec!["conv-origin"], "必须取消在跑会话");
}

#[tokio::test]
async fn a24_node_limit_fails_next_node_and_keeps_untouched_nodes_pending() {
    let host = Arc::new(InstantHost::default());
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    let outcome = orchestrator
        .run(input(chain(), None, Some(1)))
        .await
        .expect("超限也必须正常收口而不是报错");

    assert_eq!(outcome.run.state, RunState::Failed);
    assert_eq!(outcome.run.reason.as_deref(), Some(NODE_LIMIT_REASON));
    assert!(outcome.run.finished_at.is_some());

    assert_eq!(host.launches(), vec!["step a"], "超限后不得再发起新节点");
    assert_eq!(find(&outcome.nodes, "a").state, NodeRunState::Finished);
    assert_eq!(
        find(&outcome.nodes, "b").state,
        NodeRunState::Failed,
        "已激活未发起的节点置 failed(node_limit)"
    );
    assert_eq!(
        find(&outcome.nodes, "b").reason.as_deref(),
        Some(NODE_LIMIT_REASON)
    );
    assert_eq!(
        find(&outcome.nodes, "c").state,
        NodeRunState::Pending,
        "未激活节点保持 pending"
    );
}

#[tokio::test]
async fn a24_node_limit_counts_launched_nodes_only() {
    let host = Arc::new(InstantHost::default());
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    let outcome = orchestrator
        .run(input(chain(), None, Some(2)))
        .await
        .expect("超限也必须正常收口而不是报错");

    assert_eq!(outcome.run.state, RunState::Failed);
    assert_eq!(outcome.run.reason.as_deref(), Some(NODE_LIMIT_REASON));
    assert_eq!(host.launches(), vec!["step a", "step b"]);
    assert_eq!(find(&outcome.nodes, "a").state, NodeRunState::Finished);
    assert_eq!(find(&outcome.nodes, "b").state, NodeRunState::Finished);
    assert_eq!(find(&outcome.nodes, "c").state, NodeRunState::Failed);
    assert_eq!(
        find(&outcome.nodes, "c").reason.as_deref(),
        Some(NODE_LIMIT_REASON)
    );
}

#[tokio::test]
async fn unconfigured_budgets_do_not_gate_the_run() {
    let host = Arc::new(InstantHost::default());
    let orchestrator = Orchestrator::new(host.clone(), Arc::new(MemoryLedger::new()));

    let outcome = orchestrator
        .run(input(chain(), None, None))
        .await
        .expect("未配置预算应正常跑完");

    assert_eq!(outcome.run.state, RunState::Finished);
    assert_eq!(outcome.run.reason, None);
    assert_eq!(host.launches(), vec!["step a", "step b", "step c"]);
}
