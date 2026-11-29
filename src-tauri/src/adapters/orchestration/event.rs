// 参考: docs/store/I69b-agent-orchestration-contract-spec.md §2.5 — 事件映射与广播出口。
// run 级与节点级两档互斥：`runState` 有值时节点字段全 `null`，反之亦然（同一字段不双填）。
// 载荷全部取自台账迁移后的行值，本文件不读台账、不再造字段。

use assistant_orchestrator::{RunEvent, RunEventSink};
use tauri::AppHandle;

use super::node::{node_kind_dto, node_state_dto};
use super::run::run_state_dto;
use crate::protocol::events::emit_broadcast;
use crate::protocol::events::event_name::WORKFLOW_RUN_EVENT;
use crate::protocol::WorkflowRunEventDto;

pub fn to_event_dto(event: &RunEvent) -> WorkflowRunEventDto {
    match event {
        RunEvent::RunStateChanged {
            run_id,
            state,
            reason,
            at,
        } => WorkflowRunEventDto {
            run_id: run_id.clone(),
            node_id: None,
            kind: None,
            state: None,
            run_state: Some(run_state_dto(*state)),
            reason: reason.clone(),
            turn_id: None,
            assistant_message_id: None,
            note: None,
            at: *at,
        },
        RunEvent::NodeStateChanged {
            run_id,
            node_id,
            kind,
            state,
            reason,
            turn_id,
            assistant_message_id,
            note,
            at,
        } => WorkflowRunEventDto {
            run_id: run_id.clone(),
            node_id: Some(node_id.clone()),
            kind: Some(node_kind_dto(*kind)),
            state: Some(node_state_dto(*state)),
            run_state: None,
            reason: reason.clone(),
            turn_id: turn_id.clone(),
            assistant_message_id: assistant_message_id.clone(),
            note: note.clone(),
            at: *at,
        },
    }
}

/// 事件出口：编排 crate 只调 `publish`，wire 形态与通道名收敛在这里。
pub struct TauriRunEventSink {
    app: AppHandle,
}

impl TauriRunEventSink {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl RunEventSink for TauriRunEventSink {
    fn publish(&self, event: RunEvent) {
        // 广播失败只影响前端视图（失败矩阵 F6），不回灌编排循环。
        emit_broadcast(&self.app, WORKFLOW_RUN_EVENT, to_event_dto(&event));
    }
}

/// A25（I69b §4）：两档事件互斥，且 `null` 键必须留在 wire 上（前端按 `T | null` 必填读）。
#[cfg(test)]
mod tests {
    use super::*;
    use assistant_orchestrator::{NodeKind, NodeRunState, RunState};

    #[test]
    fn run_level_event_nulls_every_node_field() {
        let dto = to_event_dto(&RunEvent::RunStateChanged {
            run_id: "run-1".to_string(),
            state: RunState::Finished,
            reason: None,
            at: 7,
        });
        assert_eq!(dto.run_id, "run-1");
        assert!(dto.run_state.is_some());
        assert!(dto.node_id.is_none());
        assert!(dto.kind.is_none());
        assert!(dto.state.is_none());
        assert!(dto.turn_id.is_none());
        assert!(dto.assistant_message_id.is_none());
        assert!(dto.note.is_none());
        assert_eq!(dto.at, 7);

        let json = serde_json::to_value(&dto).expect("可序列化");
        assert!(json.get("nodeId").is_some(), "nodeId 键必须在 wire 上");
        assert!(json["nodeId"].is_null());
        assert!(json["state"].is_null());
        assert!(!json["runState"].is_null());
    }

    #[test]
    fn node_level_event_nulls_run_state() {
        let dto = to_event_dto(&RunEvent::NodeStateChanged {
            run_id: "run-1".to_string(),
            node_id: "n1".to_string(),
            kind: NodeKind::Turn,
            state: NodeRunState::Failed,
            reason: Some("busy".to_string()),
            turn_id: Some("conv:1".to_string()),
            assistant_message_id: Some("m1".to_string()),
            note: None,
            at: 9,
        });
        assert_eq!(dto.run_id, "run-1");
        assert_eq!(dto.node_id.as_deref(), Some("n1"));
        assert!(dto.kind.is_some());
        assert!(dto.state.is_some());
        assert!(dto.run_state.is_none());
        assert_eq!(dto.reason.as_deref(), Some("busy"));
        assert_eq!(dto.turn_id.as_deref(), Some("conv:1"));
        assert_eq!(dto.assistant_message_id.as_deref(), Some("m1"));
        assert_eq!(dto.at, 9);

        let json = serde_json::to_value(&dto).expect("可序列化");
        assert!(json.get("runState").is_some(), "runState 键必须在 wire 上");
        assert!(json["runState"].is_null());
        assert!(!json["nodeId"].is_null());
    }

    /// 同一事件不得同时携带两档语义：`runState` 与 `nodeId` 至少一个为 `null`。
    #[test]
    fn no_event_carries_both_levels() {
        let cases = [
            RunEvent::RunStateChanged {
                run_id: "run-1".to_string(),
                state: RunState::Running,
                reason: None,
                at: 1,
            },
            RunEvent::NodeStateChanged {
                run_id: "run-1".to_string(),
                node_id: "n1".to_string(),
                kind: NodeKind::Turn,
                state: NodeRunState::Running,
                reason: None,
                turn_id: None,
                assistant_message_id: None,
                note: None,
                at: 2,
            },
        ];
        for event in &cases {
            let dto = to_event_dto(event);
            assert!(
                dto.run_state.is_none() || dto.node_id.is_none(),
                "事件不得同时填 runState 与 nodeId"
            );
        }
    }
}
