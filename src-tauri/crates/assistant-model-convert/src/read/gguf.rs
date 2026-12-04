// 参考: I95-model-convert-spec.md §6.2 — GGUF 头、KV、对齐与张量表
//
// 版本只接受 2/3；KV 值类型只接受 0–12；偏移必须单调不减且末张量不越过文件尾。

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use assistant_protocol::ModelSourceKindDto;

use super::{expect_bytes, file_len, GgufMeta, GgufValue, SourceInfo, TensorMeta};
use crate::error::ConvertError;
use crate::tensor::Dtype;

const MAGIC: [u8; 4] = *b"GGUF";
const MIN_VERSION: u32 = 2;
const MAX_VERSION: u32 = 3;
const DEFAULT_ALIGNMENT: u64 = 32;
const MAX_STRING_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ENTRIES: u64 = 1_000_000;
const MAX_DIMS: u32 = 8;

/// 未量化浮点类型集合（§6.2：其余一律视为量化）。
const UNQUANTIZED_FLOATS: [u32; 4] = [0, 1, 28, 30];

/// ggml 类型号 → 显示名（未知号回退为 `GGML_TYPE_n`）。
pub fn ggml_type_name(ty: u32) -> String {
    match ty {
        0 => "F32".into(),
        1 => "F16".into(),
        2 => "Q4_0".into(),
        3 => "Q4_1".into(),
        6 => "Q5_0".into(),
        7 => "Q5_1".into(),
        8 => "Q8_0".into(),
        9 => "Q8_1".into(),
        10 => "Q2_K".into(),
        11 => "Q3_K".into(),
        12 => "Q4_K".into(),
        13 => "Q5_K".into(),
        14 => "Q6_K".into(),
        15 => "Q8_K".into(),
        16 => "IQ2_XXS".into(),
        17 => "IQ2_XS".into(),
        18 => "IQ3_XXS".into(),
        19 => "IQ1_S".into(),
        20 => "IQ4_NL".into(),
        21 => "IQ3_S".into(),
        22 => "IQ2_S".into(),
        23 => "IQ4_XS".into(),
        24 => "I8".into(),
        25 => "I16".into(),
        26 => "I32".into(),
        27 => "I64".into(),
        28 => "F64".into(),
        29 => "IQ1_M".into(),
        30 => "BF16".into(),
        other => format!("GGML_TYPE_{other}"),
    }
}

/// 量化块的（元素数, 字节数）；未量化或未知返回 `None`。
fn quant_block(ty: u32) -> Option<(u64, u64)> {
    match ty {
        2 | 20 => Some((32, 18)),
        3 => Some((32, 20)),
        6 => Some((32, 22)),
        7 => Some((32, 24)),
        8 => Some((32, 34)),
        9 => Some((32, 36)),
        10 => Some((256, 84)),
        11 | 21 => Some((256, 110)),
        12 => Some((256, 144)),
        13 => Some((256, 176)),
        14 => Some((256, 210)),
        15 => Some((256, 292)),
        16 => Some((256, 66)),
        17 => Some((256, 74)),
        18 => Some((256, 98)),
        19 => Some((256, 50)),
        22 => Some((256, 82)),
        23 => Some((256, 136)),
        29 => Some((256, 56)),
        _ => None,
    }
}

/// 顺序读文件的小游标（GGUF 头是自描述流，不能用随机偏移解析）。
struct Cursor {
    file: File,
    path: PathBuf,
    position: u64,
}

impl Cursor {
    fn new(path: &Path) -> Result<Self, ConvertError> {
        let file = File::open(path).map_err(|err| super::map_io_error(err, path))?;
        Ok(Self {
            file,
            path: path.to_path_buf(),
            position: 0,
        })
    }

    fn take(&mut self, len: usize) -> Result<Vec<u8>, ConvertError> {
        let mut buffer = vec![0u8; len];
        self.file.read_exact(&mut buffer).map_err(|err| {
            if err.kind() == io::ErrorKind::UnexpectedEof {
                ConvertError::CorruptFile(format!(
                    "{} 在偏移 {} 处提前结束（还需 {len} 字节）",
                    self.path.display(),
                    self.position
                ))
            } else {
                super::map_io_error(err, &self.path)
            }
        })?;
        self.position += len as u64;
        Ok(buffer)
    }

    fn u8(&mut self) -> Result<u8, ConvertError> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, ConvertError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn u64(&mut self) -> Result<u64, ConvertError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    fn string(&mut self) -> Result<String, ConvertError> {
        let len = self.u64()?;
        if len > MAX_STRING_BYTES {
            return Err(ConvertError::CorruptFile(format!(
                "{} 的字符串长度 {len} 超过上限 {MAX_STRING_BYTES}",
                self.path.display()
            )));
        }
        let raw = self.take(len as usize)?;
        String::from_utf8(raw).map_err(|err| {
            ConvertError::CorruptFile(format!("{} 的字符串不是 UTF-8：{err}", self.path.display()))
        })
    }

