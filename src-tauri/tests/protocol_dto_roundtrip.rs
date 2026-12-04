use assistant_app::protocol::{
    AgentModeDto, AgentModeKindDto, AgentToolCallDto, AgentToolCallPayloadDto, AppConfDto,
    ApprovalLevelDto, ApprovalRuleDto, ApprovalRuleEffectDto, CapabilitySourceDto,
    CapabilitySupportDto, ChatDeltaPayloadDto, ChatRegeneratePayloadDto, ChatStreamStartPayloadDto,
    CommandErrorCodeDto, CommandErrorDto, ConversationDetailDto, ConversationDto,
    ConversationPatchDto, ConversationQueryModeDto, ConversationQueryOptsDto,
    ConversationTerminatedPayloadDto, ConversationToolConfigDto, ConversationUnlockedPayloadDto,
    InstallMascotAssetResultDto, MascotConfDto, MessageDto, MessageStatusDto, MessageToolCallDto,
    MessageToolCallStatusDto, ModelCapabilityDto, ModelConfigDto, ModelEffortSupportDto,
    MousePositionDto, OrbConfDto, OsToolExecRequestDto, OsToolResultDto, ProviderErrorPayloadDto,
    ProviderListDto, ReasoningLevelsDto, ResolvedThemeDto, RetryNotificationDto, ScreenRectDto,
    ScreenSizeDto, SendChatMessageArgsDto, SessionStateChangedPayloadDto, SessionStateDto,
    SettingProviderChangedActionDto, SettingProviderChangedPayloadDto, ShortcutWarningPayloadDto,
    ThemeChangedPayloadDto, TokenUsageDto, ToolErrorKindDto, ToolResultCompactDto, ToolTierDto,
    TurnPhaseDto,
};
use assistant_providers::base::ProviderError;
use assistant_storage::agent_modes::AgentModeRow;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

fn roundtrip<T: Serialize + for<'de> Deserialize<'de> + PartialEq + std::fmt::Debug>(value: &T) {
    let json = serde_json::to_string(value).unwrap();
    let back: T = serde_json::from_str(&json).unwrap();
    assert_eq!(*value, back, "round-trip failed for {}", json);
}

#[test]
fn conversation_dto_roundtrip() {
    let dto = ConversationDto {
        id: "c1".into(),
        title: "Test".into(),
        title_source: "placeholder".into(),
        provider_id: None,
        model_id: "gpt-4".into(),
        system_prompt: None,
        is_pinned: false,
        sort_order: 0,
        generation: 0,
        created_at: 1000,
        updated_at: 1000,
        is_full: false,
        active_branch_id: None,
        mode_id: None,
        workspace_root: String::new(),
        tool_config: None,
    };
    roundtrip(&dto);
    let json = serde_json::to_string(&dto).unwrap();
    assert!(json.contains("titleSource"), "camelCase rename: {}", json);
    assert!(!json.contains("title_source"), "no snake_case: {}", json);
}

#[test]
fn message_dto_roundtrip() {
    let dto = MessageDto {
        id: "m1".into(),
        conversation_id: "c1".into(),
        role: "user".into(),
        content: "hello".into(),
        tokens: None,
        timestamp: 1000,
        parent_id: None,
        is_pinned: false,
        reasoning: None,
        sibling_index: 0,
        sibling_count: None,
        provider_id: None,
        model_id: None,
        mode_id: None,
        status: MessageStatusDto::Completed,
        tool_calls: Vec::new(),
        turn_index: Some(1),
        iteration: 0,
    };
    roundtrip(&dto);
    let json = serde_json::to_string(&dto).unwrap();
    assert!(json.contains("conversationId"), "camelCase: {}", json);
    assert!(json.contains("\"turnIndex\":1"), "turnIndex: {}", json);
    assert!(json.contains("\"iteration\":0"), "iteration: {}", json);
}

