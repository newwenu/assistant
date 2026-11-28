// 参考: docs/store/I69f-agent-orchestration-tool-assembly-spec.md §5 / §6 — 工具装配的唯一入口。
//
// 手动发送与编排节点共用同一装配语义：会话持久值 ?? 模式初始值 ?? 契约缺省。
// 编排层只给 `conversation_id`（及可选模式覆盖），可用性判断与策略求值全部留在这里，
// 不进编排 crate（I69a INV2 / §7.4 #3）。

use std::sync::Arc;

use tauri::{AppHandle, Manager};

use assistant_agent::agent::round_executor::ToolExecutionPort;
use assistant_providers::types::ToolSpec;

use crate::protocol::{CommandErrorCodeDto, CommandErrorDto, ConversationToolConfigDto};

use super::{mcp_disabled_layer, policy_for_tool_config, resolve_available_tools};

/// 一次 turn 的工具装配结果：注入 runner 的规格 + 派生自同一配置的策略执行器。
pub struct AssembledTurnTools {
    /// 生效配置；`specs` 与 `exec` 都由它派生，避免两处口径分叉。
    pub config: ConversationToolConfigDto,
    pub specs: Vec<ToolSpec>,
    pub exec: Arc<dyn ToolExecutionPort>,
}

/// 装配一次 turn 的工具集与策略。
///
/// `selection` 为 `Some` 时按该配置装配（前端已解析有效配置的发送路径）；
/// `None` 时按 `conversation_id` 解析（编排节点没有前端，只带会话归属）。
/// `mode_id` 仅在 `selection = None` 时参与解析：编排节点可覆盖会话模式，
/// 装配必须与执行期 `start_turn` 使用同一模式，否则工具口径与实际会话漂移。
pub async fn assemble_turn_tools(
    app: &AppHandle,
    conversation_id: &str,
    selection: Option<&ConversationToolConfigDto>,
    mode_id: Option<&str>,
) -> Result<AssembledTurnTools, CommandErrorDto> {
    let config = match selection {
        Some(config) => config.clone(),
        None => effective_tool_config(app, conversation_id, mode_id),
    };

    let registry = crate::boot::tools(app).map_err(cap_error)?;
    let specs = resolve_available_tools(
        &registry,
        &config.enabled_tools,
        &config.disabled_tools,
        config.max_tool_tier.into(),
    )
    .await;

    let exec = policy_executor(app, conversation_id, &config)?;

    Ok(AssembledTurnTools {
        config,
        specs,
        exec,
    })
}

/// 会话有效工具配置：`conversations.tool_config_json ?? agent_modes.tool_config_json ?? 缺省`。
///
/// 与前端 `resolveEffectiveToolConfig` 同义；后端必须有同一实现，否则编排节点
/// 只能落到 `DEFAULT_TOOL_CONFIG`（`sandbox/none`），等于静默降级为最严档。
/// `mode_id` 为编排节点给出的模式覆盖；`None` 时取会话行自身的模式。
pub fn effective_tool_config(
    app: &AppHandle,
    conversation_id: &str,
    mode_id: Option<&str>,
) -> ConversationToolConfigDto {
    let state = app.state::<crate::db_state::DbState>();
    let conn = match state.0.lock() {
        Ok(conn) => conn,
        Err(e) => {
            log::warn!("Failed to lock db for tool config resolve: {e}");
            return ConversationToolConfigDto::default();
        }
    };
    let row = match assistant_storage::conversations::get_conversation_by_id(&conn, conversation_id)
    {
        Ok(row) => row,
        Err(e) => {
            log::warn!("Failed to load conversation for tool config: {e}");
            return ConversationToolConfigDto::default();
        }
    };
    let Some(row) = row else {
        return ConversationToolConfigDto::default();
    };
    let effective_mode_id = mode_id.or(row.mode_id.as_deref());
    let mode = effective_mode_id.and_then(|id| {
        match assistant_storage::agent_modes::get_by_id(&conn, id) {
            Ok(mode) => mode,
            Err(e) => {
                log::warn!("Failed to load agent mode for tool config: {e}");
                None
            }
        }
    });
    let mode_kind = mode.as_ref().map(|mode| mode.kind.as_str());
    let mode_json = mode
        .as_ref()
        .and_then(|mode| mode.tool_config_json.as_deref());
    resolve_effective_tool_config(mode_kind, row.tool_config_json.as_deref(), mode_json)
}