    fn value(&mut self, ty: u32) -> Result<GgufValue, ConvertError> {
        Ok(match ty {
            0 => GgufValue::U8(self.u8()?),
            1 => GgufValue::I8(self.u8()? as i8),
            2 => GgufValue::U16(u16::from_le_bytes(self.take(2)?.try_into().unwrap())),
            3 => GgufValue::I16(i16::from_le_bytes(self.take(2)?.try_into().unwrap())),
            4 => GgufValue::U32(self.u32()?),
            5 => GgufValue::I32(self.u32()? as i32),
            6 => GgufValue::F32(f32::from_le_bytes(self.take(4)?.try_into().unwrap())),
            7 => GgufValue::Bool(self.u8()? != 0),
            8 => GgufValue::Str(self.string()?),
            9 => {
                let inner = self.u32()?;
                let count = self.u64()?;
                if count > MAX_ENTRIES {
                    return Err(ConvertError::CorruptFile(format!(
                        "{} 的数组长度 {count} 超过上限 {MAX_ENTRIES}",
                        self.path.display()
                    )));
                }
                let mut items = Vec::with_capacity(count.min(1024) as usize);
                for _ in 0..count {
                    items.push(self.value(inner)?);
                }
                GgufValue::Array(items)
            }
            10 => GgufValue::U64(self.u64()?),
            11 => GgufValue::I64(self.u64()? as i64),
            12 => GgufValue::F64(f64::from_le_bytes(self.take(8)?.try_into().unwrap())),
            other => {
                return Err(ConvertError::CorruptFile(format!(
                    "{} 的 KV 值类型 {other} 不在 0–12 内",
                    self.path.display()
                )))
            }
        })
    }
}

fn align_up(value: u64, alignment: u64) -> u64 {
    if alignment <= 1 {
        return value;
    }
    value.div_ceil(alignment) * alignment
}

