// 参考: docs/store/I69a-agent-orchestration-base-spec.md §9.1–§9.4 — 调度判定唯一实现。
// 就绪集合是纯派生量、不落库（§9.1）；本模块不触台账、不发起 turn，全部可单测。
// 并发键是台账的 `(run_id, node_id)`，本模块只按 `node_id` 排序以保证可复现（§9.2）。

use crate::ledger::NodeRunRecord;
use crate::model::{EdgeCondition, WorkflowEdge, WorkflowTemplate};
use crate::run::NodeRunState;

/// 单个 `pending` 节点的入边求值结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// 至少一条入边条件成立，或节点无入边（起始节点）
    Activate,
    /// 全部入边都不成立 → `skipped`（调度阻断，不是失败）
    Skip,
}

/// 条件边求值：只读源节点终态（§9.4 闭集）。
///
/// `always` 对任意终态成立；`onSuccess` 只认 `finished`；`onFailure` 只认 `failed`。
/// `cancelled` / `skipped` 源在两种具名条件下都不成立，取消因此不会顺流推进。
pub fn edge_holds(condition: EdgeCondition, source: NodeRunState) -> bool {
    match condition {
        EdgeCondition::Always => source.is_terminal(),
        EdgeCondition::OnSuccess => source == NodeRunState::Finished,
        EdgeCondition::OnFailure => source == NodeRunState::Failed,
    }
}

/// 本轮就绪推进结果：按模板声明顺序给出两组节点 id。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadySet {
    pub activate: Vec<String>,
    pub skip: Vec<String>,
}

impl ReadySet {
    pub fn is_empty(&self) -> bool {
        self.activate.is_empty() && self.skip.is_empty()
    }
}

/// 就绪集合推进（§9.1 判定顺序 1–3）：先收全部 `pending` 节点，
/// 入边未全部判定的跳过，判定完成的再按条件求值分成「激活」与「跳过」。
pub fn plan(template: &WorkflowTemplate, nodes: &[NodeRunRecord]) -> ReadySet {
    let mut ready = ReadySet::default();
    for node in &template.nodes {
        if state_of(nodes, &node.id) != Some(NodeRunState::Pending) {
            continue;
        }
        let incoming: Vec<&WorkflowEdge> = template
            .edges
            .iter()
            .filter(|edge| edge.to == node.id)
            .collect();
        // 入边源节点缺失按「已判定」：悬空边由保存期校验拒绝，调度层不据此死等。
        let decided = incoming.iter().all(|edge| {
            state_of(nodes, &edge.from)
                .map(NodeRunState::is_terminal)
                .unwrap_or(true)
        });
        if !decided {
            continue;
        }
        match verdict_of(&incoming, nodes) {
            Verdict::Activate => ready.activate.push(node.id.clone()),
            Verdict::Skip => ready.skip.push(node.id.clone()),
        }
    }
    ready
}

fn verdict_of(incoming: &[&WorkflowEdge], nodes: &[NodeRunRecord]) -> Verdict {
    // 起始节点（无入边）天然激活。
    if incoming.is_empty() {
        return Verdict::Activate;
    }
    let holds = incoming.iter().any(|edge| {
        state_of(nodes, &edge.from)
            .map(|source| edge_holds(edge.condition, source))
            .unwrap_or(false)
    });
    if holds {
        Verdict::Activate
    } else {
        Verdict::Skip
    }
}

/// 发起闸门用的节点槽位：会话互斥与冲突域都只看这两个字段（§9.2 / §9.3）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub node_id: String,
    pub conversation_id: String,
    pub workspace_root: Option<String>,
}

/// 发起闸门（§9.2）：会话互斥 → 冲突域 → 并行上限。
///
/// 按 `node_id` 稳定排序后依次尝试，任一约束不满足就留在就绪集合排队
/// （不丢节点、不标失败）；因此同一份输入永远得到同一份结果。
pub fn admit(candidates: &[Slot], running: &[Slot], max_parallel: usize) -> Vec<String> {
    let mut ordered: Vec<&Slot> = candidates.iter().collect();
    ordered.sort_by(|left, right| left.node_id.cmp(&right.node_id));

    let mut admitted: Vec<&Slot> = Vec::new();
    for slot in ordered {
        if running.len() + admitted.len() >= max_parallel {
            break;
        }
        // 会话互斥：同会话同时最多一个 running 节点（INV10），这里先于 `TurnTasks` 的兜底拒绝。
        if running
            .iter()
            .chain(admitted.iter().copied())
            .any(|other| other.conversation_id == slot.conversation_id)
        {
            continue;
        }
        // 冲突域：同工作区的两个 turn 节点都可能写，不得并行（§9.3）。
        if running
            .iter()
            .chain(admitted.iter().copied())
            .any(|other| same_domain(&other.workspace_root, &slot.workspace_root))
        {
            continue;
        }
        admitted.push(slot);
    }
    admitted
        .into_iter()
        .map(|slot| slot.node_id.clone())
        .collect()
}

/// `None` 视为独立域，不与任何节点冲突（§9.3）。
fn same_domain(left: &Option<String>, right: &Option<String>) -> bool {
    match (left, right) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

fn state_of(nodes: &[NodeRunRecord], node_id: &str) -> Option<NodeRunState> {
    nodes
        .iter()
        .find(|rec| rec.node_id == node_id)
        .map(|rec| rec.state)
}
