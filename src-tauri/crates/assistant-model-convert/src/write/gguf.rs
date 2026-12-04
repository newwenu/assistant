// 参考: I95-model-convert-spec.md §6.3 — GGUF 两遍式写入：先写 KV + 张量表，再按对齐写数据区
//
// 张量维度按 GGML 约定逆序写出；数据区起点与每个张量起点都按 `general.alignment` 对齐；
// 写完用读取器回读自检（magic / 版本 / 张量表 / 偏移越界全部走同一份校验）。

use std::fs::File;
use std::path::{Path, PathBuf};

use super::{align_up, write_bytes, TargetTensor};
use crate::error::ConvertError;
use crate::read::GgufValue;

const MAGIC: [u8; 4] = *b"GGUF";
const VERSION: u32 = 3;

/// 写入器默认对齐（与 llama.cpp 一致）。
pub const DEFAULT_ALIGNMENT: u64 = 32;

pub struct Writer {
    file: File,
    part: PathBuf,
    tensors: Vec<(u64, u64)>,
    index: usize,
    alignment: u64,
    /// 已写入的数据区字节数（用于补对齐填充）。
    data_written: u64,
}

pub fn create(
    part: &Path,
    kv: &[(String, GgufValue)],
    alignment: u64,
    tensors: &[TargetTensor],
) -> Result<Writer, ConvertError> {
    let alignment = alignment.max(1);
    let mut header = Vec::new();
    header.extend_from_slice(&MAGIC);
    header.extend_from_slice(&VERSION.to_le_bytes());
    header.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
    header.extend_from_slice(&(kv.len() as u64).to_le_bytes());
    for (key, value) in kv {
        push_string(&mut header, key);
        push_value(&mut header, value);
    }

    let mut offset = 0u64;
    for tensor in tensors {
        let ty = tensor.dtype.ggml_type().ok_or_else(|| {
            ConvertError::UnsupportedFormat(format!(
                "dtype {} 没有 GGML 类型号，不能写入 GGUF",
                tensor.dtype.as_str()
            ))
        })?;
        push_string(&mut header, &tensor.name);
        header.extend_from_slice(&(tensor.shape.len() as u32).to_le_bytes());
        for dim in tensor.shape.iter().rev() {
            header.extend_from_slice(&dim.to_le_bytes());
        }
        header.extend_from_slice(&ty.to_le_bytes());
        header.extend_from_slice(&offset.to_le_bytes());
        offset = align_up(offset + tensor.len, alignment);
    }
    while header.len() as u64 % alignment != 0 {
        header.push(0);
    }

    let mut file =
        File::create(part).map_err(|err| ConvertError::Io(format!("{}: {err}", part.display())))?;
    write_bytes(&mut file, &header, part)?;
    Ok(Writer {
        file,
        part: part.to_path_buf(),
        tensors: tensors.iter().map(|tensor| (tensor.len, 0)).collect(),
        index: 0,
        alignment,
        data_written: 0,
    })
}

impl Writer {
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
        self.data_written += bytes.len() as u64;
        Ok(())
    }

    /// 当前张量写完：补对齐填充（末张量不补），进入下一个。
    pub fn advance(&mut self) -> Result<(), ConvertError> {
        let (expected, written) = self.tensors[self.index];
        if written != expected {
            return Err(ConvertError::Io(format!(
                "张量 #{} 字节数不符：期望 {expected}，实际 {written}",
                self.index
            )));
        }
        self.index += 1;
        if self.index < self.tensors.len() {
            let padded = align_up(self.data_written, self.alignment);
            let pad = (padded - self.data_written) as usize;
            if pad > 0 {
                let zeros = vec![0u8; pad];
                write_bytes(&mut self.file, &zeros, &self.part)?;
                self.data_written = padded;
            }
        }
        Ok(())
    }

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
        let info = crate::read::gguf::open(&self.part)?;
        let expected_bytes: u64 = self.tensors.iter().map(|(len, _)| *len).sum();
        if info.tensors.len() != self.tensors.len() {
            return Err(ConvertError::Io(format!(
                "写出自检失败：张量数 {}，期望 {}",
                info.tensors.len(),
                self.tensors.len()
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
}

fn push_string(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(&(text.len() as u64).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
}

fn value_type(value: &GgufValue) -> u32 {
    match value {
        GgufValue::U8(_) => 0,
        GgufValue::I8(_) => 1,
        GgufValue::U16(_) => 2,
        GgufValue::I16(_) => 3,
        GgufValue::U32(_) => 4,
        GgufValue::I32(_) => 5,
        GgufValue::F32(_) => 6,
        GgufValue::Bool(_) => 7,
        GgufValue::Str(_) => 8,
        GgufValue::Array(_) => 9,
        GgufValue::U64(_) => 10,
        GgufValue::I64(_) => 11,
        GgufValue::F64(_) => 12,
    }
}

fn push_value(out: &mut Vec<u8>, value: &GgufValue) {
    out.extend_from_slice(&value_type(value).to_le_bytes());
    push_payload(out, value);
}

fn push_payload(out: &mut Vec<u8>, value: &GgufValue) {
    match value {
        GgufValue::U8(v) => out.push(*v),
        GgufValue::I8(v) => out.push(*v as u8),
        GgufValue::U16(v) => out.extend_from_slice(&v.to_le_bytes()),
        GgufValue::I16(v) => out.extend_from_slice(&v.to_le_bytes()),
        GgufValue::U32(v) => out.extend_from_slice(&v.to_le_bytes()),
        GgufValue::I32(v) => out.extend_from_slice(&v.to_le_bytes()),
        GgufValue::F32(v) => out.extend_from_slice(&v.to_le_bytes()),
        GgufValue::Bool(v) => out.push(u8::from(*v)),
        GgufValue::Str(v) => push_string(out, v),
        GgufValue::Array(items) => {
            let inner = items.first().map(value_type).unwrap_or(4);
            out.extend_from_slice(&inner.to_le_bytes());
            out.extend_from_slice(&(items.len() as u64).to_le_bytes());
            for item in items {
                push_payload(out, item);
            }
        }
        GgufValue::U64(v) => out.extend_from_slice(&v.to_le_bytes()),
        GgufValue::I64(v) => out.extend_from_slice(&v.to_le_bytes()),
        GgufValue::F64(v) => out.extend_from_slice(&v.to_le_bytes()),
    }
}