/// 解析 GGUF 单文件。
pub(crate) fn open(path: &Path) -> Result<SourceInfo, ConvertError> {
    let total_len = file_len(path)?;
    let mut cursor = Cursor::new(path)?;

    let magic = cursor.take(4)?;
    if magic != MAGIC {
        return Err(ConvertError::CorruptFile(format!(
            "{} 的 magic 不是 GGUF",
            path.display()
        )));
    }
    let version = cursor.u32()?;
    if !(MIN_VERSION..=MAX_VERSION).contains(&version) {
        return Err(ConvertError::UnsupportedFormat(format!(
            "{} 的 GGUF 版本 {version} 不在支持范围 {MIN_VERSION}..={MAX_VERSION}",
            path.display()
        )));
    }
    let tensor_count = cursor.u64()?;
    let kv_count = cursor.u64()?;
    if tensor_count > MAX_ENTRIES || kv_count > MAX_ENTRIES {
        return Err(ConvertError::CorruptFile(format!(
            "{} 的 tensor_count={tensor_count} / kv_count={kv_count} 超过上限 {MAX_ENTRIES}",
            path.display()
        )));
    }

    let mut kv: Vec<(String, GgufValue)> = Vec::with_capacity(kv_count.min(4096) as usize);
    for _ in 0..kv_count {
        let key = cursor.string()?;
        let ty = cursor.u32()?;
        let value = cursor.value(ty)?;
        kv.push((key, value));
    }

    let mut raw_tensors: Vec<(String, Vec<u64>, u32, u64)> =
        Vec::with_capacity(tensor_count.min(65536) as usize);
    for _ in 0..tensor_count {
        let name = cursor.string()?;
        let n_dims = cursor.u32()?;
        if n_dims > MAX_DIMS {
            return Err(ConvertError::CorruptFile(format!(
                "{} 的张量 {name} 维数 {n_dims} 超过上限 {MAX_DIMS}",
                path.display()
            )));
        }
        let mut dims = Vec::with_capacity(n_dims as usize);
        for _ in 0..n_dims {
            dims.push(cursor.u64()?);
        }
        let ty = cursor.u32()?;
        let offset = cursor.u64()?;
        raw_tensors.push((name, dims, ty, offset));
    }

    let alignment = kv
        .iter()
        .find(|(key, _)| key == "general.alignment")
        .and_then(|(_, value)| value.as_u64())
        .filter(|value| *value > 0)
        .unwrap_or(DEFAULT_ALIGNMENT);
    let data_start = align_up(cursor.position, alignment);
    if data_start > total_len {
        return Err(ConvertError::CorruptFile(format!(
            "{} 的数据区起点 {data_start} 超过文件长度 {total_len}",
            path.display()
        )));
    }

    let mut tensors: Vec<TensorMeta> = Vec::with_capacity(raw_tensors.len());
    let mut is_quantized = false;
    let mut quant_scheme: Option<String> = None;
    for (name, dims, ty, offset) in &raw_tensors {
        let unquantized = UNQUANTIZED_FLOATS.contains(ty);
        let dtype = Dtype::from_ggml_type(*ty);
        let shape: Vec<u64> = {
            let mut shape = dims.clone();
            shape.reverse();
            shape
        };
        let len_bytes = if let Some(dtype) = dtype {
            expect_bytes(&shape, dtype, name)?
        } else {
            let elements: u64 = dims.iter().copied().product();
            match quant_block(*ty) {
                Some((block_elems, block_bytes)) => {
                    if elements % block_elems != 0 {
                        return Err(ConvertError::CorruptFile(format!(
                            "{} 的量化张量 {name} 元素数 {elements} 不是块大小 {block_elems} 的整数倍",
                            path.display()
                        )));
                    }
                    elements / block_elems * block_bytes
                }
                None => 0,
            }
        };
        if !unquantized {
            is_quantized = true;
            if quant_scheme.is_none() {
                quant_scheme = Some(ggml_type_name(*ty));
            }
        }
        tensors.push(TensorMeta {
            name: name.clone(),
            dtype: dtype.unwrap_or(Dtype::F32),
            shape,
            shard: 0,
            offset: data_start + offset,
            len: len_bytes,
            quant_type: (!unquantized).then(|| ggml_type_name(*ty)),
        });
    }

    // 偏移单调不减 + 末张量不越界；未知量化类型用相邻偏移差补长度。
    let mut previous: Option<(u64, usize)> = None;
    for index in 0..tensors.len() {
        let offset = tensors[index].offset;
        if let Some((prev_offset, prev_index)) = previous {
            if offset < prev_offset {
                return Err(ConvertError::CorruptFile(format!(
                    "{} 的张量偏移不单调：{} 的 {offset} < 前一偏移 {prev_offset}",
                    path.display(),
                    tensors[index].name
                )));
            }
            if tensors[prev_index].len == 0 {
                tensors[prev_index].len = offset - prev_offset;
            }
        }
        previous = Some((offset, index));
    }
    if let Some((last_offset, last_index)) = previous {
        if last_offset > total_len {
            return Err(ConvertError::CorruptFile(format!(
                "{} 的末张量起点 {last_offset} 超过文件长度 {total_len}",
                path.display()
            )));
        }
        let available = total_len - last_offset;
        if tensors[last_index].len == 0 {
            tensors[last_index].len = available;
        }
        if tensors[last_index].len > available {
            return Err(ConvertError::CorruptFile(format!(
                "{} 的末张量 {} 长度 {} 超过剩余 {available} 字节",
                path.display(),
                tensors[last_index].name,
                tensors[last_index].len
            )));
        }
    }
    for tensor in tensors.iter_mut() {
        if tensor.offset.saturating_add(tensor.len) > total_len {
            return Err(ConvertError::CorruptFile(format!(
                "{} 的张量 {} 越过文件尾（{} + {} > {total_len}）",
                path.display(),
                tensor.name,
                tensor.offset,
                tensor.len
            )));
        }
    }

    let arch = kv
        .iter()
        .find(|(key, _)| key == "general.architecture")
        .and_then(|(_, value)| value.as_str())
        .map(str::to_string);
    let name = kv
        .iter()
        .find(|(key, _)| key == "general.name")
        .and_then(|(_, value)| value.as_str())
        .map(str::to_string);
    let has_tokenizer = kv.iter().any(|(key, _)| key == "tokenizer.ggml.tokens");
    let has_chat_template = kv.iter().any(|(key, _)| key == "tokenizer.chat_template");
    let tensor_bytes = super::sum_bytes(&tensors);

    tensors.sort_by(|a, b| a.name.cmp(&b.name));
    let mut warnings = Vec::new();
    if let Some(scheme) = &quant_scheme {
        warnings.push(format!("源含量化张量（{scheme}），v1 不做反量化"));
    }

    Ok(SourceInfo {
        kind: ModelSourceKindDto::Gguf,
        root: path.to_path_buf(),
        shards: vec![path.to_path_buf()],
        tensors,
        tensor_bytes,
        file_size_bytes: total_len,
        is_quantized,
        quant_scheme,
        shard_count: 1,
        has_config: arch.is_some(),
        has_tokenizer,
        has_chat_template,
        arch,
        name,
        warnings,
        gguf: Some(GgufMeta { kv, alignment }),
        hf_config: None,
        tokenizer: None,
    })
}
