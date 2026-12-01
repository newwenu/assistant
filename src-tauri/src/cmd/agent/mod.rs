use std::sync::Arc;

use tauri::{command, AppHandle, Manager};

use assistant_agent::chat_options::ReasoningOverride;
use assistant_agent::kernel::{
    EventSink, TurnContext, TurnEvent, TurnInputSource, TurnSpec, TurnTasks,
};
use assistant_agent::multimodal;
use assistant_orchestrator::TurnTap;
use assistant_storage::attachment_store::AttachmentStore;
use assistant_tools::{ApprovalDecision, QuestionAnswerItem};

use crate::adapters::{build_turn_runner, TappedSink, TauriEventSink, TauriInputSource};
use crate::protocol::{
    AgentQuestionAnswerDto, AgentToolCallDto, CommandErrorCodeDto, CommandErrorDto,
    SendChatMessageArgsDto, ToolApprovalDecisionDto, ToolApprovalKindDto, ToolDescriptorDto,
};

#[command]
pub async fn send_agent_message(
    app: AppHandle,
    conversation_id: String,
    args: SendChatMessageArgsDto,
) -> Result<(), CommandErrorDto> {
    // 缺省配置即 deny-by-default：空白名单 → 空工具集，模型看不到任何工具。
    // 装配入口唯一（`assemble_turn_tools`），编排节点走同一实现。
    // 手动发送不传节点覆盖：配置由前端整份下发（I90 §6 S1 / J4）。
    let tool_config = args.tool_config.clone().unwrap_or_default();
    let assembled = crate::adapters::assemble_turn_tools(
        &app,
        &conversation_id,
        Some(&tool_config),
        None,
        None,
    )
    .await?;

    let spec = agent_turn_spec_with_tools(assembled.specs);
    // 普通发送不挂 tap：零行为变化，归属键仅编排层需要。
    start_turn(
        &app,
        &conversation_id,
        args,
        spec,
        Some(assembled.exec),
        None,
    )
    .await
    .map(|_| ())
}

/// 能力未就绪 / 装配失败：命令层显式降级为 `InternalError`（不 panic、不静默）。
fn cap_error(error: crate::boot::CapErr) -> CommandErrorDto {
    CommandErrorDto::new(CommandErrorCodeDto::InternalError, error.to_string())
}

#[command]
pub fn cancel_agent(app: AppHandle, conversation_id: String) -> Result<(), CommandErrorDto> {
    let tasks = app.state::<Arc<TurnTasks>>().inner().clone();
    tasks.cancel(&conversation_id);
    Ok(())
}

/// 审批回填：把前端卡片上的决策投递给正在等待的网关。
///
/// 只做「找到挂起点 → 投递」，不在这里写 `permission_grants`：
/// `AllowSession` / `AllowAlways` 落授权由 `ToolGateway` 统一处理，命令层不重复。
/// 找不到挂起点（已超时 / 已决策 / `conversationId` 不匹配）返回错误，
/// 让前端知道这次点击无效，而不是假装成功。
#[command]
pub fn resolve_agent_tool_call(
    app: AppHandle,
    args: ToolApprovalDecisionDto,
) -> Result<(), CommandErrorDto> {
    let pending = crate::boot::pending_approval(&app).map_err(cap_error)?;
    let decision = match args.decision {
        ToolApprovalKindDto::Approve => ApprovalDecision::Approve,
        ToolApprovalKindDto::Deny => ApprovalDecision::Deny {
            reason: args.reason.clone(),
        },
        ToolApprovalKindDto::AllowSession => ApprovalDecision::AllowSession,
        ToolApprovalKindDto::AllowAlways => ApprovalDecision::AllowAlways,
    };
    if pending.resolve(&args.call_id, &args.conversation_id, decision) {
        Ok(())
    } else {
        Err(CommandErrorDto::new(
            CommandErrorCodeDto::NoPendingInteraction,
            assistant_i18n::t("agent.no_pending_interaction"),
        ))
    }
}

