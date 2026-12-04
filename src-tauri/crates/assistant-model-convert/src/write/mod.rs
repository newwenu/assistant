// 参考: I95-model-convert-spec.md §4.3 / §4.4 / §6.3 — 写入器公共布局与原子落盘
//
// 写入器只接受 `TargetTensor`（名字 + dtype + 形状 + 字节数），不读源文件；
// `read/*` 与 `write/*` 之间唯一的接口是这条「目标张量流」。

pub mod gguf;
pub mod hf_dir;
pub mod safetensors;

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::ConvertError;
use crate::tensor::Dtype;

/// 单次读写块大小（§6.4：超大单张量按 16 MiB 切片，取消检查点落在块边界）。
pub const CHUNK_BYTES: u64 = 16 * 1024 * 1024;

/// 目标张量的布局元数据（不含字节）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetTensor {
    pub name: String,
    pub dtype: Dtype,
    pub shape: Vec<u64>,
    pub len: u64,
}

impl TargetTensor {
    pub fn new(
        name: impl Into<String>,
        dtype: Dtype,
        shape: Vec<u64>,
    ) -> Result<Self, ConvertError> {
        let name = name.into();
        let elements = shape
            .iter()
            .try_fold(1u64, |acc, dim| acc.checked_mul(*dim))
            .ok_or_else(|| {
                ConvertError::InvalidInput(format!("张量 {name} 的形状 {shape:?} 元素数溢出"))
            })?;
        let len = elements
            .checked_mul(dtype.element_bytes() as u64)
            .ok_or_else(|| ConvertError::InvalidInput(format!("张量 {name} 的字节数溢出")))?;
        Ok(Self {
            name,
            dtype,
            shape,
            len,
        })
    }
}

/// `<output>.part`：所有写入先落这里，成功后原子改名（§4.4）。
pub fn part_path(output: &Path) -> PathBuf {
    let mut text = output.as_os_str().to_os_string();
    text.push(".part");
    PathBuf::from(text)
}

pub fn align_up(value: u64, alignment: u64) -> u64 {
    if alignment <= 1 {
        value
    } else {
        value.div_ceil(alignment) * alignment
    }
}

/// 原子改名。目标已存在时先删除（`overwrite` 已由预检放行，Windows 不允许覆盖式 rename）。
pub fn atomic_replace(part: &Path, output: &Path) -> Result<(), ConvertError> {
    if output.exists() {
        remove_output(output)?;
    }
    fs::rename(part, output).map_err(|err| ConvertError::Io(format!("{}: {err}", output.display())))
}

/// 删除已存在的输出（文件或目录，`hf_dir` 目标为目录）。
fn remove_output(output: &Path) -> Result<(), ConvertError> {
    let result = if output.is_dir() {
        fs::remove_dir_all(output)
    } else {
        fs::remove_file(output)
    };
    result.map_err(|err| ConvertError::Io(format!("{}: {err}", output.display())))
}

/// 失败或取消时清理 `.part`（文件或目录；尽力而为，不掩盖原始错误）。
pub fn remove_part(part: &Path) {
    if !part.exists() {
        return;
    }
    let _ = if part.is_dir() {
        fs::remove_dir_all(part)
    } else {
        fs::remove_file(part)
    };
}

/// 写固定长度字节。
pub(crate) fn write_bytes(
    file: &mut fs::File,
    bytes: &[u8],
    path: &Path,
) -> Result<(), ConvertError> {
    use std::io::Write;
    file.write_all(bytes)
        .map_err(|err| ConvertError::Io(format!("{}: {err}", path.display())))
}
