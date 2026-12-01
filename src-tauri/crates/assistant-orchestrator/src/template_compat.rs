// 参考: docs/store/I90-agent-orchestration-node-config-spec.md §10 M1–M3 / §15 K6 — 模板兼容判定。
// 纯函数叶子模块：只看原始行（版本列 + `spec_json` 文本），不依赖 `store` / `validate`，
// 逐行给三值闭集（兼容 / 版本不等 / JSON 不可解析）与尽力计数（§10 M2–M3）。

use assistant_storage::orchestration::TemplateRow;

use crate::model::SCHEMA_VERSION;

/// 不兼容原因：三值闭集的非兼容两项（§10 M2）；兼容行的判定值为 `None`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateIncompatibility {
    VersionMismatch,
    Malformed,
}

/// 列表摘要的领域形态：兼容判定与计数都在本模块定稿，命令层只做 DTO 映射。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateSummary {
    pub id: String,
    pub name: String,
    pub version: i64,
    pub node_count: Option<i64>,
    pub edge_count: Option<i64>,
    pub incompatibility: Option<TemplateIncompatibility>,
}

/// 单行判定：先看原始 JSON 是否可解析，再比对版本列。
///
/// 计数按原始 JSON 尽力解析（只数数组长度、不看版本），解析不出即 `None`——
/// 不得用 `0` 冒充「没有节点」（§10 M3）。
pub fn summarize(row: &TemplateRow) -> TemplateSummary {
    match serde_json::from_str::<serde_json::Value>(&row.spec_json) {
        Ok(value) => TemplateSummary {
            id: row.id.clone(),
            name: row.name.clone(),
            version: row.version,
            node_count: array_len(&value, "nodes"),
            edge_count: array_len(&value, "edges"),
            incompatibility: (row.version != SCHEMA_VERSION)
                .then_some(TemplateIncompatibility::VersionMismatch),
        },
        Err(_) => TemplateSummary {
            id: row.id.clone(),
            name: row.name.clone(),
            version: row.version,
            node_count: None,
            edge_count: None,
            incompatibility: Some(TemplateIncompatibility::Malformed),
        },
    }
}

/// 数组长度：键缺失按 `0`（与读取侧 `#[serde(default)]` 同义），存在但不是数组即 `None`。
fn array_len(value: &serde_json::Value, key: &str) -> Option<i64> {
    match value.get(key) {
        None => Some(0),
        Some(serde_json::Value::Array(items)) => Some(items.len() as i64),
        Some(_) => None,
    }
}
