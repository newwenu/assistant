// 参考: I95-model-convert-spec.md §4.1 / §5.1 — 模型格式互转的 wire 契约
//
// 取值口径：源/目标格式与错误码是封闭枚举（前端必须穷尽映射）；`warnings` / `requires`
// 是开放字符串（前端兜底直显）。字节与时间统一 `u64` / `i64`，在生成契约中落为 `number`。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 源格式（封闭集合，§4.1）。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
pub enum ModelSourceKindDto {
    Safetensors,
    TorchBin,
    Gguf,
    HfDir,
}

/// 目标格式（封闭集合，§4.1）。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
pub enum ModelTargetKindDto {
    Safetensors,
    Gguf,
    HfDir,
}

/// dtype 分布的一行（§5.1）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelDtypeCountDto {
    pub dtype: String,
    pub tensor_count: u32,
    pub bytes: u64,
}

/// 单个张量的只读摘要（§5.1）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelTensorInfoDto {
    pub name: String,
    pub dtype: String,
    pub shape: Vec<u64>,
    pub bytes: u64,
    pub is_quantized: bool,
}

/// 只读体检报告（§5.1）。`tensors` 受 `tensorLimit` 截断，`tensorCount` 是总数。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelInspectDto {
    pub path: String,
    pub kind: ModelSourceKindDto,
    pub file_size_bytes: u64,
    pub tensor_count: u32,
    pub tensor_bytes: u64,
    pub dtype_breakdown: Vec<ModelDtypeCountDto>,
    pub is_quantized: bool,
    pub quant_scheme: Option<String>,
    pub shard_count: u32,
    pub has_config: bool,
    pub has_tokenizer: bool,
    pub has_chat_template: bool,
    pub arch: Option<String>,
    pub name: Option<String>,
    pub tensors: Vec<ModelTensorInfoDto>,
    pub tensors_truncated: bool,
    pub warnings: Vec<String>,
}

/// 方向状态（封闭集合，§3.3 / §5.1）。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub enum ModelConvertDirectionStatusDto {
    Supported,
    Conditional,
    Pending,
    Unsupported,
}

/// 能力矩阵的一格（§3.3）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelConvertDirectionDto {
    pub source: ModelSourceKindDto,
    pub target: ModelTargetKindDto,
    pub status: ModelConvertDirectionStatusDto,
    pub requires: Vec<String>,
    pub reason: Option<String>,
}

/// 方向矩阵 + 支持架构 + 默认分片阈值（§5.1）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelConvertCapabilitiesDto {
    pub directions: Vec<ModelConvertDirectionDto>,
    pub architectures: Vec<String>,
    pub max_tensors: u32,
    pub shard_bytes_default: u64,
}

/// 转换选项（输入，§5.1）。`dtype` 只接受 `F32` / `F16` / `BF16`，`null` 表示直通。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelConvertOptionsDto {
    pub target_kind: ModelTargetKindDto,
    pub output_path: String,
    #[serde(default)]
    #[ts(optional = nullable)]
    pub dtype: Option<String>,
    pub overwrite: bool,
}

/// 转换请求（输入，§5.1）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelConvertRequestDto {
    pub input_path: String,
    pub options: ModelConvertOptionsDto,
}

/// 作业阶段（封闭集合，§5.1）。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub enum ModelConvertPhaseDto {
    Preparing,
    Reading,
    Writing,
    Finalizing,
}

/// 作业状态（封闭集合，§5.1）。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub enum ModelConvertStateDto {
    Idle,
    Running,
    Cancelling,
    Succeeded,
    Failed,
    Cancelled,
}

/// 错误码（封闭集合，§6.5）。新增取值属契约变更，须同步 `contract:gen` 与两侧文案。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub enum ModelConvertErrorCodeDto {
    InvalidInput,
    NotFound,
    UnsupportedFormat,
    UnsupportedDirection,
    UnsupportedArchitecture,
    UnsupportedTokenizer,
    MissingConfig,
    MissingTokenizer,
    CorruptFile,
    OutputExists,
    Busy,
    InsufficientSpace,
    Cancelled,
    Io,
}

/// 失败载荷：`code` 决定 i18n 文案，`message` 只进调试日志，`detail` 就地折叠展示。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelConvertErrorDto {
    pub code: ModelConvertErrorCodeDto,
    pub message: String,
    pub detail: Option<String>,
}

/// 作业快照：前端唯一真源（§5.1）。无作业时 `state = idle`，其余可空字段为 `null`。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelConvertJobDto {
    pub job_id: String,
    pub state: ModelConvertStateDto,
    pub phase: Option<ModelConvertPhaseDto>,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub tensor_done: u32,
    pub tensor_total: u32,
    pub current_tensor: Option<String>,
    pub source_kind: Option<ModelSourceKindDto>,
    pub target_kind: Option<ModelTargetKindDto>,
    pub output_path: Option<String>,
    pub error: Option<ModelConvertErrorDto>,
    pub started_at_ms: Option<i64>,
    pub finished_at_ms: Option<i64>,
}

/// 进度事件载荷（§5.1 / §5.3）。`bytesPerSec` 与 `etaMs` 样本不足时为 `null`，前端整块隐藏。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModelConvertProgressDto {
    pub job_id: String,
    pub phase: ModelConvertPhaseDto,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub tensor_done: u32,
    pub tensor_total: u32,
    pub current_tensor: Option<String>,
    pub bytes_per_sec: Option<u64>,
    pub eta_ms: Option<u64>,
}
