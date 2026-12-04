// 参考: I95-model-convert-spec.md §6.1 / §6.2 — 读取器只产出「张量流」，不写目标格式
//
// `read/*` 与 `write/*` 的唯一接口是 `TensorMeta` + 按需读块；本模块只做分派与公共类型，
// 各格式的解析在各自文件内，互不引用。

pub mod gguf;
pub mod hf_dir;
pub mod safetensors;
pub mod torch_bin;

use std::fs;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use assistant_protocol::ModelSourceKindDto;

use crate::error::ConvertError;
use crate::tensor::Dtype;

/// GGUF 的 KV 值（封闭集合，与 `gguf.h` 的 0–12 一一对应）。
#[derive(Debug, Clone, PartialEq)]
pub enum GgufValue {
    U8(u8),
    I8(i8),
    U16(u16),
    I16(i16),
    U32(u32),
    I32(i32),
    F32(f32),
    Bool(bool),
    Str(String),
    Array(Vec<GgufValue>),
    U64(u64),
    I64(i64),
    F64(f64),
}

impl GgufValue {
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            GgufValue::U8(v) => Some(u64::from(*v)),
            GgufValue::U16(v) => Some(u64::from(*v)),
            GgufValue::U32(v) => Some(u64::from(*v)),
            GgufValue::U64(v) => Some(*v),
            GgufValue::I8(v) => Some(*v as u64),
            GgufValue::I16(v) => Some(*v as u64),
            GgufValue::I32(v) => Some(*v as u64),
            GgufValue::I64(v) => Some(*v as u64),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            GgufValue::F32(v) => Some(f64::from(*v)),
            GgufValue::F64(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            GgufValue::Str(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            GgufValue::Bool(v) => Some(*v),
            _ => None,
        }
    }
}

/// GGUF 元数据：写入器需要原样搬运 KV 与对齐值（§6.7）。
#[derive(Debug, Clone, PartialEq)]
pub struct GgufMeta {
    pub kv: Vec<(String, GgufValue)>,
    pub alignment: u64,
}

impl GgufMeta {
    pub fn get(&self, key: &str) -> Option<&GgufValue> {
        self.kv
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }
}

/// 单个张量的只读定位（§4.2）：`shard` 是 `SourceInfo::shards` 的下标。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TensorMeta {
    pub name: String,
    pub dtype: Dtype,
    pub shape: Vec<u64>,
    pub shard: usize,
    pub offset: u64,
    pub len: u64,
    /// 量化张量的原始类型名（如 `Q4_K`）；非量化张量为 `None`（§6.2）。
    pub quant_type: Option<String>,
}

impl TensorMeta {
    pub fn elements(&self) -> u64 {
        self.shape.iter().copied().product()
    }

    /// 展示用 dtype 名：量化张量回落到原始 ggml 类型名。
    pub fn dtype_label(&self) -> &str {
        self.quant_type
            .as_deref()
            .unwrap_or_else(|| self.dtype.as_str())
    }
}

/// 一个已解析的源模型（§6.2）：只读快照，不含任何写入状态。
#[derive(Debug, Clone)]
pub struct SourceInfo {
    pub kind: ModelSourceKindDto,
    pub root: PathBuf,
    pub shards: Vec<PathBuf>,
    pub tensors: Vec<TensorMeta>,
    pub tensor_bytes: u64,
    pub file_size_bytes: u64,
    pub is_quantized: bool,
    pub quant_scheme: Option<String>,
    pub shard_count: u32,
    pub has_config: bool,
    pub has_tokenizer: bool,
    pub has_chat_template: bool,
    pub arch: Option<String>,
    pub name: Option<String>,
    pub warnings: Vec<String>,
    pub gguf: Option<GgufMeta>,
    pub hf_config: Option<serde_json::Value>,
    pub tokenizer: Option<serde_json::Value>,
}

impl SourceInfo {
    /// 读一个张量的完整字节（B4 的管线会按块调用 `read_block`，这里供体检与单测用）。
    pub fn read_tensor(&self, meta: &TensorMeta) -> Result<Vec<u8>, ConvertError> {
        self.read_block(meta, 0, meta.len)
    }

    /// 读张量内的 `[start, start+len)` 区间；块大小由调用方决定（§6.4 的 16 MiB 切片）。
    pub fn read_block(
        &self,
        meta: &TensorMeta,
        start: u64,
        len: u64,
    ) -> Result<Vec<u8>, ConvertError> {
        if start.checked_add(len).is_none_or(|end| end > meta.len) {
            return Err(ConvertError::CorruptFile(format!(
                "张量 {} 的读取区间越界：{start}+{len} > {}",
                meta.name, meta.len
            )));
        }
        let shard = self.shards.get(meta.shard).ok_or_else(|| {
            ConvertError::CorruptFile(format!("张量 {} 的分片下标越界", meta.name))
        })?;
        let mut file = fs::File::open(shard).map_err(|err| map_io_error(err, shard))?;
        file.seek(SeekFrom::Start(meta.offset + start))
            .map_err(|err| map_io_error(err, shard))?;
        let mut buffer = vec![0u8; len as usize];
        file.read_exact(&mut buffer)
            .map_err(|err| map_io_error(err, shard))?;
        Ok(buffer)
    }
}

