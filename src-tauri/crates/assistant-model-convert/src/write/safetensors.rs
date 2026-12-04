// 参考: I95-model-convert-spec.md §6.3 — 两遍式写入：先算布局写头，再逐张量流式写数据
//
// 头长度上限与读取器一致；写完立刻用读取器回读自检，确保产出的文件能被本工具重新打开。

use std::fs::File;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use super::{write_bytes, TargetTensor};
use crate::error::ConvertError;

/// safetensors 头长度上限（与读取器一致）。
pub const MAX_HEADER_BYTES: u64 = 100 * 1024 * 1024;

pub struct Writer {
    file: File,
    part: PathBuf,
    /// (期望字节数, 已写字节数)
    tensors: Vec<(u64, u64)>,
    index: usize,
}

pub fn create(
    part: &Path,
    tensors: &[TargetTensor],
    metadata: Option<&Map<String, Value>>,
) -> Result<Writer, ConvertError> {
    let mut header = Map::new();
    if let Some(metadata) = metadata {
        header.insert("__metadata__".to_string(), Value::Object(metadata.clone()));
    }
    let mut offset = 0u64;
    for tensor in tensors {
        header.insert(
            tensor.name.clone(),
            json!({
                "dtype": tensor.dtype.as_str(),
                "shape": tensor.shape,
                "data_offsets": [offset, offset + tensor.len],
            }),
        );
        offset += tensor.len;
    }
    let mut text = serde_json::to_string(&Value::Object(header))
        .map_err(|err| ConvertError::Io(format!("序列化 safetensors 头失败：{err}")))?;
    while text.len() as u64 % 8 != 0 {
        text.push(' ');
    }
    let mut file =
        File::create(part).map_err(|err| ConvertError::Io(format!("{}: {err}", part.display())))?;
    write_bytes(&mut file, &(text.len() as u64).to_le_bytes(), part)?;
    write_bytes(&mut file, text.as_bytes(), part)?;
    Ok(Writer {
        file,
        part: part.to_path_buf(),
        tensors: tensors.iter().map(|tensor| (tensor.len, 0)).collect(),
        index: 0,
    })
}

impl Writer {
    /// 追加当前张量的下一块字节。
    pub fn write_chunk(&mut self, bytes: &[u8]) -> Result<(), ConvertError> {
        let index = self.index;
        let (expected, written) = self
            .tensors
            .get_mut(index)
            .ok_or_else(|| ConvertError::Io("写入张量下标越界：块数多于布局声明".to_string()))?;
        if *written + bytes.len() as u64 > *expected {
            return Err(ConvertError::Io(format!(
                "张量 #{index} 写入超长：期望 {expected} 字节，已写 {written}，本块 {}",
                bytes.len()
            )));
        }
        write_bytes(&mut self.file, bytes, &self.part)?;
        *written += bytes.len() as u64;
        Ok(())
    }

    /// 当前张量写完，进入下一个。
    pub fn advance(&mut self) -> Result<(), ConvertError> {
        let (expected, written) = self.tensors[self.index];
        if written != expected {
            return Err(ConvertError::Io(format!(
                "张量 #{} 字节数不符：期望 {expected}，实际 {written}",
                self.index
            )));
        }
        self.index += 1;
        Ok(())
    }

    /// 收尾：校验块数、flush、回读自检。`.part` 改名由调用方负责。
    pub fn finish(self) -> Result<(), ConvertError> {
        use std::io::Write;
        if self.index != self.tensors.len() {
            return Err(ConvertError::Io(format!(
                "写入未完成：布局 {} 个张量，实际写完 {}",
                self.tensors.len(),
                self.index
            )));
        }
        let mut file = self.file;
        file.flush()
            .map_err(|err| ConvertError::Io(format!("{}: {err}", self.part.display())))?;
        drop(file);
        verify(&self.part, &self.tensors)
    }
}

/// 回读自检：用读取器打开刚写出的文件，比对张量数与总字节数。
fn verify(part: &Path, tensors: &[(u64, u64)]) -> Result<(), ConvertError> {
    let info = crate::read::safetensors::open(part)?;
    let expected_bytes: u64 = tensors.iter().map(|(len, _)| *len).sum();
    if info.tensors.len() != tensors.len() {
        return Err(ConvertError::Io(format!(
            "写出自检失败：张量数 {}，期望 {}",
            info.tensors.len(),
            tensors.len()
        )));
    }
    if info.tensor_bytes != expected_bytes {
        return Err(ConvertError::Io(format!(
            "写出自检失败：数据区 {} 字节，期望 {expected_bytes}",
            info.tensor_bytes
        )));
    }
    Ok(())
}