/// 链路判定 + 优先级：只有 `agent` 链路下发工具配置，`chat` 链路恒为契约缺省。
///
/// 与前端 `resolveConversationRoute`（`chat` 恒 `null`）同口径：同一会话的手动发送
/// 与编排节点不能出现两种工具可见性。
pub fn resolve_effective_tool_config(
    mode_kind: Option<&str>,
    conversation_json: Option<&str>,
    mode_json: Option<&str>,
) -> ConversationToolConfigDto {
    if mode_kind != Some("agent") {
        return ConversationToolConfigDto::default();
    }
    merge_effective_tool_config(conversation_json, mode_json)
}

/// 有效配置的唯一解析实现：会话持久值优先，模式初始值次之，都缺失才取契约缺省。
///
/// 解析失败的 JSON 按「未配置」处理并继续向下兜底：旧库脏数据不应让整轮失败，
/// 但也不得放宽到比缺省更宽的档位。
pub fn merge_effective_tool_config(
    conversation_json: Option<&str>,
    mode_json: Option<&str>,
) -> ConversationToolConfigDto {
    conversation_json
        .and_then(parse_tool_config)
        .or_else(|| mode_json.and_then(parse_tool_config))
        .unwrap_or_default()
}

fn parse_tool_config(raw: &str) -> Option<ConversationToolConfigDto> {
    match serde_json::from_str::<ConversationToolConfigDto>(raw) {
        Ok(config) => Some(config),
        Err(e) => {
            log::warn!("Invalid tool config json, falling back: {e}");
            None
        }
    }
}

/// 从宿主托管的基底执行器派生「本轮策略」执行器；共享 `pipeline` 与审批等待表，
/// 不把策略写回全局单例，因此改配置后下一轮即生效。
fn policy_executor(
    app: &AppHandle,
    conversation_id: &str,
    tool_config: &ConversationToolConfigDto,
) -> Result<Arc<dyn ToolExecutionPort>, CommandErrorDto> {
    let base = crate::boot::tool_exec(app).map_err(cap_error)?;
    let mut policy =
        policy_for_tool_config(tool_config, workspace_root(app, conversation_id).as_deref());
    // 已禁用 server 的迟到调用按 `Deny` 兜底（工具此时已注销，见 I38e §5）。
    if let Some(layer) = mcp_disabled_layer(&disabled_mcp_servers(app)) {
        policy = policy.with_constraint_layer(layer);
    }
    Ok(Arc::new(base.with_policy(policy)))
}

/// 能力未就绪 / 装配失败：显式降级为 `InternalError`（不 panic、不静默）。
fn cap_error(error: crate::boot::CapErr) -> CommandErrorDto {
    CommandErrorDto::new(CommandErrorCodeDto::InternalError, error.to_string())
}

/// 当前 `enabled = 0` 的 server id：策略层只关心「开关为关」，与运行时状态无关。
fn disabled_mcp_servers(app: &AppHandle) -> Vec<String> {
    let state = app.state::<crate::db_state::DbState>();
    let rows = match state.0.lock() {
        Ok(conn) => assistant_storage::mcp_servers::list_servers(&conn),
        Err(e) => {
            log::warn!("Failed to lock db for mcp policy: {e}");
            return Vec::new();
        }
    };
    match rows {
        Ok(rows) => rows
            .into_iter()
            .filter(|row| !row.enabled)
            .map(|row| row.id)
            .collect(),
        Err(e) => {
            log::warn!("Failed to load mcp servers for policy: {e}");
            Vec::new()
        }
    }
}

