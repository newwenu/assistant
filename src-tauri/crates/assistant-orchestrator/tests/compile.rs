// 参考: docs/store/I69a-agent-orchestration-base-spec.md §6.1 / §7.1 — 编译层（G6 / A8）：
// 合法模板按声明顺序编译出 `LaunchTurnSpec` 序列；`hitl` 节点不产生 turn，tap 只在运行期注入。

use std::collections::BTreeMap;
use std::sync::Arc;

use assistant_orchestrator::{
    compile_turns, CompileError, EdgeCondition, NodeKind, TurnNodeParams, TurnStatusTap, TurnTap,
    WorkflowEdge, WorkflowLayout, WorkflowNode, WorkflowTemplate, SCHEMA_VERSION,
};

struct NoopTap;

impl TurnTap for NoopTap {
    fn on_terminated(&self, _turn_id: &str, _status: TurnStatusTap, _error: Option<&str>) {}
}

fn turn_node(id: &str, content: &str) -> WorkflowNode {
    WorkflowNode {
        id: id.to_string(),
        kind: NodeKind::Turn,
        title: id.to_string(),
        params: Some(TurnNodeParams {
            content: content.to_string(),
            mode_id: Some("mode-1".to_string()),
            provider_id: None,
            model_id: None,
            tool_override: None,
        }),
        group_id: None,
    }
}

fn hitl_node(id: &str) -> WorkflowNode {
    WorkflowNode {
        id: id.to_string(),
        kind: NodeKind::Hitl,
        title: id.to_string(),
        params: None,
        group_id: None,
    }
}

fn edge(id: &str, from: &str, to: &str, condition: EdgeCondition) -> WorkflowEdge {
    WorkflowEdge {
        id: id.to_string(),
        from: from.to_string(),
        to: to.to_string(),
        condition,
    }
}

fn template(nodes: Vec<WorkflowNode>, edges: Vec<WorkflowEdge>) -> WorkflowTemplate {
    WorkflowTemplate {
        id: "tpl".to_string(),
        name: "tpl".to_string(),
        version: SCHEMA_VERSION,
        nodes,
        edges,
        groups: Vec::new(),
        layout: WorkflowLayout::default(),
    }
}

fn valid_template() -> WorkflowTemplate {
    template(
        vec![
            turn_node("a", "step a"),
            turn_node("b", "step b"),
            hitl_node("gate"),
        ],
        vec![
            edge("a-b", "a", "b", EdgeCondition::Always),
            edge("b-gate", "b", "gate", EdgeCondition::Always),
        ],
    )
}

#[test]
fn a8_valid_template_compiles_turn_specs_in_declaration_order() {
    let mut bindings = BTreeMap::new();
    bindings.insert("b".to_string(), "conv-b".to_string());

    let turns =
        compile_turns(&valid_template(), "conv-origin", &bindings).expect("合法模板应可编译");

    assert_eq!(turns.len(), 2, "hitl 节点不产生 turn");
    assert_eq!(turns[0].node_id, "a");
    assert_eq!(turns[0].conversation_id, "conv-origin");
    assert_eq!(turns[0].content, "step a");
    assert_eq!(turns[1].node_id, "b");
    assert_eq!(turns[1].conversation_id, "conv-b");
    assert_eq!(turns[1].content, "step b");

    let spec = turns[0].clone().into_spec(Arc::new(NoopTap));
    assert_eq!(spec.conversation_id, "conv-origin");
    assert_eq!(spec.content, "step a");
    assert_eq!(spec.mode_id.as_deref(), Some("mode-1"));
    assert_eq!(spec.provider_id, None);
    assert_eq!(spec.model_id, None);
}

#[test]
fn compile_rejects_turn_node_without_params() {
    let mut nodes = valid_template().nodes;
    nodes[0].params = None;

    let err = compile_turns(
        &template(nodes, Vec::new()),
        "conv-origin",
        &BTreeMap::new(),
    )
    .expect_err("缺参数应被拒");

    assert!(matches!(err, CompileError::MissingParams { node_id } if node_id == "a"));
}

#[test]
fn compile_rejects_unknown_node_binding() {
    let mut bindings = BTreeMap::new();
    bindings.insert("ghost".to_string(), "conv-x".to_string());

    let err =
        compile_turns(&valid_template(), "conv-origin", &bindings).expect_err("未知节点绑定应被拒");

    assert!(matches!(err, CompileError::UnknownNodeBinding { node_id } if node_id == "ghost"));
}

/// I90 §4 P7：覆盖是不透明 JSON，编译层只搬运、不改写、不丢弃（解码点唯一在宿主）。
#[test]
fn tool_override_is_forwarded_untouched_into_turn_spec() {
    let override_json = serde_json::json!({
        "maxToolTier": "os",
        "approvalLevel": "dangerous_only",
        "enabledTools": ["read_file"],
    });
    let mut node = turn_node("a", "step a");
    node.params.as_mut().unwrap().tool_override = Some(override_json.clone());

    let turns = compile_turns(
        &template(vec![node], Vec::new()),
        "conv-origin",
        &BTreeMap::new(),
    )
    .expect("合法模板应可编译");

    assert_eq!(turns[0].tool_override, Some(override_json.clone()));

    let spec = turns[0].clone().into_spec(Arc::new(NoopTap));
    assert_eq!(spec.tool_override, Some(override_json));
}