#[test]
fn message_dto_roundtrip_keeps_tool_call_terminal_states() {
    let dto = MessageDto {
        id: "m1".into(),
        conversation_id: "c1".into(),
        role: "assistant".into(),
        content: String::new(),
        tokens: None,
        timestamp: 1000,
        parent_id: None,
        is_pinned: false,
        reasoning: None,
        sibling_index: 0,
        sibling_count: None,
        provider_id: None,
        model_id: None,
        mode_id: None,
        status: MessageStatusDto::Interrupted,
        turn_index: None,
        iteration: 1,
        tool_calls: vec![
            MessageToolCallDto {
                call_id: "call_1".into(),
                name: "fs_read".into(),
                arguments: serde_json::json!({ "path": "a" }),
                status: MessageToolCallStatusDto::Success,
                result: Some("ok".into()),
                compact: None,
            },
            MessageToolCallDto {
                call_id: "call_2".into(),
                name: "fs_write".into(),
                arguments: serde_json::Value::Null,
                status: MessageToolCallStatusDto::Cancelled,
                result: None,
                compact: None,
            },
        ],
    };
    roundtrip(&dto);
    let json = serde_json::to_string(&dto).unwrap();
    assert!(
        json.contains("\"callId\":\"call_1\""),
        "camelCase: {}",
        json
    );
    assert!(
        json.contains("\"status\":\"success\"") && json.contains("\"status\":\"cancelled\""),
        "snake_case enum: {}",
        json
    );
    assert!(
        json.contains("\"result\":null"),
        "output Option keeps the key with null: {}",
        json
    );
}

#[test]
fn message_status_dto_maps_db_values_and_falls_back_to_completed() {
    assert_eq!(
        MessageStatusDto::from_db("streaming"),
        MessageStatusDto::Streaming
    );
    assert_eq!(
        MessageStatusDto::from_db("completed"),
        MessageStatusDto::Completed
    );
    assert_eq!(
        MessageStatusDto::from_db("interrupted"),
        MessageStatusDto::Interrupted
    );
    assert_eq!(
        MessageStatusDto::from_db("failed"),
        MessageStatusDto::Failed
    );
    assert_eq!(
        MessageStatusDto::from_db("future-unknown-status"),
        MessageStatusDto::Completed,
        "未知取值必须兜底 completed，不得把存量数据读成终态之外的态"
    );

    let json = serde_json::to_string(&MessageStatusDto::Interrupted).unwrap();
    assert_eq!(json, "\"interrupted\"", "wire 形态为 snake_case");
}

#[test]
fn token_usage_dto_roundtrip_keeps_context_window() {
    let dto = TokenUsageDto {
        prompt_tokens: 10,
        completion_tokens: 20,
        total_tokens: 30,
        cache_read_tokens: None,
        cache_write_tokens: None,
        reasoning_tokens: None,
        context_window_tokens: Some(128000),
    };
    roundtrip(&dto);
}

#[test]
fn retry_notification_dto_roundtrip() {
    let dto = RetryNotificationDto {
        attempt: 1,
        max_attempts: 3,
        delay_ms: 1000,
        message: "retry".into(),
        error_code: None,
    };
    roundtrip(&dto);
    let json = serde_json::to_string(&dto).unwrap();
    assert!(json.contains("maxAttempts"), "camelCase: {}", json);
    assert!(json.contains("delayMs"), "camelCase: {}", json);
}

#[test]
fn provider_error_payload_dto_roundtrip() {
    let dto = ProviderErrorPayloadDto {
        code: CommandErrorCodeDto::RateLimited,
        message: "rate limited".into(),
        retry_after_ms: Some(5000),
        retryable: true,
        http_status: None,
        provider: None,
        provider_code: None,
    };
    roundtrip(&dto);
    let json = serde_json::to_string(&dto).unwrap();
    assert!(json.contains("retryAfterMs"), "camelCase: {}", json);
}

#[test]
fn command_error_dto_roundtrip() {
    let dto = CommandErrorDto::new(CommandErrorCodeDto::Validation, "content is empty");
    roundtrip(&dto);
    let json = serde_json::to_string(&dto).unwrap();
    assert!(
        json.contains("\"retryAfterMs\":null"),
        "None field present as null: {}",
        json
    );
    assert!(
        json.contains("\"code\":\"Validation\""),
        "PascalCase: {}",
        json
    );
    assert!(json.contains("\"retryable\":false"), "derived: {}", json);
}

#[test]
fn command_error_dto_from_provider_error_keeps_retry_after_ms() {
    let dto = CommandErrorDto::from(ProviderError::RateLimited {
        retry_after_ms: Some(5000),
    });
    roundtrip(&dto);
    assert_eq!(dto.code, CommandErrorCodeDto::RateLimited);
    assert_eq!(dto.retry_after_ms, Some(5000), "倒计时必须保留");
    assert!(dto.retryable, "可重试由码推导");
}