/// 打开任意源（§4.1 的检测顺序：路径类型 → 后缀候选 → magic 校验）。
pub fn open(path: &Path) -> Result<SourceInfo, ConvertError> {
    match crate::kind::detect(path)? {
        ModelSourceKindDto::Safetensors => safetensors::open(path),
        ModelSourceKindDto::TorchBin => torch_bin::open(path),
        ModelSourceKindDto::Gguf => gguf::open(path),
        ModelSourceKindDto::HfDir => hf_dir::open(path),
    }
}

pub(crate) fn map_io_error(err: io::Error, path: &Path) -> ConvertError {
    match err.kind() {
        io::ErrorKind::NotFound => ConvertError::NotFound(path.display().to_string()),
        _ => ConvertError::Io(format!("{}: {err}", path.display())),
    }
}

/// 读固定长度的头部窗口。
pub(crate) fn read_exact_at(
    file: &mut fs::File,
    offset: u64,
    len: usize,
    path: &Path,
) -> Result<Vec<u8>, ConvertError> {
    file.seek(SeekFrom::Start(offset))
        .map_err(|err| map_io_error(err, path))?;
    let mut buffer = vec![0u8; len];
    file.read_exact(&mut buffer)
        .map_err(|err| map_io_error(err, path))?;
    Ok(buffer)
}

/// 文件长度（用于越界校验）。
pub(crate) fn file_len(path: &Path) -> Result<u64, ConvertError> {
    fs::metadata(path)
        .map_err(|err| map_io_error(err, path))
        .map(|meta| meta.len())
}

/// 张量字节总和（`tensor_bytes` 的单一算法，避免各 reader 各算一份）。
pub(crate) fn sum_bytes(tensors: &[TensorMeta]) -> u64 {
    tensors.iter().map(|tensor| tensor.len).sum()
}

/// 形状元素数 → 字节数；非整数倍说明头不自洽。
pub(crate) fn expect_bytes(shape: &[u64], dtype: Dtype, name: &str) -> Result<u64, ConvertError> {
    let elements = shape
        .iter()
        .try_fold(1u64, |acc, dim| acc.checked_mul(*dim));
    let Some(elements) = elements else {
        return Err(ConvertError::CorruptFile(format!(
            "张量 {name} 的形状 {shape:?} 元素数溢出"
        )));
    };
    elements
        .checked_mul(dtype.element_bytes() as u64)
        .ok_or_else(|| ConvertError::CorruptFile(format!("张量 {name} 的字节数溢出")))
}

/// 伴随文件探测结果（§3.3 的「同目录 config.json + tokenizer.json」条件）。
#[derive(Debug, Default)]
pub(crate) struct SiblingAssets {
    pub has_config: bool,
    pub has_tokenizer: bool,
    pub has_chat_template: bool,
    pub arch: Option<String>,
    pub name: Option<String>,
    pub config: Option<serde_json::Value>,
    pub tokenizer: Option<serde_json::Value>,
    pub warnings: Vec<String>,
}

/// 从 `config.json` 推出架构名：优先 `model_type`，回退 `architectures[0]` 去掉任务后缀。
pub(crate) fn arch_from_config(config: &serde_json::Value) -> Option<String> {
    if let Some(model_type) = config.get("model_type").and_then(|value| value.as_str()) {
        return Some(model_type.to_ascii_lowercase());
    }
    let first = config
        .get("architectures")
        .and_then(|value| value.as_array())
        .and_then(|items| items.first())
        .and_then(|value| value.as_str())?;
    let trimmed = first.split("For").next().unwrap_or(first);
    Some(trimmed.to_ascii_lowercase())
}

/// 探测同目录伴随文件；解析失败只记 warning，不阻断（错误码由写 GGUF 时给出）。
pub(crate) fn read_sibling_assets(dir: &Path) -> SiblingAssets {
    let mut assets = SiblingAssets::default();

    let config_path = dir.join("config.json");
    if config_path.is_file() {
        assets.has_config = true;
        match read_json(&config_path) {
            Ok(value) => {
                assets.arch = arch_from_config(&value);
                assets.name = value
                    .get("_name_or_path")
                    .and_then(|item| item.as_str())
                    .filter(|text| !text.is_empty())
                    .map(str::to_string)
                    .or_else(|| {
                        dir.file_name()
                            .map(|name| name.to_string_lossy().to_string())
                    });
                assets.config = Some(value);
            }
            Err(err) => assets.warnings.push(format!("config.json 不可解析：{err}")),
        }
    }

    let tokenizer_path = dir.join("tokenizer.json");
    if tokenizer_path.is_file() {
        assets.has_tokenizer = true;
        match read_json(&tokenizer_path) {
            Ok(value) => assets.tokenizer = Some(value),
            Err(err) => assets
                .warnings
                .push(format!("tokenizer.json 不可解析：{err}")),
        }
    }

    if dir.join("chat_template.jinja").is_file() {
        assets.has_chat_template = true;
    } else if let Ok(value) = read_json(&dir.join("tokenizer_config.json")) {
        if value
            .get("chat_template")
            .and_then(|item| item.as_str())
            .is_some_and(|text| !text.is_empty())
        {
            assets.has_chat_template = true;
        }
    }

    assets
}

fn read_json(path: &Path) -> Result<serde_json::Value, String> {
    let text = fs::read_to_string(path).map_err(|err| err.to_string())?;
    serde_json::from_str(&text).map_err(|err| err.to_string())
}