/// 提问回填：把前端卡片上的答案投递给正在等待的 `ask_user`。
///
/// 与 `resolve_agent_tool_call` 对称：只做「找到挂起点 → 投递」，
/// 收口（超时 / 取消 / 继续执行）全部在工具与 turn 侧完成。
/// 提交无效（已超时 / 已作答 / 会话不匹配 / 答案条数不符）返回错误，
/// 让前端提示这次提交无效，而不是假装成功。
#[command]
pub fn resolve_agent_question(
    app: AppHandle,
    args: AgentQuestionAnswerDto,
) -> Result<(), CommandErrorDto> {
    let pending = crate::boot::pending_question(&app).map_err(cap_error)?;
    let answers: Vec<QuestionAnswerItem> = args
        .answers
        .into_iter()
        .map(|item| QuestionAnswerItem::new(item.selected, item.other))
        .collect();
    pending
        .resolve(&args.call_id, &args.conversation_id, answers)
        .map_err(|_msg| {
            CommandErrorDto::new(
                CommandErrorCodeDto::NoPendingInteraction,
                assistant_i18n::t("agent.no_pending_interaction"),
            )
        })
}

/// 挂起提问的补拉：窗口重连 / 切回运行中的会话时，用快照重建 `ask_user` 卡片。
///
/// 提问事件是广播、不重放：前端漏收（事件早于 `setActiveAttemptId`、窗口重建、
/// 会话切换回来）就再也无从得知，后端只能等到超时。补拉是唯一恢复途径，
/// 因此 `timeoutMs` 由后端改写为剩余时长，前端倒计时与真实 deadline 对齐。
#[command]
pub fn list_pending_questions(
    app: AppHandle,
    conversation_id: String,
) -> Result<Vec<AgentToolCallDto>, String> {
    let pending = crate::boot::pending_question(&app).map_err(|e| e.to_string())?;
    Ok(pending.snapshot(&conversation_id))
}

/// 工具装配清单：返回全部 `agent` 受众工具（含 `tier`），供 `ToolConfigPanel` 分组多选。
///
/// 不按层级上限过滤：面板要能显示「已选但超出上限、将被忽略」的工具。
/// 白名单仍由 `resolve_available_tools` 在发送时按 `max_tool_tier` 过滤，二者口径不同。
#[command]
pub async fn list_available_tools(app: AppHandle) -> Result<Vec<ToolDescriptorDto>, String> {
    let registry = crate::boot::tools(&app).map_err(|e| e.to_string())?;
    Ok(registry
        .agent_tool_descriptors()
        .await
        .into_iter()
        .map(ToolDescriptorDto::from)
        .collect())
}

/// 编排层发起的 turn 与 `send_agent_message` 同构：agent 链路，工具集由调用方装配后注入。
///
/// 单独抽出是为了让 `TurnSpec` 的构造点仍唯一落在命令层（INV1 / O1），
/// 适配层只做端口映射，不自己造 spec；工具可用性判断也不进编排层（INV2）。
pub(crate) fn agent_turn_spec_with_tools(
    tools: Vec<assistant_providers::types::ToolSpec>,
) -> TurnSpec {
    let mut spec = TurnSpec::agent();
    spec.tools = Some(tools);
    spec
}

/// 宿主受理一次 turn 后回传给调用方的归属键。
///
/// `turn_id` 只在进程内用于把 tap 回调对回节点；审计与 token 归因一律走
/// `assistant_message_id`（数据库主键，跨重启稳定）。
pub(crate) struct StartedTurnInfo {
    pub turn_id: String,
    pub assistant_message_id: String,
    /// 轮内序号；`None` = 无坐标（与 `TauriEventSink::with_turn_coords` 同口径）。
    pub turn_index: Option<u32>,
}

