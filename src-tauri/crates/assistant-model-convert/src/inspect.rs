// 参考: I95-model-convert-spec.md §6.1 / §5.1 — 体检编排
//
// 只读不写、不碰目标格式：按 kind 分派 reader，组装 `ModelInspectDto`。

use std::collections::BTreeMap;
use std::path::Path;

use assistant_protocol::{ModelDtypeCountDto, ModelInspectDto, ModelTensorInfoDto};

use crate::error::ConvertError;
use crate::read::{self, SourceInfo};

/// `tensorLimit` 缺省值（§5.2）。
pub const DEFAULT_TENSOR_LIMIT: u32 = 200;
/// `tensorLimit` 上限（§5.2）。
pub const MAX_TENSOR_LIMIT: u32 = 5000;

/// 打开路径并体检。
pub fn inspect(path: &Path, tensor_limit: Option<u32>) -> Result<ModelInspectDto, ConvertError> {
    let source = read::open(path)?;
    Ok(inspect_source(&source, tensor_limit))
}

/// 对已解析的源组装报告（供 B4 的管线复用，避免二次打开）。
pub fn inspect_source(source: &SourceInfo, tensor_limit: Option<u32>) -> ModelInspectDto {
    let limit = tensor_limit
        .unwrap_or(DEFAULT_TENSOR_LIMIT)
        .min(MAX_TENSOR_LIMIT) as usize;

    let mut breakdown: BTreeMap<&str, (u32, u64)> = BTreeMap::new();
    for tensor in &source.tensors {
        let entry = breakdown.entry(tensor.dtype_label()).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += tensor.len;
    }
    let mut dtype_breakdown: Vec<ModelDtypeCountDto> = breakdown
        .into_iter()
        .map(|(dtype, (count, bytes))| ModelDtypeCountDto {
            dtype: dtype.to_string(),
            tensor_count: count,
            bytes,
        })
        .collect();
    dtype_breakdown.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.dtype.cmp(&b.dtype)));

    let tensors: Vec<ModelTensorInfoDto> = source
        .tensors
        .iter()
        .take(limit)
        .map(|tensor| ModelTensorInfoDto {
            name: tensor.name.clone(),
            dtype: tensor.dtype_label().to_string(),
            shape: tensor.shape.clone(),
            bytes: tensor.len,
            is_quantized: tensor.quant_type.is_some(),
        })
        .collect();

    ModelInspectDto {
        path: source.root.display().to_string(),
        kind: source.kind,
        file_size_bytes: source.file_size_bytes,
        tensor_count: source.tensors.len() as u32,
        tensor_bytes: source.tensor_bytes,
        dtype_breakdown,
        is_quantized: source.is_quantized,
        quant_scheme: source.quant_scheme.clone(),
        shard_count: source.shard_count,
        has_config: source.has_config,
        has_tokenizer: source.has_tokenizer,
        has_chat_template: source.has_chat_template,
        arch: source.arch.clone(),
        name: source.name.clone(),
        tensors,
        tensors_truncated: source.tensors.len() > limit,
        warnings: source.warnings.clone(),
    }
}