/// 工作区根目录：与执行期同源（`tool_setup::resolve_workspace`），
/// 保证项目级 `.assistant/permissions.json` 与工具边界锚在同一目录（I38h §4 #4）。
fn workspace_root(app: &AppHandle, conversation_id: &str) -> Option<String> {
    let state = app.state::<crate::db_state::DbState>();
    let resolved = match state.0.lock() {
        Ok(conn) => crate::tool_setup::resolve_workspace(&conn, conversation_id),
        Err(e) => {
            log::warn!("Failed to lock db for workspace resolve: {e}");
            None
        }
    };
    resolved
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(config: &ConversationToolConfigDto) -> String {
        serde_json::to_string(config).expect("tool config 可序列化")
    }

    #[test]
    fn conversation_config_wins_over_mode_config() {
        let conversation = ConversationToolConfigDto {
            enabled_tools: vec!["read_file".into()],
            ..ConversationToolConfigDto::default()
        };
        let mode = ConversationToolConfigDto {
            enabled_tools: vec!["write_file".into()],
            ..ConversationToolConfigDto::default()
        };
        let effective = merge_effective_tool_config(
            Some(json(&conversation).as_str()),
            Some(json(&mode).as_str()),
        );
        assert_eq!(effective.enabled_tools, vec!["read_file".to_string()]);
    }

    #[test]
    fn mode_config_fills_when_conversation_is_null() {
        let mode = ConversationToolConfigDto {
            enabled_tools: vec!["read_file".into()],
            max_tool_tier: crate::protocol::ToolTierDto::Os,
            ..ConversationToolConfigDto::default()
        };
        let effective = merge_effective_tool_config(None, Some(json(&mode).as_str()));
        assert_eq!(effective.enabled_tools, vec!["read_file".to_string()]);
        assert_eq!(effective.max_tool_tier, crate::protocol::ToolTierDto::Os);
    }

    #[test]
    fn both_missing_falls_back_to_contract_default() {
        let effective = merge_effective_tool_config(None, None);
        assert_eq!(effective, ConversationToolConfigDto::default());
        assert!(effective.enabled_tools.is_empty());
    }

    #[test]
    fn invalid_conversation_json_falls_through_to_mode() {
        let mode = ConversationToolConfigDto {
            enabled_tools: vec!["read_file".into()],
            ..ConversationToolConfigDto::default()
        };
        let effective = merge_effective_tool_config(Some("{not json"), Some(json(&mode).as_str()));
        assert_eq!(effective.enabled_tools, vec!["read_file".to_string()]);
    }

    #[test]
    fn invalid_both_falls_back_to_default_without_widening() {
        let effective = merge_effective_tool_config(Some("{not json"), Some("[]"));
        assert_eq!(effective, ConversationToolConfigDto::default());
    }

    #[test]
    fn agent_link_resolves_conversation_then_mode() {
        let mode = ConversationToolConfigDto {
            enabled_tools: vec!["read_file".into()],
            ..ConversationToolConfigDto::default()
        };
        let effective =
            resolve_effective_tool_config(Some("agent"), None, Some(json(&mode).as_str()));
        assert_eq!(effective.enabled_tools, vec!["read_file".to_string()]);
    }

    #[test]
    fn chat_link_ignores_configs_and_stays_default() {
        let configured = ConversationToolConfigDto {
            enabled_tools: vec!["read_file".into()],
            ..ConversationToolConfigDto::default()
        };
        for kind in [Some("chat"), Some("default"), Some("quick"), None] {
            let effective = resolve_effective_tool_config(
                kind,
                Some(json(&configured).as_str()),
                Some(json(&configured).as_str()),
            );
            assert_eq!(effective, ConversationToolConfigDto::default());
            assert!(effective.enabled_tools.is_empty());
        }
    }
}
