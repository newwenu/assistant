use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 构建追溯信息：展示版本与编译时刻，单次命令返回。
///
/// `version` 在 debug 构建带 `-dev` 后缀，release 不带；`built_at` 恒有值。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuildInfoDto {
    pub version: String,
    pub built_at: String,
}
