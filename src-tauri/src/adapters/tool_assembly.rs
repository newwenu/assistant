// 参考: docs/store/I69f-agent-orchestration-tool-assembly-spec.md §5 / §6 — 工具装配的唯一入口。
//
// 手动发送与编排节点共用同一装配语义：会话持久值 ?? 模式初始值 ?? 契约缺省。
// 编排层只给 `conversation_id`（及可选模式覆盖），可用性判断与策略求值全部留在这里，
// 不进编排 crate（I69a INV2 / §7.4 #3）。

use std::sync::Arc;

use tauri::{AppHandle, Manager};

use assistant_agent::agent::round_executor::ToolExecutionPort;
use assistant_providers::types::ToolSpec;

use crate::protocol::{
    ApprovalLevelDto, CommandErrorCodeDto, CommandErrorDto, ConversationToolConfigDto, ToolTierDto,
    TurnNodeToolOverrideDto,
};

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
/// `None` 时按 `conversation_id` 所在模式解析（编排节点没有前端，只带会话归属）。
/// `mode_id` 仅在 `selection = None` 时参与解析：编排节点可覆盖会话模式，
/// 装配必须与执行期 `start_turn` 使用同一模式，否则工具口径与实际会话漂移。
/// `overlay` 是节点工具覆盖（I90 §6 S1）：只在按模式解析的分支生效（J4），
/// 手动发送路径已由前端整份下发，再叠一层会让「看到的配置」与「装配结果」不一致。
pub async fn assemble_turn_tools(
    app: &AppHandle,
    conversation_id: &str,
    selection: Option<&ConversationToolConfigDto>,
    mode_id: Option<&str>,
    overlay: Option<&TurnNodeToolOverrideDto>,
) -> Result<AssembledTurnTools, CommandErrorDto> {
    let config = match selection {
        Some(config) => config.clone(),
        None => {
            let effective = effective_tool_config(app, conversation_id, mode_id);
            match overlay {
                Some(overlay) => tighten_tool_config(effective, overlay),
                None => effective,
            }
        }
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

/// 编排节点的有效工具配置：只取节点所在模式的配置（`agent_modes.tool_config_json ?? 缺省`）。
///
/// 会话行的 `tool_config_json` 是聊天链路的一等值（用户在工具面板里手改过），但它会
/// 随历史改动漂移：节点把 `modeId` 从 A 换成 B 之后，会话快照仍是 A 的旧值，于是出现
/// 「用 B 跑、却按 A 的工具装配」的口径分叉。编排节点因此只认模式，
/// 口径 = f(节点模式, 节点覆盖)，与绑定会话的历史无关，模板可复现。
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
    // 会话快照不参与（见函数文档）：编排节点换模式即换工具口径。
    resolve_effective_tool_config(mode_kind, None, mode_json)
}

/// 链路判定 + 优先级：只有 `agent` 链路下发工具配置，`chat` 链路恒为契约缺省。
///
/// 与前端 `resolveConversationRoute`（`chat` 恒 `null`）同口径：同一会话的手动发送
/// 与编排节点不能出现两种工具可见性。编排节点只传模式值（`conversation_json` 恒 `None`），
/// 会话快照是聊天链路的一等值，见 `effective_tool_config`。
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
/// 编排节点不走这条优先级：它只传模式值（`conversation_json = None`），
/// 以免节点换模式后仍按旧会话快照装配（见 `effective_tool_config`）。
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

/// 节点覆盖对有效配置的收紧层（I90 §5 C1–C8）：只能变窄，永不放宽。
///
/// 三个维度各自独立缺省即继承（C1 / J3）；`disabledTools` 与 `approvalRules`
/// 不参与合成、原样沿用有效配置（C5）。同一覆盖重复应用结果不变（C6），
/// 因为取窄 / 取严 / 取交集三者都幂等。
pub fn tighten_tool_config(
    config: ConversationToolConfigDto,
    overlay: &TurnNodeToolOverrideDto,
) -> ConversationToolConfigDto {
    ConversationToolConfigDto {
        max_tool_tier: match overlay.max_tool_tier {
            Some(tier) => narrower_tier(config.max_tool_tier, tier),
            None => config.max_tool_tier,
        },
        approval_level: match overlay.approval_level {
            Some(level) => stricter_level(config.approval_level, level),
            None => config.approval_level,
        },
        enabled_tools: match overlay.enabled_tools.as_deref() {
            Some(tools) => intersect_enabled(&config.enabled_tools, tools),
            None => config.enabled_tools,
        },
        disabled_tools: config.disabled_tools,
        approval_rules: config.approval_rules,
    }
}

/// 层级序 `sandbox < os < external`；取窄即取较小序（C2）。
fn narrower_tier(current: ToolTierDto, overlay: ToolTierDto) -> ToolTierDto {
    if tier_rank(current) <= tier_rank(overlay) {
        current
    } else {
        overlay
    }
}

fn tier_rank(tier: ToolTierDto) -> u8 {
    match tier {
        ToolTierDto::Sandbox => 0,
        ToolTierDto::Os => 1,
        ToolTierDto::External => 2,
    }
}

/// 审批序 `none < workspace_write < dangerous_only < all_os_tools`，值越大越严；
/// 取严即取较大序（C3）。
fn stricter_level(current: ApprovalLevelDto, overlay: ApprovalLevelDto) -> ApprovalLevelDto {
    if approval_rank(current) >= approval_rank(overlay) {
        current
    } else {
        overlay
    }
}

fn approval_rank(level: ApprovalLevelDto) -> u8 {
    match level {
        ApprovalLevelDto::None => 0,
        ApprovalLevelDto::WorkspaceWrite => 1,
        ApprovalLevelDto::DangerousOnly => 2,
        ApprovalLevelDto::AllOsTools => 3,
    }
}

/// 白名单取交集并保持有效名单顺序（C4）；越界项被丢弃而不报错（C7）。
/// 结果为空即「本节点无工具」（V2 的合法形态）。
fn intersect_enabled(effective: &[String], overlay: &[String]) -> Vec<String> {
    let allowed: std::collections::HashSet<&str> = overlay.iter().map(String::as_str).collect();
    effective
        .iter()
        .filter(|tool| allowed.contains(tool.as_str()))
        .cloned()
        .collect()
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

    /// 编排节点跟随模式：会话快照即使有值也不进解析（节点换模式即换工具口径）。
    #[test]
    fn orchestration_follows_mode_and_ignores_conversation_snapshot() {
        let conversation = ConversationToolConfigDto {
            enabled_tools: vec!["write_file".into()],
            ..ConversationToolConfigDto::default()
        };
        let mode = ConversationToolConfigDto {
            enabled_tools: vec!["read_file".into()],
            ..ConversationToolConfigDto::default()
        };
        // `effective_tool_config` 对会话快照传 `None`：解析结果只由模式决定。
        let effective =
            resolve_effective_tool_config(Some("agent"), None, Some(json(&mode).as_str()));
        assert_eq!(effective.enabled_tools, vec!["read_file".to_string()]);
        assert_ne!(
            effective.enabled_tools, conversation.enabled_tools,
            "会话快照不参与编排节点装配"
        );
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

    fn effective_config() -> ConversationToolConfigDto {
        ConversationToolConfigDto {
            max_tool_tier: ToolTierDto::External,
            approval_level: ApprovalLevelDto::WorkspaceWrite,
            enabled_tools: vec![
                "read_file".to_string(),
                "write_file".to_string(),
                "run_shell".to_string(),
            ],
            disabled_tools: vec!["run_shell".to_string()],
            approval_rules: vec![crate::protocol::ApprovalRuleDto {
                action: "read_*".to_string(),
                resource: "**".to_string(),
                effect: crate::protocol::ApprovalRuleEffectDto::Allow,
            }],
        }
    }

    fn overlay(
        max_tool_tier: Option<ToolTierDto>,
        approval_level: Option<ApprovalLevelDto>,
        enabled_tools: Option<Vec<String>>,
    ) -> TurnNodeToolOverrideDto {
        TurnNodeToolOverrideDto {
            max_tool_tier,
            approval_level,
            enabled_tools,
        }
    }

    /// C2：层级取 min，覆盖更宽时不放宽。
    #[test]
    fn tier_takes_the_narrower_side() {
        let tightened = tighten_tool_config(
            effective_config(),
            &overlay(Some(ToolTierDto::Sandbox), None, None),
        );
        assert_eq!(tightened.max_tool_tier, ToolTierDto::Sandbox);

        let widened_attempt = tighten_tool_config(
            ConversationToolConfigDto {
                max_tool_tier: ToolTierDto::Sandbox,
                ..effective_config()
            },
            &overlay(Some(ToolTierDto::External), None, None),
        );
        assert_eq!(widened_attempt.max_tool_tier, ToolTierDto::Sandbox);
    }

    /// C3：审批取更严档，覆盖更松时不放宽。
    #[test]
    fn approval_takes_the_stricter_side() {
        let tightened = tighten_tool_config(
            effective_config(),
            &overlay(None, Some(ApprovalLevelDto::AllOsTools), None),
        );
        assert_eq!(tightened.approval_level, ApprovalLevelDto::AllOsTools);

        let loosened_attempt = tighten_tool_config(
            effective_config(),
            &overlay(None, Some(ApprovalLevelDto::None), None),
        );
        assert_eq!(
            loosened_attempt.approval_level,
            ApprovalLevelDto::WorkspaceWrite
        );
    }

    /// C4：白名单取交集并保持有效名单顺序；越界项被丢弃（C7）。
    #[test]
    fn enabled_tools_intersect_in_effective_order() {
        let tightened = tighten_tool_config(
            effective_config(),
            &overlay(
                None,
                None,
                Some(vec!["run_shell".to_string(), "read_file".to_string()]),
            ),
        );
        assert_eq!(
            tightened.enabled_tools,
            vec!["read_file".to_string(), "run_shell".to_string()]
        );
    }

    /// C4 / V2：空交集即「本节点无工具」，是合法形态而非报错。
    #[test]
    fn empty_intersection_means_no_tools() {
        let tightened =
            tighten_tool_config(effective_config(), &overlay(None, None, Some(Vec::new())));
        assert!(tightened.enabled_tools.is_empty());
    }

    /// C5：`disabledTools` 与 `approvalRules` 原样沿用有效配置。
    #[test]
    fn disabled_tools_and_rules_pass_through() {
        let effective = effective_config();
        let tightened = tighten_tool_config(
            effective.clone(),
            &overlay(
                Some(ToolTierDto::Sandbox),
                Some(ApprovalLevelDto::None),
                None,
            ),
        );
        assert_eq!(tightened.disabled_tools, effective.disabled_tools);
        assert_eq!(tightened.approval_rules, effective.approval_rules);
    }

    /// C6：同一覆盖重复应用结果不变（幂等）。
    #[test]
    fn tightening_is_idempotent() {
        let once = tighten_tool_config(
            effective_config(),
            &overlay(
                Some(ToolTierDto::Os),
                Some(ApprovalLevelDto::DangerousOnly),
                Some(vec!["read_file".to_string(), "write_file".to_string()]),
            ),
        );
        let twice = tighten_tool_config(
            once.clone(),
            &overlay(
                Some(ToolTierDto::Os),
                Some(ApprovalLevelDto::DangerousOnly),
                Some(vec!["read_file".to_string(), "write_file".to_string()]),
            ),
        );
        assert_eq!(twice, once);
    }

    /// A4：三段全继承的覆盖与「无覆盖」逐字段相同，装配口径零漂移。
    #[test]
    fn all_inherit_overlay_changes_nothing() {
        let effective = effective_config();
        let tightened = tighten_tool_config(effective.clone(), &overlay(None, None, None));
        assert_eq!(tightened, effective);
    }

    /// C8：非 agent 链路有效配置为契约缺省，覆盖不会让 chat 拿到工具。
    #[test]
    fn overlay_never_widens_non_agent_default() {
        let effective = resolve_effective_tool_config(Some("chat"), None, None);
        let tightened = tighten_tool_config(
            effective,
            &overlay(
                Some(ToolTierDto::External),
                Some(ApprovalLevelDto::None),
                Some(vec!["read_file".to_string()]),
            ),
        );
        assert!(tightened.enabled_tools.is_empty());
        assert_eq!(tightened.max_tool_tier, ToolTierDto::Sandbox);
        assert_eq!(tightened.approval_level, ApprovalLevelDto::None);
    }
}
