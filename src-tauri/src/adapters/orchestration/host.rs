// 参考: docs/store/I69a-agent-orchestration-base-spec.md §5.2 — 宿主侧控制端口实现。
// 编排层只经本文件接触内核：`start_turn` 仍是 turn 的唯一发射点，这里只做旁路与映射。

use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::time::Instant;

use assistant_agent::kernel::{EventSink, TurnEvent, TurnStatus};
use assistant_orchestrator::{
    LaunchError, LaunchTurnSpec, RunHost, StartedTurn, TurnStatusTap, TurnTap,
};
use assistant_providers::types::ContentBlock;
use tauri::{AppHandle, Manager};

use crate::protocol::{
    CommandErrorCodeDto, CommandErrorDto, SendChatMessageArgsDto, TurnNodeToolOverrideDto,
};

/// 编排节点的 `content` 是纯文本常量（I69b §2.1），而 `start_turn` 的入参是
/// ContentBlock JSON 数组；包装只在宿主适配层做一次，编排层仍只见纯文本。
fn text_content_json(text: &str) -> Result<String, LaunchError> {
    serde_json::to_string(&[ContentBlock::Text {
        text: text.to_string(),
    }])
    .map_err(|_| LaunchError::InvalidInput)
}

/// 节点工具覆盖的解码点（I90 §6 S4）：全仓唯一，编排层只搬运不透明 JSON。
///
/// 解码失败即 `InvalidInput`，不静默丢弃覆盖——丢弃会让「模板写着收紧」与
/// 「实际装配」分叉，且同一模板每次 run 都在同一节点上失败（F7）。
fn decode_tool_override(
    value: Option<&serde_json::Value>,
) -> Result<Option<TurnNodeToolOverrideDto>, LaunchError> {
    match value {
        Some(value) => serde_json::from_value::<TurnNodeToolOverrideDto>(value.clone())
            .map(Some)
            .map_err(|e| {
                log::warn!("节点工具覆盖解码失败: {e}");
                LaunchError::InvalidInput
            }),
        None => Ok(None),
    }
}

/// 事件旁路：先把事件原样转发给内核既有 sink，再通知 tap。
///
/// tap 失败 / panic 一律吞掉并记日志：编排层视图降级不得回灌 turn 终态（失败矩阵 F5–F7）。
pub struct TappedSink {
    inner: Arc<dyn EventSink>,
    tap: Arc<dyn TurnTap>,
}

impl TappedSink {
    pub fn new(inner: Arc<dyn EventSink>, tap: Arc<dyn TurnTap>) -> Self {
        Self { inner, tap }
    }
}

impl EventSink for TappedSink {
    fn emit(&self, event: TurnEvent) {
        let notice = match &event {
            TurnEvent::Terminated {
                turn_id,
                status,
                error,
                ..
            } => Some((
                turn_id.clone(),
                map_status(*status),
                error.as_ref().map(|err| err.message.clone()),
            )),
            _ => None,
        };

        self.inner.emit(event);

        if let Some((turn_id, status, error)) = notice {
            let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
                self.tap.on_terminated(&turn_id, status, error.as_deref());
            }));
            if result.is_err() {
                log::error!("orchestrator tap panicked for turn {turn_id}");
            }
        }
    }
}

fn map_status(status: TurnStatus) -> TurnStatusTap {
    match status {
        TurnStatus::Completed => TurnStatusTap::Completed,
        TurnStatus::Cancelled => TurnStatusTap::Cancelled,
        TurnStatus::Failed => TurnStatusTap::Failed,
        TurnStatus::Interrupted => TurnStatusTap::Interrupted,
    }
}

fn map_launch_error(error: CommandErrorDto) -> LaunchError {
    match error.code {
        CommandErrorCodeDto::SessionBusy => LaunchError::SessionBusy,
        CommandErrorCodeDto::StorageFailure => LaunchError::Storage,
        CommandErrorCodeDto::Validation | CommandErrorCodeDto::ConversationNotFound => {
            LaunchError::InvalidInput
        }
        _ => {
            log::warn!(
                "turn 发起失败: code={:?} message={}",
                error.code,
                error.message
            );
            LaunchError::InvalidInput
        }
    }
}

/// 宿主实现：单调时钟锚在进程启动 `Instant`，与墙钟 `SystemTimeSource` 完全隔离。
pub struct TauriRunHost {
    app: AppHandle,
    started: Instant,
}

impl TauriRunHost {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            started: Instant::now(),
        }
    }

    fn conversation(
        &self,
        conversation_id: &str,
    ) -> Option<assistant_storage::conversations::ConversationRow> {
        let state = self.app.state::<crate::db_state::DbState>();
        let conn = state.0.lock().ok()?;
        assistant_storage::conversations::get_conversation_by_id(&conn, conversation_id)
            .ok()
            .flatten()
    }

    fn tasks(&self) -> Arc<assistant_agent::kernel::TurnTasks> {
        self.app
            .state::<Arc<assistant_agent::kernel::TurnTasks>>()
            .inner()
            .clone()
    }
}

#[async_trait::async_trait]
impl RunHost for TauriRunHost {
    fn now_ms(&self) -> i64 {
        self.started.elapsed().as_millis() as i64
    }

