// 参考: I95-model-convert-spec.md §6.1 / §6.2 — HF 目录的分片枚举、index.json 与伴随文件探测
//
// 复用 safetensors / torch_bin 的单分片解析，只负责「目录 → 分片列表 → 合并张量表」。

use std::fs;
use std::path::{Path, PathBuf};

use assistant_protocol::ModelSourceKindDto;

use super::{read_sibling_assets, sum_bytes, SourceInfo, TensorMeta};
use crate::error::ConvertError;

const INDEX_FILE: &str = "model.safetensors.index.json";

/// 解析 HuggingFace 权重目录。
pub(crate) fn open(dir: &Path) -> Result<SourceInfo, ConvertError> {
    let mut warnings = Vec::new();
    let mut shards = discover_shards(dir, &mut warnings)?;
    if shards.is_empty() {
        return Err(ConvertError::UnsupportedFormat(format!(
            "{} 下没有 *.safetensors 或 *.bin 权重文件",
            dir.display()
        )));
    }

    // 分片顺序以「文件名排序」为准；index.json 只用于校验张量登记与文件存在性，
    // 避免 weight_map 顺序与下标错位（`TensorMeta::shard` 是 shards 的下标）。
    let index_map = read_index(dir, &mut warnings)?;
    if let Some(map) = &index_map {
        for file in map.values() {
            let path = dir.join(file);
            if !path.is_file() {
                return Err(ConvertError::CorruptFile(format!(
                    "{} 的 {} 引用了缺失的分片 {}",
                    dir.display(),
                    INDEX_FILE,
                    path.display()
                )));
            }
            if !shards.contains(&path) {
                warnings.push(format!(
                    "{} 引用的 {} 不在已枚举的分片内",
                    INDEX_FILE,
                    path.display()
                ));
            }
        }
    }
    shards.sort();

    let mut tensors: Vec<TensorMeta> = Vec::new();
    let mut total_size = 0u64;
    for (index, shard) in shards.iter().enumerate() {
        let (shard_tensors, shard_len) = parse_shard(shard, index)?;
        total_size += shard_len;
        tensors.extend(shard_tensors);
    }

    if let Some(map) = &index_map {
        for name in map.keys() {
            if !tensors.iter().any(|tensor| &tensor.name == name) {
                return Err(ConvertError::CorruptFile(format!(
                    "{} 的 {} 登记了张量 {name}，但分片内不存在",
                    dir.display(),
                    INDEX_FILE
                )));
            }
        }
    }

    tensors.sort_by(|a, b| a.name.cmp(&b.name));
    for window in tensors.windows(2) {
        if window[0].name == window[1].name {
            return Err(ConvertError::CorruptFile(format!(
                "{} 的张量 {} 在多个分片中重复出现",
                dir.display(),
                window[0].name
            )));
        }
    }

    let siblings = read_sibling_assets(dir);
    warnings.extend(siblings.warnings);
    let tensor_bytes = sum_bytes(&tensors);
    let shard_count = shards.len() as u32;

    Ok(SourceInfo {
        kind: ModelSourceKindDto::HfDir,
        root: dir.to_path_buf(),
        shards,
        tensors,
        tensor_bytes,
        file_size_bytes: total_size,
        is_quantized: false,
        quant_scheme: None,
        shard_count,
        has_config: siblings.has_config,
        has_tokenizer: siblings.has_tokenizer,
        has_chat_template: siblings.has_chat_template,
        arch: siblings.arch,
        name: siblings.name.or_else(|| {
            dir.file_name()
                .map(|name| name.to_string_lossy().to_string())
        }),
        warnings,
        gguf: None,
        hf_config: siblings.config,
        tokenizer: siblings.tokenizer,
    })
}

fn parse_shard(path: &Path, shard: usize) -> Result<(Vec<TensorMeta>, u64), ConvertError> {
    let is_bin = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("bin"));
    if is_bin {
        super::torch_bin::parse_shard(path, shard)
    } else {
        let (tensors, len, _) = super::safetensors::parse_shard(path, shard)?;
        Ok((tensors, len))
    }
}

fn discover_shards(dir: &Path, warnings: &mut Vec<String>) -> Result<Vec<PathBuf>, ConvertError> {
    let entries = fs::read_dir(dir)
        .map_err(|err| super::map_io_error(err, dir))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| super::map_io_error(err, dir))?;

    let mut safetensors: Vec<PathBuf> = Vec::new();
    let mut bins: Vec<PathBuf> = Vec::new();
    for entry in entries {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
            continue;
        };
        if ext.eq_ignore_ascii_case("safetensors") {
            safetensors.push(path);
        } else if ext.eq_ignore_ascii_case("bin") {
            bins.push(path);
        }
    }

    if !safetensors.is_empty() {
        if !bins.is_empty() {
            warnings.push(format!(
                "目录内同时存在 {} 个 safetensors 与 {} 个 bin 分片，只取 safetensors",
                safetensors.len(),
                bins.len()
            ));
        }
        safetensors.sort();
        return Ok(safetensors);
    }
    bins.sort();
    Ok(bins)
}

fn read_index(
    dir: &Path,
    warnings: &mut Vec<String>,
) -> Result<Option<std::collections::BTreeMap<String, String>>, ConvertError> {
    let path = dir.join(INDEX_FILE);
    if !path.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path).map_err(|err| super::map_io_error(err, &path))?;
    let parsed: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| ConvertError::CorruptFile(format!("{} 不可解析：{err}", path.display())))?;
    let Some(weight_map) = parsed.get("weight_map").and_then(|value| value.as_object()) else {
        warnings.push(format!(
            "{} 缺少 weight_map，按文件名顺序枚举分片",
            INDEX_FILE
        ));
        return Ok(None);
    };
    let mut map = std::collections::BTreeMap::new();
    for (name, value) in weight_map {
        let Some(file) = value.as_str() else {
            return Err(ConvertError::CorruptFile(format!(
                "{} 的 weight_map.{name} 不是字符串",
                path.display()
            )));
        };
        map.insert(name.clone(), file.to_string());
    }
    Ok(Some(map))
}