#[test]
fn command_error_code_retryable_matrix() {
    use CommandErrorCodeDto::*;
    let retryable = [
        RateLimited,
        NetworkError,
        Timeout,
        ServerError,
        StreamError,
        SessionBusy,
    ];
    for code in retryable {
        assert!(code.is_retryable(), "{:?} 应可重试", code);
    }
    let non_retryable = [
        ApiKeyMissing,
        AuthFailed,
        ModelNotFound,
        ContextOverflow,
        RequestRejected,
        ParseError,
        Cancelled,
        InternalError,
        ConversationNotFound,
        ProviderNotFound,
        Validation,
        StorageFailure,
        NoPendingInteraction,
    ];
    for code in non_retryable {
        assert!(!code.is_retryable(), "{:?} 不应可重试", code);
    }
}

#[test]
fn agent_mode_dto_roundtrip() {
    let dto = AgentModeDto {
        id: "mode1".into(),
        name: "Agent".into(),
        description: "agent mode".into(),
        kind: AgentModeKindDto::Agent,
        prompt: "prompt".into(),
        model: None,
        temperature: None,
        max_tokens: None,
        reasoning_enabled: None,
        reasoning_effort: None,
        presentation_rank: 0,
        is_builtin: true,
        created_at: 1000,
        updated_at: 1000,
        tool_config: ConversationToolConfigDto::default(),
        avatar: None,
    };
    roundtrip(&dto);
    let json = serde_json::to_string(&dto).unwrap();
    assert!(json.contains("presentationRank"), "camelCase: {}", json);
    assert!(json.contains("isBuiltin"), "camelCase: {}", json);
    assert!(json.contains("toolConfig"), "camelCase: {}", json);
}

fn mode_row_without_tool_config(id: &str) -> AgentModeRow {
    AgentModeRow {
        id: id.into(),
        name: "mode".into(),
        description: String::new(),
        kind: "agent".into(),
        prompt: String::new(),
        model: None,
        temperature: None,
        max_tokens: None,
        reasoning_enabled: None,
        reasoning_effort: None,
        presentation_rank: 0,
        is_builtin: true,
        created_at: 1000,
        updated_at: 1000,
        tool_config_json: None,
        avatar: None,
    }
}

#[test]
fn agent_mode_tool_config_falls_back_to_contract_default() {
    let dto = AgentModeDto::from(&mode_row_without_tool_config("builtin-agent"));
    assert_eq!(dto.tool_config, ConversationToolConfigDto::default());
}

#[test]
fn conversation_tool_config_dto_roundtrip_locks_disk_shape() {
    let dto = ConversationToolConfigDto {
        max_tool_tier: ToolTierDto::External,
        approval_level: ApprovalLevelDto::WorkspaceWrite,
        enabled_tools: vec!["fs_read".into()],
        disabled_tools: vec!["shell_exec".into()],
        approval_rules: vec![ApprovalRuleDto {
            action: "execute".into(),
            resource: "**".into(),
            effect: ApprovalRuleEffectDto::Ask,
        }],
    };
    roundtrip(&dto);
    let json = serde_json::to_string(&dto).unwrap();
    for key in [
        "maxToolTier",
        "approvalLevel",
        "enabledTools",
        "disabledTools",
        "approvalRules",
    ] {
        assert!(json.contains(key), "D1 全字段 camelCase，缺 {key}: {json}");
    }
    assert!(
        json.contains("\"effect\":\"ask\""),
        "封闭集合 wire 形态为 camelCase: {json}"
    );
}

#[test]
fn conversation_tool_config_dto_decodes_legacy_json_without_approval_rules() {
    let legacy = r#"{"maxToolTier":"external","approvalLevel":"workspace_write","enabledTools":[],"disabledTools":[]}"#;
    let decoded: ConversationToolConfigDto =
        serde_json::from_str(legacy).expect("旧 JSON 缺 approvalRules 仍可解析");
    assert!(
        decoded.approval_rules.is_empty(),
        "缺省字段在旧 JSON 上按 [] 解析"
    );
    let encoded = serde_json::to_value(&decoded).unwrap();
    assert_eq!(
        encoded.get("approvalRules"),
        Some(&serde_json::json!([])),
        "回写恒含 approvalRules 键"
    );
}

