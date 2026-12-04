// 参考: I95-model-convert-spec.md §6.2 — safetensors 头解析与张量定位
//
// 只产出 `SourceInfo`（张量表 + 字节区间）；不读数据区，不做 dtype 转换。

use std::fs::File;
use std::path::Path;

use assistant_protocol::ModelSourceKindDto;
use serde_json::Value;

use super::{
    expect_bytes, file_len, map_io_error, read_exact_at, sum_bytes, SourceInfo, TensorMeta,
};
use crate::error::ConvertError;
use crate::tensor::Dtype;

/// 头长度上限（§6.2：防恶意文件把内存打爆）。
const HEADER_LIMIT: u64 = 100 * 1024 * 1024;

/// 解析 safetensors 文件（单分片）。`shard` 由目录型源传入，用于定位。
pub(crate) fn open(path: &Path) -> Result<SourceInfo, ConvertError> {
    let (tensors, len, metadata) = parse_shard(path, 0)?;
    let siblings = super::read_sibling_assets(path.parent().unwrap_or_else(|| Path::new(".")));
    let mut info = SourceInfo {
        kind: ModelSourceKindDto::Safetensors,
        root: path.to_path_buf(),
        shards: vec![path.to_path_buf()],
        tensor_bytes: sum_bytes(&tensors),
        tensors,
        file_size_bytes: len,
        is_quantized: false,
        quant_scheme: None,
        shard_count: 1,
        has_config: siblings.has_config,
        has_tokenizer: siblings.has_tokenizer,
        has_chat_template: siblings.has_chat_template,
        arch: siblings.arch,
        name: siblings.name,
        warnings: siblings.warnings,
        gguf: None,
        hf_config: siblings.config,
        tokenizer: siblings.tokenizer,
    };
    if let Some(map) = metadata {
        if info.name.is_none() {
            info.name = map
                .get("__name__")
                .and_then(Value::as_str)
                .map(str::to_string);
        }
        if info.arch.is_none() {
            info.arch = map
                .get("__arch__")
                .and_then(Value::as_str)
                .map(str::to_string);
        }
    }
    Ok(info)
}

/// 目录型源复用：只返回张量表、文件长度与 `__metadata__`。
pub(crate) fn parse_shard(
    path: &Path,
    shard: usize,
) -> Result<(Vec<TensorMeta>, u64, Option<serde_json::Map<String, Value>>), ConvertError> {
    let mut file = File::open(path).map_err(|err| map_io_error(err, path))?;
    let len = file_len(path)?;
    if len < 9 {
        return Err(ConvertError::CorruptFile(format!(
            "{} 长度 {len} 不足以容纳 safetensors 头",
            path.display()
        )));
    }
    let head = read_exact_at(&mut file, 0, 8, path)?;
    let header_len = u64::from_le_bytes(head.try_into().unwrap());
    if header_len == 0 || header_len > HEADER_LIMIT {
        return Err(ConvertError::CorruptFile(format!(
            "{} 的 JSON 头长度 {header_len} 越界（上限 {HEADER_LIMIT}）",
            path.display()
        )));
    }
    if header_len > len - 8 {
        return Err(ConvertError::CorruptFile(format!(
            "{} 的 JSON 头长度 {header_len} 超过文件剩余 {} 字节",
            path.display(),
            len - 8
        )));
    }
    let raw = read_exact_at(&mut file, 8, header_len as usize, path)?;
    let text = std::str::from_utf8(&raw).map_err(|err| {
        ConvertError::CorruptFile(format!("{} 的 JSON 头不是 UTF-8：{err}", path.display()))
    })?;
    let parsed: Value = serde_json::from_str(text).map_err(|err| {
        ConvertError::CorruptFile(format!("{} 的 JSON 头不可解析：{err}", path.display()))
    })?;
    let Value::Object(entries) = parsed else {
        return Err(ConvertError::CorruptFile(format!(
            "{} 的 JSON 头不是对象",
            path.display()
        )));
    };

    let data_start = 8 + header_len;
    let data_len = len - data_start;
    let mut metadata = None;
    let mut tensors: Vec<TensorMeta> = Vec::new();
    let mut ranges: Vec<(u64, u64, String)> = Vec::new();

    for (name, value) in &entries {
        if name == "__metadata__" {
            metadata = value.as_object().cloned();
            continue;
        }
        let dtype_name = value
            .get("dtype")
            .and_then(Value::as_str)
            .ok_or_else(|| corrupt(path, format!("张量 {name} 缺少 dtype")))?;
        let dtype = Dtype::from_safetensors(dtype_name).ok_or_else(|| {
            ConvertError::UnsupportedFormat(format!(
                "{} 的张量 {name} 的 dtype {dtype_name} 不受支持",
                path.display()
            ))
        })?;
        let shape = value
            .get("shape")
            .and_then(Value::as_array)
            .ok_or_else(|| corrupt(path, format!("张量 {name} 缺少 shape")))?
            .iter()
            .map(|dim| {
                dim.as_u64()
                    .ok_or_else(|| corrupt(path, format!("张量 {name} 的 shape 含非无符号整数")))
            })
            .collect::<Result<Vec<u64>, ConvertError>>()?;
        let offsets = value
            .get("data_offsets")
            .and_then(Value::as_array)
            .ok_or_else(|| corrupt(path, format!("张量 {name} 缺少 data_offsets")))?;
        if offsets.len() != 2 {
            return Err(corrupt(
                path,
                format!("张量 {name} 的 data_offsets 不是二元组"),
            ));
        }
        let begin = offsets[0]
            .as_u64()
            .ok_or_else(|| corrupt(path, format!("张量 {name} 的起点不是无符号整数")))?;
        let end = offsets[1]
            .as_u64()
            .ok_or_else(|| corrupt(path, format!("张量 {name} 的终点不是无符号整数")))?;
        if begin > end || end > data_len {
            return Err(corrupt(
                path,
                format!("张量 {name} 的区间 [{begin}, {end}) 超出数据区 0..{data_len}"),
            ));
        }
        let len_bytes = end - begin;
        let expected = expect_bytes(&shape, dtype, name)?;
        if len_bytes != expected {
            return Err(corrupt(
                path,
                format!("张量 {name} 的区间长度 {len_bytes} ≠ 形状×dtype 推出的 {expected}"),
            ));
        }
        ranges.push((begin, end, name.clone()));
        tensors.push(TensorMeta {
            name: name.clone(),
            dtype,
            shape,
            shard,
            offset: data_start + begin,
            len: len_bytes,
            quant_type: None,
        });
    }

    ranges.sort_by_key(|(begin, _, _)| *begin);
    let mut previous_end = 0u64;
    for (begin, end, name) in &ranges {
        if *begin < previous_end {
            return Err(corrupt(
                path,
                format!("张量 {name} 与前一区间重叠（起点 {begin} < 上一终点 {previous_end}）"),
            ));
        }
        previous_end = *end;
    }

    tensors.sort_by(|a, b| a.name.cmp(&b.name));
    Ok((tensors, len, metadata))
}

fn corrupt(path: &Path, detail: String) -> ConvertError {
    ConvertError::CorruptFile(format!("{}: {detail}", path.display()))
}
