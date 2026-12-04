// 参考: I95-model-convert-spec.md §4.3 / §4.4 / §6.3 — 目录目标：重分片 + index.json + 伴随文件拷贝
//
// 每个分片复用单文件 safetensors 写入器（同样两遍式布局 + 写完回读自检），本模块只负责
// 「张量 → 分片分组 → index.json → 伴随文件」这层目录编排。

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use super::safetensors;
use super::TargetTensor;
use crate::error::ConvertError;

/// 分片索引文件名（HF 约定）。
pub const INDEX_FILE: &str = "model.safetensors.index.json";
pub const CONFIG_FILE: &str = "config.json";

/// 伴随文件白名单（§4.3）：其它文件一律不拷贝，避免把训练残留带出去。
pub const SIBLING_WHITELIST: &[&str] = &[
    "tokenizer.json",
    "tokenizer_config.json",
    "special_tokens_map.json",
    "generation_config.json",
    "chat_template.jinja",
];

/// 第一遍布局：按 `max_shard_bytes` 贪心分组，顺序与张量流一致。
/// 单张量超过阈值时独占一个分片（不能切开单个张量）。
pub fn plan_shards(tensors: &[TargetTensor], max_shard_bytes: u64) -> Vec<Vec<TargetTensor>> {
    let limit = max_shard_bytes.max(1);
    let mut groups: Vec<Vec<TargetTensor>> = Vec::new();
    let mut current: Vec<TargetTensor> = Vec::new();
    let mut current_bytes = 0u64;
    for tensor in tensors {
        if !current.is_empty() && current_bytes.saturating_add(tensor.len) > limit {
            groups.push(std::mem::take(&mut current));
            current_bytes = 0;
        }
        current_bytes = current_bytes.saturating_add(tensor.len);
        current.push(tensor.clone());
    }
    if !current.is_empty() {
        groups.push(current);
    }
    groups
}

/// HF 分片命名：`model-00001-of-00003.safetensors`（文件名字典序与分片序一致）。
fn shard_file_name(index: usize, total: usize) -> String {
    format!("model-{:05}-of-{:05}.safetensors", index + 1, total)
}

/// 伴随文件来源：`Copy` 从源目录按白名单拷贝；`Generate` 由源 GGUF 元数据合成（`TBR1`）。
#[derive(Debug, Clone)]
pub enum Assets {
    Copy(PathBuf),
    Generate(Vec<(String, Vec<u8>)>),
}

pub struct Writer {
    dir: PathBuf,
    shards: Vec<Vec<TargetTensor>>,
    names: Vec<String>,
    shard_index: usize,
    current: Option<safetensors::Writer>,
    tensor_in_shard: usize,
    written: usize,
    total: usize,
    assets: Assets,
}

/// 建 `.part/` 目录并确定分片名单；数据按张量流逐块写入。
pub fn create(
    part: &Path,
    shards: Vec<Vec<TargetTensor>>,
    assets: Assets,
) -> Result<Writer, ConvertError> {
    if shards.is_empty() {
        return Err(ConvertError::InvalidInput(
            "目录目标没有可写张量".to_string(),
        ));
    }
    fs::create_dir_all(part)
        .map_err(|err| ConvertError::Io(format!("{}: {err}", part.display())))?;
    let total = shards.iter().map(Vec::len).sum::<usize>();
    let names: Vec<String> = (0..shards.len())
        .map(|index| shard_file_name(index, shards.len()))
        .collect();
    Ok(Writer {
        dir: part.to_path_buf(),
        shards,
        names,
        shard_index: 0,
        current: None,
        tensor_in_shard: 0,
        written: 0,
        total,
        assets,
    })
}

impl Writer {
    /// 追加当前张量的下一块字节；跨分片边界时自动开新分片。
    pub fn write_chunk(&mut self, bytes: &[u8]) -> Result<(), ConvertError> {
        if self.current.is_none() {
            self.open_shard()?;
        }
        self.current
            .as_mut()
            .expect("open_shard 已建好写入器")
            .write_chunk(bytes)
    }

    /// 当前张量写完：分片满则收尾并回读自检，进入下一个分片。
    pub fn advance(&mut self) -> Result<(), ConvertError> {
        let writer = self
            .current
            .as_mut()
            .ok_or_else(|| ConvertError::Io("没有已打开的分片可推进".to_string()))?;
        writer.advance()?;
        self.written += 1;
        self.tensor_in_shard += 1;
        if self.tensor_in_shard == self.shards[self.shard_index].len() {
            let writer = self
                .current
                .take()
                .ok_or_else(|| ConvertError::Io("分片写入器缺失".to_string()))?;
            writer.finish()?;
            self.shard_index += 1;
            self.tensor_in_shard = 0;
        }
        Ok(())
    }

    /// 收尾：写 `index.json`、拷贝 `config.json` 与白名单伴随文件、整目录回读自检。
    /// `.part/` 改名由调用方负责。
    pub fn finish(self) -> Result<(), ConvertError> {
        if self.written != self.total {
            return Err(ConvertError::Io(format!(
                "写入未完成：布局 {} 个张量，实际写完 {}",
                self.total, self.written
            )));
        }
        if self.current.is_some() {
            return Err(ConvertError::Io("仍有未收尾的分片".to_string()));
        }
        self.write_index()?;
        self.write_assets()?;
        self.verify()
    }