#[test]
fn provider_list_dto_roundtrip() {
    let dto = ProviderListDto {
        id: "p1".into(),
        name: "OpenAI".into(),
        type_: "openai".into(),
        base_url: "https://api.openai.com".into(),
        api_key_masked: "sk-****1234".into(),
        models: vec![ModelConfigDto {
            id: "gpt-4".into(),
            name: "GPT-4".into(),
            owned_by: "openai".into(),
            context_window: Some(128000),
            input_modalities: vec!["text".into(), "image".into()],
            reasoning_levels: Some(ReasoningLevelsDto {
                toggle: false,
                efforts: vec!["low".into(), "medium".into(), "high".into()],
            }),
            vision: Some(ModelCapabilityDto {
                support: CapabilitySupportDto::Supported,
                source: CapabilitySourceDto::Api,
            }),
            pdf: Some(ModelCapabilityDto {
                support: CapabilitySupportDto::Unsupported,
                source: CapabilitySourceDto::Catalog,
            }),
            attachment: None,
        }],
        default_model: "gpt-4".into(),
        updated_at: 1000,
        effort_support: vec![ModelEffortSupportDto {
            model_id: "gpt-4".into(),
            expressible: vec!["low".into(), "medium".into(), "high".into()],
            unsupported: vec!["minimal".into()],
        }],
    };
    roundtrip(&dto);
    let json = serde_json::to_string(&dto).unwrap();
    assert!(json.contains("baseUrl"), "camelCase: {}", json);
    assert!(json.contains("apiKeyMasked"), "camelCase: {}", json);
    assert!(json.contains("inputModalities"), "camelCase: {}", json);
    assert!(json.contains("defaultModel"), "camelCase: {}", json);
    assert!(json.contains("reasoningLevels"), "camelCase: {}", json);
    assert!(json.contains("effortSupport"), "camelCase: {}", json);
}

#[test]
fn model_config_dto_accepts_legacy_models_json() {
    // 存量 models_json 含旧布尔模态字段，读取时折算进 inputModalities；
    // DTO 不再承载该字段（新写入只落模态列表）。
    let legacy = r#"[{"id":"gpt-4","name":"GPT-4","ownedBy":"openai","contextWindow":128000,"supportVision":true,"inputModalities":["text","image"]}]"#;
    let models = assistant_providers::types::parse_stored_models_as_dto(legacy, "test");
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].reasoning_levels, None);
    assert_eq!(
        models[0].input_modalities,
        vec!["text".to_string(), "image".to_string()]
    );

    // 旧数据只有布尔字段：折算为模态列表，能力信息不丢失
    let bool_only = r#"[{"id":"m1","name":"M1","ownedBy":"x","supportVision":true}]"#;
    let models = assistant_providers::types::parse_stored_models_as_dto(bool_only, "test");
    assert_eq!(
        models[0].input_modalities,
        vec!["text".to_string(), "image".to_string()]
    );
}

#[test]
fn conversation_detail_dto_roundtrip() {
    let dto = ConversationDetailDto {
        conversation: ConversationDto {
            id: "c1".into(),
            title: "Test".into(),
            title_source: "placeholder".into(),
            provider_id: None,
            model_id: "gpt-4".into(),
            system_prompt: None,
            is_pinned: false,
            sort_order: 0,
            generation: 0,
            created_at: 1000,
            updated_at: 1000,
            is_full: false,
            active_branch_id: None,
            mode_id: None,
            workspace_root: String::new(),
            tool_config: None,
        },
        messages: vec![],
        total_count: 0,
        records: None,
    };
    roundtrip(&dto);
}