    async fn launch_turn(&self, spec: LaunchTurnSpec) -> Result<StartedTurn, LaunchError> {
        let row = self
            .conversation(&spec.conversation_id)
            .ok_or(LaunchError::InvalidInput)?;
        let provider_id = spec
            .provider_id
            .or(row.provider_id.clone())
            .ok_or(LaunchError::InvalidInput)?;
        // 解码点唯一在宿主（I90 §6 S4）：失败即拒绝发起，不静默丢弃覆盖。
        let overlay = decode_tool_override(spec.tool_override.as_ref())?;

        let args = SendChatMessageArgsDto {
            content: text_content_json(&spec.content)?,
            mode_id: spec.mode_id.clone().or(row.mode_id.clone()),
            branch_point_message_id: None,
            provider_id,
            model_id: spec.model_id.unwrap_or(row.model_id),
            reasoning_level: None,
            tool_config: None,
        };

        // 装配入口唯一（I69f §5）：编排节点没有前端，按会话（及节点模式覆盖）解析
        // 有效工具配置；可用性与策略仍在工具侧求值，编排 crate 不感知工具类型。
        let assembled = crate::adapters::assemble_turn_tools(
            &self.app,
            &spec.conversation_id,
            None,
            spec.mode_id.as_deref(),
            overlay.as_ref(),
        )
        .await
        .map_err(map_launch_error)?;

        let started = crate::cmd::start_turn(
            &self.app,
            &spec.conversation_id,
            args,
            crate::cmd::agent_turn_spec_with_tools(assembled.specs),
            Some(assembled.exec),
            Some(spec.tap),
        )
        .await
        .map_err(map_launch_error)?;

        Ok(StartedTurn {
            turn_id: started.turn_id,
            assistant_message_id: started.assistant_message_id,
            turn_index: started.turn_index.map(i64::from).unwrap_or(0),
        })
    }

    fn cancel_conversation(&self, conversation_id: &str) {
        self.tasks().cancel(conversation_id);
    }

    fn is_conversation_busy(&self, conversation_id: &str) -> bool {
        self.tasks().is_busy(conversation_id)
    }

    fn workspace_root(&self, conversation_id: &str) -> Option<String> {
        // 与执行期同源（`tool_setup::resolve_workspace`），冲突域与工具边界锚在同一目录。
        let state = self.app.state::<crate::db_state::DbState>();
        let conn = state.0.lock().ok()?;
        crate::tool_setup::resolve_workspace(&conn, conversation_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_plain_text_into_a_text_content_block() {
        let json = text_content_json("你好 workflow").expect("可序列化");
        let blocks = assistant_providers::types::parse_content(&json).expect("可解析为块数组");
        assert_eq!(blocks.len(), 1);
        match &blocks[0] {
            ContentBlock::Text { text } => assert_eq!(text, "你好 workflow"),
            other => panic!("期望 text 块，实得 {other:?}"),
        }
    }

    #[test]
    fn keeps_special_characters_intact_after_round_trip() {
        let raw = "line1\n\"quoted\" \\ end";
        let json = text_content_json(raw).expect("可序列化");
        let blocks = assistant_providers::types::parse_content(&json).expect("可解析为块数组");
        match &blocks[0] {
            ContentBlock::Text { text } => assert_eq!(text, raw),
            other => panic!("期望 text 块，实得 {other:?}"),
        }
    }

    /// A5：缺省覆盖解码为 `None`，编排节点按有效配置原样装配。
    #[test]
    fn missing_override_decodes_to_none() {
        assert_eq!(decode_tool_override(None).expect("无覆盖应合法"), None);
    }

    /// A5：合法覆盖被解码为三段（不透明 JSON 只在此处解释，I90 §6 S4）。
    #[test]
    fn valid_override_decodes_into_three_fields() {
        let value = serde_json::json!({
            "maxToolTier": "os",
            "approvalLevel": "dangerous_only",
            "enabledTools": ["read_file"],
        });
        let overlay = decode_tool_override(Some(&value))
            .expect("合法覆盖应可解码")
            .expect("应有覆盖");
        assert_eq!(
            overlay.max_tool_tier,
            Some(crate::protocol::ToolTierDto::Os)
        );
        assert_eq!(
            overlay.approval_level,
            Some(crate::protocol::ApprovalLevelDto::DangerousOnly)
        );
        assert_eq!(overlay.enabled_tools, Some(vec!["read_file".to_string()]));
    }

    /// A5：非法覆盖（未知键 / 非法枚举值）即 `InvalidInput`，不静默丢弃。
    #[test]
    fn invalid_override_is_rejected_as_invalid_input() {
        let unknown_key = serde_json::json!({ "disabledTools": ["run_shell"] });
        assert!(matches!(
            decode_tool_override(Some(&unknown_key)),
            Err(LaunchError::InvalidInput)
        ));

        let bad_tier = serde_json::json!({ "maxToolTier": "network" });
        assert!(matches!(
            decode_tool_override(Some(&bad_tier)),
            Err(LaunchError::InvalidInput)
        ));
    }
}
