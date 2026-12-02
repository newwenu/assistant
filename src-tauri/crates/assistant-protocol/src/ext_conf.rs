use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// 扩展（工具）配置的读取结果（I27 §6.2）。
///
/// 「未设置」由命令返回 `Option<ExtConfValueDto>`（wire 上的外层 `null`）表达，
/// 因此本 DTO 的 `value` 恒为 JSON 对象、不是 `Option`，前端只需一次判空。
///
/// `value` 声明为 `unknown`：它是工具自有的不透明对象，应用不解析字段语义
/// （I27 D2），TS 侧给出具体形状只会让应用认识扩展字段。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExtConfValueDto {
    #[ts(type = "unknown")]
    pub value: Value,
}