#[test]
fn event_payload_dtos_roundtrip() {
    let start = ChatStreamStartPayloadDto {
        conversation_id: "c1".into(),
        attempt_id: "a1".into(),
        message_id: "m1".into(),
        phase: TurnPhaseDto::Thinking,
        turn_index: Some(3),
        iteration: Some(1),
    };
    roundtrip(&start);
    let start_json = serde_json::to_string(&start).unwrap();
    assert!(
        start_json.contains("\"turnIndex\":3") && start_json.contains("\"iteration\":1"),
        "coords are wire facts: {start_json}"
    );

    let terminated = ConversationTerminatedPayloadDto {
        conversation_id: "c1".into(),
        is_full: true,
    };
    roundtrip(&terminated);

    let unlocked = ConversationUnlockedPayloadDto {
        conversation_id: "c1".into(),
    };
    roundtrip(&unlocked);

    let regenerate = ChatRegeneratePayloadDto {
        conversation_id: "c1".into(),
        deleted_message_id: "m1".into(),
    };
    roundtrip(&regenerate);

    for state in [
        SessionStateDto::Idle,
        SessionStateDto::Processing {
            turn_id: "t1".into(),
            phase: TurnPhaseDto::ToolCalling,
        },
        SessionStateDto::Error {
            message: "boom".into(),
            recoverable: true,
        },
    ] {
        let session_state = SessionStateChangedPayloadDto {
            conversation_id: "c1".into(),
            turn_id: "t1".into(),
            state,
        };
        roundtrip(&session_state);
    }
}

#[test]
fn setting_dtos_roundtrip() {
    let provider_changed = SettingProviderChangedPayloadDto {
        action: SettingProviderChangedActionDto::ProviderSaved,
        id: None,
    };
    roundtrip(&provider_changed);

    let shortcut = ShortcutWarningPayloadDto {
        id: "s1".into(),
        binding: "Ctrl+K".into(),
        error: "conflict".into(),
    };
    roundtrip(&shortcut);

    let theme = ThemeChangedPayloadDto {
        resolved: ResolvedThemeDto::Dark,
    };
    roundtrip(&theme);
}

#[test]
fn orb_dtos_roundtrip() {
    let mouse = MousePositionDto {
        client_x: 100,
        client_y: 200,
    };
    roundtrip(&mouse);
    let json = serde_json::to_string(&mouse).unwrap();
    assert!(json.contains("clientX"), "camelCase: {}", json);

    let screen = ScreenSizeDto {
        screen: ScreenRectDto {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        },
    };
    roundtrip(&screen);
}

#[test]
fn os_tool_dtos_roundtrip() {
    let request = OsToolExecRequestDto {
        tool: "fs_link".into(),
        action: "create".into(),
        params: serde_json::json!({ "source": "a", "target": "b", "kind": "symlink" }),
    };
    roundtrip(&request);

    let ok = OsToolResultDto {
        ok: true,
        data: Some(serde_json::json!({ "created": true })),
        result_for_assistant: Some("created".into()),
        error: None,
        error_kind: None,
    };
    roundtrip(&ok);
    let json = serde_json::to_string(&ok).unwrap();
    assert!(
        json.contains("\"error\":null"),
        "None fields present: {}",
        json
    );
    assert!(
        json.contains("\"errorKind\":null"),
        "None fields present: {}",
        json
    );

    let failed = OsToolResultDto {
        ok: false,
        data: None,
        result_for_assistant: None,
        error: Some("boom".into()),
        error_kind: Some(ToolErrorKindDto::Internal),
    };
    roundtrip(&failed);
}

#[test]
fn os_tool_exec_request_rejects_unknown_fields() {
    let err = serde_json::from_str::<OsToolExecRequestDto>(
        r#"{"tool":"fs_link","action":"create","params":{},"extra":1}"#,
    )
    .unwrap_err();
    assert!(err.to_string().contains("unknown field"), "{}", err);
}