    fn open_shard(&mut self) -> Result<(), ConvertError> {
        let name = self
            .names
            .get(self.shard_index)
            .ok_or_else(|| ConvertError::Io("分片下标越界".to_string()))?;
        let path = self.dir.join(name);
        let shard = self
            .shards
            .get(self.shard_index)
            .ok_or_else(|| ConvertError::Io("分片布局越界".to_string()))?;
        self.current = Some(safetensors::create(&path, shard, None)?);
        self.tensor_in_shard = 0;
        Ok(())
    }

    fn write_index(&self) -> Result<(), ConvertError> {
        let mut weight_map = Map::new();
        for (name, shard) in self.names.iter().zip(self.shards.iter()) {
            for tensor in shard {
                weight_map.insert(tensor.name.clone(), Value::String(name.clone()));
            }
        }
        let total_size: u64 = self.shards.iter().flatten().map(|tensor| tensor.len).sum();
        let body = json!({
            "metadata": { "total_size": total_size },
            "weight_map": weight_map,
        });
        let text = serde_json::to_string_pretty(&body)
            .map_err(|err| ConvertError::Io(format!("序列化 {INDEX_FILE} 失败：{err}")))?;
        let path = self.dir.join(INDEX_FILE);
        fs::write(&path, text).map_err(|err| ConvertError::Io(format!("{}: {err}", path.display())))
    }

    fn write_assets(&self) -> Result<(), ConvertError> {
        match &self.assets {
            Assets::Copy(source) => {
                let config = source.join(CONFIG_FILE);
                if !config.is_file() {
                    return Err(ConvertError::MissingConfig(format!(
                        "{} 同目录缺少 config.json",
                        source.display()
                    )));
                }
                copy_file(&config, &self.dir.join(CONFIG_FILE))?;
                for name in SIBLING_WHITELIST {
                    let source = source.join(name);
                    if source.is_file() {
                        copy_file(&source, &self.dir.join(name))?;
                    }
                }
            }
            Assets::Generate(files) => {
                for (name, bytes) in files {
                    let path = self.dir.join(name);
                    fs::write(&path, bytes)
                        .map_err(|err| ConvertError::Io(format!("{}: {err}", path.display())))?;
                }
            }
        }
        Ok(())
    }

    /// 整目录回读自检：张量数、总字节、分片数三者与布局一致。
    fn verify(&self) -> Result<(), ConvertError> {
        let info = crate::read::hf_dir::open(&self.dir)?;
        let expected_bytes: u64 = self.shards.iter().flatten().map(|tensor| tensor.len).sum();
        if info.tensors.len() != self.total {
            return Err(ConvertError::Io(format!(
                "写出自检失败：张量数 {}，期望 {}",
                info.tensors.len(),
                self.total
            )));
        }
        if info.tensor_bytes != expected_bytes {
            return Err(ConvertError::Io(format!(
                "写出自检失败：数据区 {} 字节，期望 {expected_bytes}",
                info.tensor_bytes
            )));
        }
        if info.shard_count != self.shards.len() as u32 {
            return Err(ConvertError::Io(format!(
                "写出自检失败：分片数 {}，期望 {}",
                info.shard_count,
                self.shards.len()
            )));
        }
        Ok(())
    }
}

fn copy_file(source: &Path, target: &Path) -> Result<(), ConvertError> {
    fs::copy(source, target)
        .map(|_| ())
        .map_err(|err| ConvertError::Io(format!("{}: {err}", source.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tensor::Dtype;

    fn tensor(name: &str, len: u64) -> TargetTensor {
        TargetTensor::new(name, Dtype::F32, vec![len / 4]).expect("合法形状")
    }

    #[test]
    fn plan_shards_packs_greedily_and_keeps_order() {
        let tensors = vec![
            tensor("a", 32),
            tensor("b", 32),
            tensor("c", 32),
            tensor("d", 32),
        ];
        let groups = plan_shards(&tensors, 64);
        assert_eq!(groups.len(), 2, "64 字节阈值下 4×32 应分两片");
        assert_eq!(
            groups[0]
                .iter()
                .map(|t| t.name.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b"]
        );
        assert_eq!(
            groups[1]
                .iter()
                .map(|t| t.name.as_str())
                .collect::<Vec<_>>(),
            vec!["c", "d"]
        );
    }

    #[test]
    fn plan_shards_gives_oversized_tensor_its_own_shard() {
        let tensors = vec![tensor("big", 128), tensor("small", 32)];
        let groups = plan_shards(&tensors, 64);
        assert_eq!(groups.len(), 2, "超阈值单张量独占一片");
        assert_eq!(groups[0][0].name, "big");
        assert_eq!(groups[1][0].name, "small");
    }

    #[test]
    fn shard_names_sort_in_plan_order() {
        let names: Vec<String> = (0..3).map(|index| shard_file_name(index, 3)).collect();
        assert_eq!(names[0], "model-00001-of-00003.safetensors");
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(sorted, names, "文件名排序必须与分片序一致");
    }
}
