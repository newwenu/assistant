// 参考: docs/store/I69a-agent-orchestration-base-spec.md §6.3 / §13 —
// 保存期校验验收：A7 十类非法、A9 环不进运行期、A10 layout 不影响语义、
// A11 未知类别不降级、A30 环与悬空边不串类、A31 条件与类别相容表、A32 版本门禁。

use std::collections::{HashMap, HashSet};

use assistant_orchestrator::{
    load_template, validate, EdgeCondition, LoadError, NodeKind, Position, TurnNodeParams,
    ValidateError, ValidateErrorKind, WorkflowEdge, WorkflowGroup, WorkflowLayout, WorkflowNode,
    WorkflowTemplate, SCHEMA_VERSION, VALIDATE_ERROR_KINDS,
};

fn turn_node(id: &str) -> WorkflowNode {
    WorkflowNode {
        id: id.to_string(),
        kind: NodeKind::Turn,
        title: id.to_string(),
        params: Some(TurnNodeParams {
            content: format!("step {id}"),
            mode_id: None,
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

fn always(from: &str, to: &str) -> WorkflowEdge {
    edge(&format!("{from}->{to}"), from, to, EdgeCondition::Always)
}

fn group(id: &str, title: &str, node_ids: &[&str]) -> WorkflowGroup {
    WorkflowGroup {
        id: id.to_string(),
        title: title.to_string(),
        node_ids: node_ids.iter().map(|id| id.to_string()).collect(),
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

fn kinds(errors: &[ValidateError]) -> Vec<ValidateErrorKind> {
    errors.iter().map(|err| err.kind).collect()
}

fn only_kind(errors: &[ValidateError], kind: ValidateErrorKind) -> bool {
    errors.len() == 1 && errors[0].kind == kind
}

#[test]
fn validate_error_kinds_are_closed_set_of_ten() {
    assert_eq!(VALIDATE_ERROR_KINDS.len(), 10);
    let unique: HashSet<ValidateErrorKind> = VALIDATE_ERROR_KINDS.iter().copied().collect();
    assert_eq!(unique.len(), 10, "非法类不得重复");
}

#[test]
fn a7_duplicate_node_id_is_rejected_with_node_id() {
    let errors = validate(&template(
        vec![turn_node("a"), turn_node("a"), turn_node("b")],
        Vec::new(),
    ))
    .expect_err("重复 node id 应被拒");

    assert!(only_kind(&errors, ValidateErrorKind::DuplicateId));
    assert_eq!(errors[0].node_id.as_deref(), Some("a"));
}

#[test]
fn a7_duplicate_edge_id_is_rejected_with_edge_id() {
    let mut edges = vec![always("a", "b")];
    edges.push(always("a", "b"));

    let errors = validate(&template(vec![turn_node("a"), turn_node("b")], edges))
        .expect_err("重复 edge id 应被拒");

    assert!(only_kind(&errors, ValidateErrorKind::DuplicateId));
    assert_eq!(errors[0].edge_id.as_deref(), Some("a->b"));
}

#[test]
fn a7_dangling_edge_is_rejected_with_edge_id() {
    let errors = validate(&template(vec![turn_node("a")], vec![always("a", "ghost")]))
        .expect_err("悬空边应被拒");

    assert!(only_kind(&errors, ValidateErrorKind::DanglingEdge));
    assert_eq!(errors[0].edge_id.as_deref(), Some("a->ghost"));
}

#[test]
fn a7_cycle_is_rejected_with_edge_id() {
    let errors = validate(&template(
        vec![turn_node("a"), turn_node("b"), turn_node("c")],
        vec![always("a", "b"), always("b", "c"), always("c", "a")],
    ))
    .expect_err("环应被拒");

    assert!(only_kind(&errors, ValidateErrorKind::Cycle));
    assert_eq!(errors[0].edge_id.as_deref(), Some("c->a"));
}

#[test]
fn a7_missing_params_and_empty_content_are_rejected_with_node_id() {
    let mut missing = turn_node("a");
    missing.params = None;
    let mut empty = turn_node("b");
    empty.params.as_mut().unwrap().content = "   ".to_string();

    let errors =
        validate(&template(vec![missing, empty], Vec::new())).expect_err("缺必填参数应被拒");

    assert_eq!(
        kinds(&errors),
        vec![ValidateErrorKind::MissingRequiredParams; 2]
    );
    assert_eq!(errors[0].node_id.as_deref(), Some("a"));
    assert_eq!(errors[1].node_id.as_deref(), Some("b"));
}

#[test]
fn a7_condition_kind_mismatch_is_rejected_with_edge_id() {
    let errors = validate(&template(
        vec![hitl_node("h"), turn_node("a")],
        vec![always("h", "a")],
    ))
    .expect_err("hitl 源的 always 边应被拒");

    assert!(only_kind(&errors, ValidateErrorKind::ConditionKindMismatch));
    assert_eq!(errors[0].edge_id.as_deref(), Some("h->a"));
}

#[test]
fn a7_group_referencing_unknown_node_is_rejected_with_node_id() {
    let mut tpl = template(vec![turn_node("a")], Vec::new());
    tpl.groups = vec![group("g", "one", &["a", "ghost"])];

    let errors = validate(&tpl).expect_err("分组引用不存在节点应被拒");

    assert!(only_kind(
        &errors,
        ValidateErrorKind::GroupReferencesUnknownNode
    ));
    assert_eq!(errors[0].node_id.as_deref(), Some("ghost"));
}

#[test]
fn a7_empty_group_is_rejected_with_group_id() {
    let mut tpl = template(vec![turn_node("a")], Vec::new());
    tpl.groups = vec![group("g", "one", &[])];

    let errors = validate(&tpl).expect_err("空分组应被拒");

    assert!(only_kind(&errors, ValidateErrorKind::EmptyGroup));
    assert_eq!(errors[0].group_id.as_deref(), Some("g"));
}

#[test]
fn a7_duplicate_group_id_reports_each_group() {
    let mut tpl = template(vec![turn_node("a"), turn_node("b")], Vec::new());
    tpl.groups = vec![group("g", "one", &["a"]), group("g", "two", &["b"])];

    let errors = validate(&tpl).expect_err("分组 id 重复应被拒");

    assert_eq!(kinds(&errors), vec![ValidateErrorKind::DuplicateGroup; 2]);
    assert!(errors
        .iter()
        .all(|err| err.group_id.as_deref() == Some("g")));
}

#[test]
fn a7_duplicate_group_title_reports_each_group() {
    let mut tpl = template(vec![turn_node("a"), turn_node("b")], Vec::new());
    tpl.groups = vec![group("g1", "same", &["a"]), group("g2", "same", &["b"])];

    let errors = validate(&tpl).expect_err("分组 title 重复应被拒");

    assert_eq!(kinds(&errors), vec![ValidateErrorKind::DuplicateGroup; 2]);
    assert_eq!(errors[0].group_id.as_deref(), Some("g1"));
    assert_eq!(errors[1].group_id.as_deref(), Some("g2"));
}

#[test]
fn a7_node_in_multiple_groups_is_rejected_with_node_id() {
    let mut tpl = template(vec![turn_node("a")], Vec::new());
    tpl.groups = vec![group("g1", "one", &["a"]), group("g2", "two", &["a"])];

    let errors = validate(&tpl).expect_err("节点属多个分组应被拒");

    assert!(only_kind(&errors, ValidateErrorKind::NodeInMultipleGroups));
    assert_eq!(errors[0].node_id.as_deref(), Some("a"));
}

#[test]
fn errors_accumulate_without_stopping_at_first() {
    let mut missing = turn_node("a");
    missing.params = None;
    let mut empty = turn_node("b");
    empty.params.as_mut().unwrap().content = String::new();

    let mut tpl = template(vec![missing, empty], Vec::new());
    tpl.groups = vec![group("g1", "one", &[]), group("g2", "two", &[])];

    let errors = validate(&tpl).expect_err("多项非法应累积上报");

    assert_eq!(errors.len(), 4, "实际错误: {errors:?}");
    assert_eq!(
        kinds(&errors),
        vec![
            ValidateErrorKind::MissingRequiredParams,
            ValidateErrorKind::MissingRequiredParams,
            ValidateErrorKind::EmptyGroup,
            ValidateErrorKind::EmptyGroup,
        ]
    );
}

#[test]
fn a30_self_loop_reports_single_edge_error() {
    let errors =
        validate(&template(vec![turn_node("a")], vec![always("a", "a")])).expect_err("自环应被拒");

    assert!(only_kind(&errors, ValidateErrorKind::Cycle));
    assert_eq!(errors[0].edge_id.as_deref(), Some("a->a"));
}

#[test]
fn a30_long_cycle_reports_each_back_edge() {
    let errors = validate(&template(
        vec![
            turn_node("a"),
            turn_node("b"),
            turn_node("c"),
            turn_node("d"),
        ],
        vec![
            always("a", "b"),
            always("b", "c"),
            always("c", "a"),
            always("b", "d"),
            always("d", "b"),
        ],
    ))
    .expect_err("两个环应各报一条回边");

    assert_eq!(kinds(&errors), vec![ValidateErrorKind::Cycle; 2]);
    let reported: Vec<&str> = errors
        .iter()
        .filter_map(|err| err.edge_id.as_deref())
        .collect();
    assert_eq!(reported, vec!["c->a", "d->b"]);
}

#[test]
fn a30_dangling_edge_is_not_reported_as_cycle() {
    let errors = validate(&template(
        vec![turn_node("a"), turn_node("b")],
        vec![always("a", "b"), always("b", "ghost"), always("ghost", "a")],
    ))
    .expect_err("悬空边应只报悬空、不报环");

    assert_eq!(kinds(&errors), vec![ValidateErrorKind::DanglingEdge; 2]);
    assert!(errors
        .iter()
        .all(|err| err.kind == ValidateErrorKind::DanglingEdge));
}

#[test]
fn a31_hitl_on_success_and_on_failure_pass() {
    let tpl = template(
        vec![hitl_node("h"), turn_node("a"), turn_node("b")],
        vec![
            edge("h-a", "h", "a", EdgeCondition::OnSuccess),
            edge("h-b", "h", "b", EdgeCondition::OnFailure),
        ],
    );
    assert!(
        validate(&tpl).is_ok(),
        "hitl 的 onSuccess / onFailure 应通过"
    );
}

#[test]
fn a31_turn_source_accepts_all_three_conditions() {
    let tpl = template(
        vec![
            turn_node("t"),
            turn_node("a"),
            turn_node("b"),
            turn_node("c"),
        ],
        vec![
            edge("t-a", "t", "a", EdgeCondition::Always),
            edge("t-b", "t", "b", EdgeCondition::OnSuccess),
            edge("t-c", "t", "c", EdgeCondition::OnFailure),
        ],
    );
    assert!(validate(&tpl).is_ok(), "turn 源三种条件应全通过");
}

#[test]
fn a10_layout_does_not_affect_validation_or_spec_json() {
    let mut left = template(vec![turn_node("a"), turn_node("b")], vec![always("a", "b")]);
    let mut right = left.clone();

    let mut positions = HashMap::new();
    positions.insert("a".to_string(), Position { x: 12.5, y: -3.0 });
    right.layout = WorkflowLayout { positions };

    assert!(validate(&left).is_ok());
    assert!(validate(&right).is_ok());
    assert_eq!(
        left.spec_json().unwrap(),
        right.spec_json().unwrap(),
        "layout 不得进入 spec_json"
    );
    assert_ne!(
        left.layout_json().unwrap(),
        right.layout_json().unwrap(),
        "layout_json 应承载坐标"
    );

    left.layout = right.layout.clone();
    assert_eq!(left.spec_json().unwrap(), right.spec_json().unwrap());
}

#[test]
fn a11_unknown_node_kind_is_rejected_not_dowgraded() {
    let spec = r#"{"nodes":[{"id":"a","kind":"delegate","title":"a","params":null}],"edges":[],"groups":[]}"#;

    let err =
        load_template("tpl", "tpl", SCHEMA_VERSION, spec, "{}").expect_err("未知节点类别应被拒");

    let LoadError::Invalid { errors } = err else {
        panic!("应报语义非法，实际: {err}");
    };
    assert!(only_kind(&errors, ValidateErrorKind::UnknownNodeKind));
    assert_eq!(errors[0].node_id.as_deref(), Some("a"));
}

#[test]
fn a32_load_rejects_version_mismatch() {
    let spec = r#"{"nodes":[{"id":"a","kind":"turn","title":"a","params":{"content":"x"},"groupId":null}],"edges":[],"groups":[]}"#;

    for version in [0_i64, 1, 3, 99] {
        let err = load_template("tpl", "tpl", version, spec, "{}").expect_err("版本不等应拒绝加载");
        let LoadError::VersionMismatch { found, expected } = err else {
            panic!("应报版本不等，实际: {err}");
        };
        assert_eq!(found, version);
        assert_eq!(expected, SCHEMA_VERSION);
    }
}

#[test]
fn load_round_trips_spec_and_layout() {
    let mut tpl = template(
        vec![turn_node("a"), turn_node("b"), hitl_node("gate")],
        vec![
            always("a", "gate"),
            edge("gate-b", "gate", "b", EdgeCondition::OnSuccess),
        ],
    );
    tpl.groups = vec![group("g", "one", &["a", "gate"])];
    let mut positions = HashMap::new();
    positions.insert("a".to_string(), Position { x: 1.0, y: 2.0 });
    tpl.layout = WorkflowLayout { positions };

    let spec_json = tpl.spec_json().unwrap();
    let layout_json = tpl.layout_json().unwrap();
    let loaded = load_template(&tpl.id, &tpl.name, tpl.version, &spec_json, &layout_json)
        .expect("自产的两份 JSON 应可回读");

    assert_eq!(loaded, tpl);
}