#[test]
fn agent_tool_call_dto_roundtrip() {
    let base = |payload: AgentToolCallPayloadDto| AgentToolCallDto {
        conversation_id: "c1".into(),
        turn_id: "t1".into(),
        iteration: 2,
        call_id: "call_1".into(),
        name: "fs_read".into(),
        payload,
    };

    let started = base(AgentToolCallPayloadDto::Started { args_preview: None });
    roundtrip(&started);
    let json = serde_json::to_string(&started).unwrap();
    assert!(json.contains("\"phase\":\"started\""), "tag: {}", json);
    assert!(
        json.contains("\"argsPreview\":null"),
        "None field present: {}",
        json
    );
    assert!(
        json.contains("\"callId\":\"call_1\""),
        "camelCase: {}",
        json
    );
    assert!(
        json.contains("\"conversationId\":\"c1\""),
        "camelCase: {}",
        json
    );
    assert!(!json.contains("call_id"), "no snake_case: {}", json);

    let args = base(AgentToolCallPayloadDto::ArgsDelta {
        delta: "{\"path\":".into(),
    });
    roundtrip(&args);

    let finished = base(AgentToolCallPayloadDto::Finished {
        result: "ok".into(),
        confirmation_wait_ms: Some(120),
        compact: None,
    });
    roundtrip(&finished);
    let json = serde_json::to_string(&finished).unwrap();
    assert!(
        json.contains("\"confirmationWaitMs\":120"),
        "explicit rename: {}",
        json
    );
    assert!(
        json.contains("\"compact\":null"),
        "None field present: {}",
        json
    );

    let finished_without_wait = base(AgentToolCallPayloadDto::Finished {
        result: "ok".into(),
        confirmation_wait_ms: None,
        compact: None,
    });
    roundtrip(&finished_without_wait);
    let json = serde_json::to_string(&finished_without_wait).unwrap();
    assert!(
        json.contains("\"confirmationWaitMs\":null"),
        "None field present: {}",
        json
    );

    let failed = base(AgentToolCallPayloadDto::Failed {
        error: "boom".into(),
        error_kind: ToolErrorKindDto::Denied,
        confirmation_wait_ms: Some(7),
        compact: None,
    });
    roundtrip(&failed);
    let json = serde_json::to_string(&failed).unwrap();
    assert!(
        json.contains("\"errorKind\":\"denied\""),
        "explicit rename: {}",
        json
    );

    let failed_without_wait = base(AgentToolCallPayloadDto::Failed {
        error: "boom".into(),
        error_kind: ToolErrorKindDto::Internal,
        confirmation_wait_ms: None,
        compact: None,
    });
    roundtrip(&failed_without_wait);
}

/// 门禁 12（形态不越界）：`compact` 信封字段集固定，文档形态不得引入第二套 wire 字段。
#[test]
fn tool_result_compact_keeps_a_single_envelope_field_set() {
    let dto = ToolResultCompactDto {
        head: "ok read · a.rs · 3/3 lines".into(),
        truncated: None,
        persisted: None,
        error_kind: None,
        anchor: None,
    };
    roundtrip(&dto);

    let json = serde_json::to_value(&dto).unwrap();
    let keys: BTreeSet<&str> = json
        .as_object()
        .expect("compact envelope serializes as an object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        BTreeSet::from(["head", "truncated", "persisted", "errorKind", "anchor"]),
        "compact 信封字段集必须与设计一致，新增字段即第二套 wire 字段"
    );
}

#[test]
fn agent_tool_call_dto_rejects_unknown_fields() {
    let err = serde_json::from_str::<AgentToolCallDto>(
        r#"{"conversationId":"c1","turnId":"t1","iteration":1,"callId":"c","name":"n","payload":{"phase":"started"},"extra":1}"#,
    )
    .unwrap_err();
    assert!(err.to_string().contains("unknown field"), "{}", err);
}

#[test]
fn install_mascot_asset_result_dto_roundtrip() {
    let dto = InstallMascotAssetResultDto {
        rel_path: "rive/custom.riv".into(),
        bytes: 1024,
        version: 1700000000000,
    };
    roundtrip(&dto);
    let json = serde_json::to_string(&dto).unwrap();
    assert!(json.contains("relPath"), "camelCase: {}", json);
}

#[test]
fn output_optional_fields_are_present_as_null() {
    let dto = ChatDeltaPayloadDto {
        conversation_id: "c1".into(),
        attempt_id: "a1".into(),
        message_id: "m1".into(),
        seq: 1,
        iteration: 1,
        delta_text: None,
        delta_reasoning: None,
        finish_reason: None,
        usage: None,
        delta_retry: None,
        error: None,
    };
    let json = serde_json::to_string(&dto).unwrap();
    assert!(
        json.contains("\"deltaText\":null"),
        "None fields present: {}",
        json
    );
    assert!(
        json.contains("\"usage\":null"),
        "None fields present: {}",
        json
    );
}