/// 宿主对一次发送只做四件事：入参校验、建消息、`begin`、`spawn`。
/// 其余编排全部在内核里，`spec` 是唯一的链路差异来源。
///
/// `tap` 只旁路终态观测：不改变事件流，也不改变 turn 终态（失败不回灌）。
pub(crate) async fn start_turn(
    app: &AppHandle,
    conversation_id: &str,
    args: SendChatMessageArgsDto,
    spec: TurnSpec,
    tool_exec: Option<Arc<dyn assistant_agent::agent::round_executor::ToolExecutionPort>>,
    tap: Option<Arc<dyn TurnTap>>,
) -> Result<StartedTurnInfo, CommandErrorDto> {
    let SendChatMessageArgsDto {
        content,
        mode_id,
        branch_point_message_id,
        provider_id,
        model_id,
        reasoning_level,
        tool_config: _,
    } = args;

    let content = validate_and_preprocess(app, &content).await?;

    // `begin` 先于建消息：`Reject` 链路被拒时不得在库里留下孤儿消息。
    let tasks = app.state::<Arc<TurnTasks>>().inner().clone();
    let (turn_id, _token) = tasks.begin(conversation_id, spec.on_busy).map_err(|_| {
        CommandErrorDto::new(
            CommandErrorCodeDto::SessionBusy,
            assistant_i18n::t("chat.session_busy"),
        )
    })?;

    let inserted = {
        let state = app.state::<crate::db_state::DbState>();
        let attachments = app.state::<AttachmentStore>().inner().clone();
        super::get_db_conn(&state)
            .map_err(|msg| CommandErrorDto::new(CommandErrorCodeDto::StorageFailure, msg))
            .and_then(|conn| {
                super::chat::insert::insert_chat_messages(
                    &conn,
                    &attachments,
                    super::chat::insert::InsertChatInput {
                        conversation_id,
                        content: &content,
                        branch_point_message_id: branch_point_message_id.as_deref(),
                        provider_id: &provider_id,
                        model_id: &model_id,
                        mode_id: mode_id.as_deref(),
                    },
                )
            })
    };
    let inserted = match inserted {
        Ok(inserted) => inserted,
        Err(err) => {
            tasks.finish(conversation_id, &turn_id);
            return Err(err);
        }
    };

    let base_sink: Arc<dyn EventSink> = Arc::new(
        TauriEventSink::new(
            app.clone(),
            spec.route,
            conversation_id,
            inserted.assistant_msg_id.clone(),
        )
        .with_user_message_content(&content)
        .with_turn_coords(inserted.turn_index, Some(inserted.iteration)),
    );

    // tap 只旁路终态，不替换 sink：事件仍由 `TauriEventSink` 原样广播。
    let sink: Arc<dyn EventSink> = match tap {
        Some(tap) => Arc::new(TappedSink::new(base_sink, tap)),
        None => base_sink,
    };

    if let Some(user_msg_id) = inserted.user_msg_id.clone() {
        sink.emit(TurnEvent::UserMessageConfirmed {
            conversation_id: conversation_id.to_string(),
            user_msg_id,
        });
    }

    let input: Arc<dyn TurnInputSource> = Arc::new(TauriInputSource::new(
        app.clone(),
        mode_id,
        ReasoningOverride {
            level: reasoning_level,
        },
    ));
    let runner = build_turn_runner(app, sink, input, tool_exec).map_err(cap_error)?;

    let ctx = TurnContext::new(
        conversation_id,
        turn_id.clone(),
        inserted.assistant_msg_id.clone(),
        inserted.turn_index,
    );

    tauri::async_runtime::spawn(async move {
        let outcome = runner.run(&ctx, &spec).await;
        log::debug!(
            "turn {} finished: status={:?} iterations={} model_calls={}",
            ctx.turn_id,
            outcome.status,
            outcome.iterations,
            outcome.model_calls
        );
    });

    Ok(StartedTurnInfo {
        turn_id,
        assistant_message_id: inserted.assistant_msg_id,
        turn_index: inserted.turn_index,
    })
}

async fn validate_and_preprocess(
    app: &AppHandle,
    content: &str,
) -> Result<String, CommandErrorDto> {
    if super::chat::insert::is_content_empty(content) {
        return Err(CommandErrorDto::new(
            CommandErrorCodeDto::Validation,
            assistant_i18n::t("chat.empty_content"),
        ));
    }

    let attachment_store = app.state::<AttachmentStore>();
    let config = multimodal::MultimodalConfig::trusted_channel_input();
    let content = multimodal::admit_attachments(content, &attachment_store, &config)
        .await
        .map_err(super::command_error_from_agent)?;

    Ok(content)
}
