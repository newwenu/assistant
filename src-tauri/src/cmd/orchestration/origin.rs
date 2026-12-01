// 参考: docs/store/I69b-agent-orchestration-contract-spec.md §2.2 / §4.5 — 来源会话的编排语义。
// 编排的 run 容器是「一次活动」，名字在创建时就定好（模板名 + 发起时刻）；
// 不复用 chat 的 `create_conversation`：它的 `title_source = placeholder` 语义是
// 「等首条用户消息来命名」，而编排节点不经过 `sendMessage`（K9），占位标题永远不会被改写。

use chrono::{DateTime, Local};
use tauri::{command, AppHandle};
use uuid::Uuid;

use assistant_i18n::t;
use assistant_storage::{
    conversations::{self, ConversationRow},
    orchestration::with_conn,
    providers as provider_store,
};

use crate::boot::access;
use crate::cmd::conversation::emit_list_changed;
use crate::protocol::{CommandErrorCodeDto, CommandErrorDto, ConversationListChangeKindDto};

/// 编排的命名来源：既不是 `placeholder`（无需等待首条消息），
/// 也不是 `fallback`（不是从消息截断而来），留给编排域自己的取值。
const ORIGIN_TITLE_SOURCE: &str = "workflow";

/// 编排活动名：`模板名 · MM-DD HH:mm`；模板名为空时只留时刻，不留悬空分隔符。
fn origin_title(template_name: &str, now: DateTime<Local>) -> String {
    let stamp = now.format("%m-%d %H:%M").to_string();
    let name = template_name.trim();
    if name.is_empty() {
        stamp
    } else {
        format!("{name} · {stamp}")
    }
}

/// 来源会话工作区（I90 §7 D6–D7）：`null` / 空串即未配置，按「不传」处理（空串入库）；
/// 有值必须过唯一校验入口 `validate_workspace_root`，落库取 `canonicalize` 原样。
///
/// 校验在落库之前完成：非法路径直接失败，不留下一个没有工作区的来源会话。
fn origin_workspace_of(raw: Option<&str>) -> Result<String, CommandErrorDto> {
    let Some(value) = raw else {
        return Ok(String::new());
    };
    if value.trim().is_empty() {
        return Ok(String::new());
    }
    crate::tool_setup::validate_workspace_root(value).ok_or_else(|| {
        CommandErrorDto::new(
            CommandErrorCodeDto::Validation,
            t("error.workspace_invalid"),
        )
    })
}

/// 建来源会话：编排域自己的创建入口，标题与 `title_source` 都由编排语义决定。
#[command]
pub fn create_workflow_origin_conversation(
    app: AppHandle,
    template_id: String,
    provider_id: String,
    model_id: String,
    mode_id: Option<String>,
    workspace_root: Option<String>,
) -> Result<String, CommandErrorDto> {
    let workspace_root = origin_workspace_of(workspace_root.as_deref())?;
    let template = super::template::load_template(&app, &template_id)?;
    let conn = access::orchestration_ledger(&app)
        .map_err(|err| CommandErrorDto::internal(err.to_string()))?
        .conn();

    let provider_exists = with_conn(&conn, |conn| {
        provider_store::get_provider_by_id(conn, &provider_id).map(|row| row.is_some())
    })
    .map_err(storage_failure)?;
    if !provider_exists {
        return Err(CommandErrorDto::new(
            CommandErrorCodeDto::Validation,
            t("error.provider_not_found"),
        ));
    }

    let id = Uuid::new_v4().to_string();
    let now = Local::now();
    let row = ConversationRow {
        id: id.clone(),
        title: origin_title(&template.name, now),
        title_source: ORIGIN_TITLE_SOURCE.to_string(),
        provider_id: Some(provider_id),
        model_id,
        system_prompt: None,
        is_pinned: false,
        sort_order: 0,
        generation: 0,
        created_at: now.timestamp_millis(),
        updated_at: now.timestamp_millis(),
        is_full: false,
        active_branch_id: None,
        mode_id,
        tool_config_json: None,
        workspace_root,
    };
    with_conn(&conn, |conn| conversations::insert_conversation(conn, &row))
        .map_err(storage_failure)?;

    emit_list_changed(
        &app,
        ConversationListChangeKindDto::Created,
        Some(id.clone()),
        None,
    );
    Ok(id)
}

fn storage_failure(message: String) -> CommandErrorDto {
    log::warn!("workflow 来源会话落库失败: {message}");
    CommandErrorDto::new(
        CommandErrorCodeDto::StorageFailure,
        t("workflow.storage_failure"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(year, month, day, hour, minute, 0)
            .unwrap()
    }

    #[test]
    fn origin_title_carries_template_name_and_stamp() {
        let title = origin_title("代码评审", at(2026, 11, 29, 16, 8));
        assert_eq!(title, "代码评审 · 11-29 16:08");
    }

    #[test]
    fn origin_title_falls_back_to_stamp_without_name() {
        let title = origin_title("   ", at(2026, 11, 29, 16, 8));
        assert_eq!(title, "11-29 16:08");
        assert!(!title.contains('·'));
    }

    #[test]
    fn origin_title_pads_single_digit_fields() {
        let title = origin_title("整理", at(2026, 3, 4, 5, 6));
        assert_eq!(title, "整理 · 03-04 05:06");
    }

    /// A7：未配置（`null` / 空串）按「不传」处理，入库为空串。
    #[test]
    fn origin_workspace_treats_absent_values_as_unset() {
        assert_eq!(origin_workspace_of(None).expect("未配置合法"), "");
        assert_eq!(origin_workspace_of(Some("   ")).expect("空串合法"), "");
    }

    /// A7：合法目录落库为 `canonicalize` 原样（含平台前缀），不做展示层美化。
    #[test]
    fn origin_workspace_stores_the_canonical_path() {
        let dir = tempfile::tempdir().expect("临时目录应可创建");
        let raw = dir.path().to_string_lossy().to_string();
        let stored = origin_workspace_of(Some(&raw)).expect("合法目录");
        let canonical = std::fs::canonicalize(dir.path()).expect("可规范化");
        assert_eq!(stored, canonical.to_string_lossy());
    }

    /// A7：非法路径（不存在 / 相对 / 指向文件）返回 `error.workspace_invalid`，
    /// 且校验先于落库，命令不会留下一个没有工作区的来源会话。
    #[test]
    fn origin_workspace_rejects_invalid_paths() {
        let missing =
            std::env::temp_dir().join(format!("assistant-origin-missing-{}", std::process::id()));
        let invalid = [
            missing.to_string_lossy().to_string(),
            "relative/dir".to_string(),
        ];
        for raw in invalid {
            let err = origin_workspace_of(Some(&raw)).expect_err("非法路径必须失败");
            assert_eq!(err.message, t("error.workspace_invalid"));
            assert_eq!(err.code, CommandErrorCodeDto::Validation);
        }
        let dir = tempfile::tempdir().expect("临时目录应可创建");
        let file = dir.path().join("a.txt");
        std::fs::write(&file, b"x").expect("可写文件");
        let raw = file.to_string_lossy().to_string();
        let err = origin_workspace_of(Some(&raw)).expect_err("文件不是目录");
        assert_eq!(err.message, t("error.workspace_invalid"));
    }
}