#[test]
fn conversation_patch_dto_roundtrip() {
    let dto = ConversationPatchDto {
        title: Some("new title".into()),
        title_source: Some("user".into()),
        model_id: None,
        provider_id: Some("p1".into()),
        mode_id: Some("builtin-default".into()),
        tool_config: None,
        workspace_root: None,
        clear_workspace_root: None,
    };
    roundtrip(&dto);
    let json = serde_json::to_string(&dto).unwrap();
    assert!(json.contains("titleSource"), "camelCase: {}", json);
    assert!(json.contains("providerId"), "camelCase: {}", json);
    assert!(json.contains("\"modelId\":null"), "None present: {}", json);
    assert!(
        json.contains("\"modeId\":\"builtin-default\""),
        "camelCase: {}",
        json
    );
}

#[test]
fn conversation_query_opts_dto_roundtrip() {
    let dto = ConversationQueryOptsDto {
        mode: ConversationQueryModeDto::Paginated,
        limit: 50,
        before_turn_index: Some(7),
        include_records: false,
    };
    roundtrip(&dto);
    let json = serde_json::to_string(&dto).unwrap();
    assert!(json.contains("beforeTurnIndex"), "camelCase: {}", json);
    assert!(
        !json.contains("beforeTimestamp"),
        "timestamp cursor is gone: {}",
        json
    );
}

/// 落盘配置与前端配置 DTO 的键集合必须一一对应（snake_case → camelCase 归一化）。
///
/// 配置结构体决定磁盘格式，DTO 决定前端契约；任何一侧多出字段都会形成
/// 「前端看不到、后端却仍在用」的死字段（例如已删除的 `workspace_root`）。
///
/// 迁移字段（带 `skip_serializing_if` 的旧键）会让键集合随实例状态变化，
/// 若今后出现，只允许以静态清单显式排除，并断言其仍存在于结构体侧。
fn assert_dto_covers_config<C: Serialize, D: Serialize>(tag: &str, conf: &C, dto: &D) {
    fn camel_case(snake: &str) -> String {
        let mut out = String::with_capacity(snake.len());
        let mut upper_next = false;
        for ch in snake.chars() {
            if ch == '_' {
                upper_next = true;
            } else if upper_next {
                out.extend(ch.to_uppercase());
                upper_next = false;
            } else {
                out.push(ch);
            }
        }
        out
    }

    fn keys(value: &serde_json::Value) -> BTreeSet<String> {
        value
            .as_object()
            .expect("config serializes to an object")
            .keys()
            .map(|key| camel_case(key))
            .collect()
    }

    let conf_keys = keys(&serde_json::to_value(conf).unwrap());
    let dto_keys = keys(&serde_json::to_value(dto).unwrap());
    assert_eq!(conf_keys, dto_keys, "{} 与 {}Dto 字段集合不一致", tag, tag);
}

#[test]
fn config_dtos_cover_every_config_field() {
    let app = assistant_config::app_conf::AppConf::new();
    assert_dto_covers_config("AppConf", &app, &AppConfDto::from(app.clone()));

    let orb = assistant_config::orb_conf::OrbConf::new();
    assert_dto_covers_config("OrbConf", &orb, &OrbConfDto::from(orb.clone()));

    let mascot = assistant_config::mascot_conf::MascotConf::new();
    assert_dto_covers_config("MascotConf", &mascot, &MascotConfDto::from(mascot.clone()));
}

#[test]
fn send_chat_message_args_dto_minimal() {
    let args: SendChatMessageArgsDto =
        serde_json::from_str(r#"{"content":"x","providerId":"p","modelId":"m"}"#).unwrap();
    assert!(args.mode_id.is_none());
    assert!(args.branch_point_message_id.is_none());
    assert!(args.reasoning_level.is_none());
}

#[test]
fn send_chat_message_args_dto_missing_required() {
    let err = serde_json::from_str::<SendChatMessageArgsDto>(r#"{"content":"x","modelId":"m"}"#)
        .unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("missing field"), "{}", msg);
    assert!(msg.contains("providerId"), "{}", msg);
}

#[test]
fn send_chat_message_args_dto_rejects_unknown_fields() {
    let err = serde_json::from_str::<SendChatMessageArgsDto>(
        r#"{"content":"x","providerId":"p","modelId":"m","branchPointMsgId":"b"}"#,
    )
    .unwrap_err();
    assert!(err.to_string().contains("unknown field"), "{}", err);
}
