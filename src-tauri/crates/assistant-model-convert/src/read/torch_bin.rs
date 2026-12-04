// 参考: I95-model-convert-spec.md §6.2 / J5 — torch_bin 的受限 pickle 白名单解析
//
// 只接受 `_rebuild_tensor_v2` + storage 重建 + 基础容器与标量；任何其它全局符号一律
// `UnsupportedFormat`，不做「尽力猜」。storage 数据从 pickle 结束处按 key 顺序读取。

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use assistant_protocol::ModelSourceKindDto;

use super::{expect_bytes, file_len, map_io_error, sum_bytes, SourceInfo, TensorMeta};
use crate::error::ConvertError;
use crate::tensor::Dtype;

const PROTO_MIN: u8 = 2;
const PROTO_MAX: u8 = 5;
const MAX_STRING_BYTES: usize = 16 * 1024 * 1024;
const MAX_ITEMS: usize = 1_000_000;
const MAX_DEPTH: usize = 512;

/// 允许出现在 pickle 里的全局符号（白名单）。
fn global_allowed(module: &str, name: &str) -> bool {
    match (module, name) {
        ("torch._utils", "_rebuild_tensor_v2") | ("collections", "OrderedDict") => true,
        ("torch", storage) => storage.ends_with("Storage"),
        _ => false,
    }
}

/// pickle 栈上的值（只建模白名单需要的形状）。
#[derive(Debug, Clone)]
#[allow(dead_code)]
enum Value {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Bytes(Vec<u8>),
    Tuple(Vec<Value>),
    List(Vec<Value>),
    Dict(Vec<(Value, Value)>),
    Global(String, String),
    Storage(StorageRef),
    Tensor(TensorRef),
}

#[derive(Debug, Clone)]
struct StorageRef {
    dtype: Dtype,
    key: String,
    numel: u64,
}

#[derive(Debug, Clone)]
struct TensorRef {
    storage: StorageRef,
    offset: u64,
    shape: Vec<u64>,
}

struct Cursor {
    file: File,
    path: PathBuf,
    position: u64,
}

impl Cursor {
    fn new(path: &Path) -> Result<Self, ConvertError> {
        let file = File::open(path).map_err(|err| map_io_error(err, path))?;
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
                map_io_error(err, &self.path)
            }
        })?;
        self.position += len as u64;
        Ok(buffer)
    }

    fn byte(&mut self) -> Result<u8, ConvertError> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, ConvertError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn i64(&mut self) -> Result<i64, ConvertError> {
        Ok(i64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    fn u64(&mut self) -> Result<u64, ConvertError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }

    fn line(&mut self) -> Result<String, ConvertError> {
        let mut bytes = Vec::new();
        loop {
            let byte = self.byte()?;
            if byte == b'\n' {
                break;
            }
            bytes.push(byte);
            if bytes.len() > MAX_STRING_BYTES {
                return Err(ConvertError::CorruptFile(format!(
                    "{} 的行文本超过 {MAX_STRING_BYTES} 字节",
                    self.path.display()
                )));
            }
        }
        String::from_utf8(bytes).map_err(|err| {
            ConvertError::CorruptFile(format!("{} 的文本不是 UTF-8：{err}", self.path.display()))
        })
    }

    fn bounded(&mut self, len: u64) -> Result<Vec<u8>, ConvertError> {
        if len as usize > MAX_STRING_BYTES {
            return Err(ConvertError::UnsupportedFormat(format!(
                "{} 的字节串长度 {len} 超过上限 {MAX_STRING_BYTES}",
                self.path.display()
            )));
        }
        self.take(len as usize)
    }

    fn seek_to(&mut self, position: u64) -> Result<(), ConvertError> {
        self.file
            .seek(SeekFrom::Start(position))
            .map_err(|err| map_io_error(err, &self.path))?;
        self.position = position;
        Ok(())
    }
}

struct Unpickler {
    cursor: Cursor,
    stack: Vec<Value>,
    marks: Vec<usize>,
    memo: Vec<Value>,
    storages: Vec<StorageRef>,
    depth: usize,
}

impl Unpickler {
    fn new(cursor: Cursor) -> Self {
        Self {
            cursor,
            stack: Vec::new(),
            marks: Vec::new(),
            memo: Vec::new(),
            storages: Vec::new(),
            depth: 0,
        }
    }

    fn pop(&mut self) -> Result<Value, ConvertError> {
        self.stack.pop().ok_or_else(|| {
            ConvertError::CorruptFile(format!(
                "{} 的 pickle 栈下溢（偏移 {}）",
                self.cursor.path.display(),
                self.cursor.position
            ))
        })
    }

    fn pop_until_mark(&mut self) -> Result<Vec<Value>, ConvertError> {
        let mark = self.marks.pop().ok_or_else(|| {
            ConvertError::CorruptFile(format!(
                "{} 的 pickle 缺少 MARK（偏移 {}）",
                self.cursor.path.display(),
                self.cursor.position
            ))
        })?;
        if mark > self.stack.len() {
            return Err(ConvertError::CorruptFile(format!(
                "{} 的 pickle MARK 位置非法",
                self.cursor.path.display()
            )));
        }
        if self.stack.len() - mark > MAX_ITEMS {
            return Err(ConvertError::CorruptFile(format!(
                "{} 的 pickle 容器条目数 {} 超过上限 {MAX_ITEMS}",
                self.cursor.path.display(),
                self.stack.len() - mark
            )));
        }
        Ok(self.stack.split_off(mark))
    }

    fn unsupported(&self, what: &str) -> ConvertError {
        ConvertError::UnsupportedFormat(format!(
            "{} 的 pickle 出现白名单外的{}（偏移 {}）",
            self.cursor.path.display(),
            what,
            self.cursor.position
        ))
    }

    fn resolve_storage(&mut self, value: Value) -> Result<Value, ConvertError> {
        let Value::Tuple(items) = value else {
            return Err(self.unsupported("持久化 id"));
        };
        if items.len() != 5 {
            return Err(self.unsupported("持久化 id 元组长度"));
        }
        let tag = match &items[0] {
            Value::Str(text) => text.clone(),
            Value::Bytes(bytes) => String::from_utf8_lossy(bytes).to_string(),
            _ => return Err(self.unsupported("持久化 id 标签")),
        };
        if tag != "storage" {
            return Err(self.unsupported("持久化 id 类型"));
        }
        let dtype = match &items[1] {
            Value::Global(module, name) if module == "torch" => {
                Dtype::from_torch_storage(name).ok_or_else(|| self.unsupported("storage 类型"))?
            }
            _ => return Err(self.unsupported("storage 类型")),
        };
        let key = match &items[2] {
            Value::Str(text) => text.clone(),
            Value::Int(number) => number.to_string(),
            Value::Bytes(bytes) => String::from_utf8_lossy(bytes).to_string(),
            _ => return Err(self.unsupported("storage key")),
        };
        let numel = match &items[4] {
            Value::Int(number) if *number >= 0 => *number as u64,
            _ => return Err(self.unsupported("storage 元素数")),
        };
        let storage = StorageRef {
            dtype,
            key: key.clone(),
            numel,
        };
        if !self.storages.iter().any(|item| item.key == key) {
            self.storages.push(storage.clone());
        }
        Ok(Value::Storage(storage))
    }

    fn reduce(&mut self, callable: Value, args: Value) -> Result<Value, ConvertError> {
        let Value::Global(module, name) = callable else {
            return Err(self.unsupported("REDUCE 的可调用对象"));
        };
        match (module.as_str(), name.as_str()) {
            ("torch._utils", "_rebuild_tensor_v2") => {
                let Value::Tuple(items) = args else {
                    return Err(self.unsupported("_rebuild_tensor_v2 参数"));
                };
                if items.len() < 4 {
                    return Err(self.unsupported("_rebuild_tensor_v2 参数个数"));
                }
                let Value::Storage(storage) = items[0].clone() else {
                    return Err(self.unsupported("_rebuild_tensor_v2 的 storage"));
                };
                let offset = match items[1] {
                    Value::Int(number) if number >= 0 => number as u64,
                    _ => return Err(self.unsupported("_rebuild_tensor_v2 的 storage_offset")),
                };
                let shape: Vec<u64> = int_tuple(&items[2])
                    .ok_or_else(|| self.unsupported("shape"))?
                    .into_iter()
                    .map(|dim| dim as u64)
                    .collect();
                let stride = int_tuple(&items[3]).ok_or_else(|| self.unsupported("stride"))?;
                if shape.len() != stride.len() {
                    return Err(self.unsupported("shape 与 stride 维数不一致"));
                }
                let mut expected: i64 = 1;
                let mut contiguous = true;
                for (dim, actual) in shape.iter().rev().zip(stride.iter().rev()) {
                    if *dim != 1 && *actual != expected {
                        contiguous = false;
                        break;
                    }
                    expected = expected.saturating_mul(*dim as i64);
                }
                if !contiguous {
                    return Err(self.unsupported("非连续张量（stride 与行主序不一致）"));
                }
                let elements: u64 = shape.iter().copied().product();
                if offset
                    .checked_add(elements)
                    .is_none_or(|end| end > storage.numel)
                {
                    return Err(ConvertError::CorruptFile(format!(
                        "{} 的张量越过 storage 边界（offset {offset} + {elements} > {}）",
                        self.cursor.path.display(),
                        storage.numel
                    )));
                }
                Ok(Value::Tensor(TensorRef {
                    storage,
                    offset,
                    shape,
                }))
            }
            ("collections", "OrderedDict") => Ok(Value::Dict(Vec::new())),
            _ => Err(self.unsupported("全局符号")),
        }
    }

    fn run(&mut self) -> Result<Value, ConvertError> {
        loop {
            let opcode = self.cursor.byte()?;
            match opcode {
                0x80 => {
                    let proto = self.cursor.byte()?;
                    if !(PROTO_MIN..=PROTO_MAX).contains(&proto) {
                        return Err(ConvertError::UnsupportedFormat(format!(
                            "{} 的 pickle 协议 {proto} 不在支持范围 {PROTO_MIN}..={PROTO_MAX}",
                            self.cursor.path.display()
                        )));
                    }
                }
                0x95 => {
                    let _frame = self.cursor.u64()?;
                }
                0x2e => return self.pop(),
                0x28 => self.marks.push(self.stack.len()),
                0x30 => {
                    self.pop()?;
                }
                0x31 => {
                    self.pop_until_mark()?;
                }
                0x32 => {
                    let top = self.stack.last().cloned().ok_or_else(|| {
                        ConvertError::CorruptFile("pickle 的 DUP 在空栈上".to_string())
                    })?;
                    self.stack.push(top);
                }
                0x85 | 0x86 | 0x87 => {
                    let count = usize::from(opcode - 0x84);
                    let mut items = Vec::with_capacity(count);
                    for _ in 0..count {
                        items.push(self.pop()?);
                    }
                    items.reverse();
                    self.stack.push(Value::Tuple(items));
                }
                0x88 => self.stack.push(Value::Bool(true)),
                0x89 => self.stack.push(Value::Bool(false)),
                0x4e => self.stack.push(Value::None),
                0x29 => self.stack.push(Value::Tuple(Vec::new())),
                0x5d => self.stack.push(Value::List(Vec::new())),
                0x7d => self.stack.push(Value::Dict(Vec::new())),
                0x8f => self.stack.push(Value::List(Vec::new())),
                0x6c => {
                    let items = self.pop_until_mark()?;
                    self.stack.push(Value::List(items));
                }
                0x74 => {
                    let items = self.pop_until_mark()?;
                    self.stack.push(Value::Tuple(items));
                }
                0x64 => {
                    let items = self.pop_until_mark()?;
                    if items.len() % 2 != 0 {
                        return Err(ConvertError::CorruptFile(
                            "pickle 的 DICT 项数为奇数".to_string(),
                        ));
                    }
                    let mut pairs = Vec::with_capacity(items.len() / 2);
                    let mut iter = items.into_iter();
                    while let (Some(key), Some(value)) = (iter.next(), iter.next()) {
                        pairs.push((key, value));
                    }
                    self.stack.push(Value::Dict(pairs));
                }
                0x61 => {
                    let value = self.pop()?;
                    match self.stack.last_mut() {
                        Some(Value::List(items)) => items.push(value),
                        _ => return Err(self.unsupported("APPEND 的目标")),
                    }
                }
                0x65 => {
                    let items = self.pop_until_mark()?;
                    match self.stack.last_mut() {
                        Some(Value::List(list)) => list.extend(items),
                        _ => return Err(self.unsupported("APPENDS 的目标")),
                    }
                }
                0x90 => {
                    let items = self.pop_until_mark()?;
                    match self.stack.last_mut() {
                        Some(Value::List(list)) => list.extend(items),
                        _ => return Err(self.unsupported("ADDITEMS 的目标")),
                    }
                }
                0x73 => {
                    let value = self.pop()?;
                    let key = self.pop()?;
                    match self.stack.last_mut() {
                        Some(Value::Dict(pairs)) => pairs.push((key, value)),
                        _ => return Err(self.unsupported("SETITEM 的目标")),
                    }
                }
                0x75 => {
                    let items = self.pop_until_mark()?;
                    if items.len() % 2 != 0 {
                        return Err(ConvertError::CorruptFile(
                            "pickle 的 SETITEMS 项数为奇数".to_string(),
                        ));
                    }
                    match self.stack.last_mut() {
                        Some(Value::Dict(pairs)) => {
                            let mut iter = items.into_iter();
                            while let (Some(key), Some(value)) = (iter.next(), iter.next()) {
                                pairs.push((key, value));
                            }
                        }
                        _ => return Err(self.unsupported("SETITEMS 的目标")),
                    }
                }
                0x71 => {
                    let index = self.cursor.byte()? as usize;
                    self.memoize(index)?;
                }
                0x72 => {
                    let index = self.cursor.u32()? as usize;
                    self.memoize(index)?;
                }
                0x94 => {
                    let index = self.memo.len();
                    self.memoize(index)?;
                }
                0x68 => {
                    let index = self.cursor.byte()? as usize;
                    self.recall(index)?;
                }
                0x6a => {
                    let index = self.cursor.u32()? as usize;
                    self.recall(index)?;
                }
                0x70 => {
                    let text = self.cursor.line()?;
                    let index = parse_index(&text, &self.cursor.path)?;
                    self.memoize(index)?;
                }
                0x67 => {
                    let text = self.cursor.line()?;
                    let index = parse_index(&text, &self.cursor.path)?;
                    self.recall(index)?;
                }
                0x63 => {
                    let module = self.cursor.line()?;
                    let name = self.cursor.line()?;
                    if !global_allowed(&module, &name) {
                        return Err(self.unsupported("全局符号"));
                    }
                    self.stack.push(Value::Global(module, name));
                }
                0x93 => {
                    let name = self.pop()?;
                    let module = self.pop()?;
                    let (Value::Str(module), Value::Str(name)) = (module, name) else {
                        return Err(self.unsupported("STACK_GLOBAL 的参数"));
                    };
                    if !global_allowed(&module, &name) {
                        return Err(self.unsupported("全局符号"));
                    }
                    self.stack.push(Value::Global(module, name));
                }
                0x58 => {
                    let len = self.cursor.u32()? as u64;
                    let raw = self.cursor.bounded(len)?;
                    let text = String::from_utf8(raw).map_err(|err| {
                        ConvertError::CorruptFile(format!("BINUNICODE 不是 UTF-8：{err}"))
                    })?;
                    self.stack.push(Value::Str(text));
                }
                0x8c => {
                    let len = self.cursor.byte()? as u64;
                    let raw = self.cursor.bounded(len)?;
                    let text = String::from_utf8(raw).map_err(|err| {
                        ConvertError::CorruptFile(format!("SHORT_BINUNICODE 不是 UTF-8：{err}"))
                    })?;
                    self.stack.push(Value::Str(text));
                }
                0x8d => {
                    let len = self.cursor.u64()?;
                    let raw = self.cursor.bounded(len)?;
                    let text = String::from_utf8(raw).map_err(|err| {
                        ConvertError::CorruptFile(format!("BINUNICODE8 不是 UTF-8：{err}"))
                    })?;
                    self.stack.push(Value::Str(text));
                }
                0x55 => {
                    let len = self.cursor.byte()? as u64;
                    let raw = self.cursor.bounded(len)?;
                    self.stack.push(Value::Bytes(raw));
                }
                0x54 => {
                    let len = self.cursor.u32()? as u64;
                    let raw = self.cursor.bounded(len)?;
                    self.stack.push(Value::Bytes(raw));
                }
                0x43 => {
                    let len = self.cursor.byte()? as u64;
                    let raw = self.cursor.bounded(len)?;
                    self.stack.push(Value::Bytes(raw));
                }
                0x42 => {
                    let len = self.cursor.u32()? as u64;
                    let raw = self.cursor.bounded(len)?;
                    self.stack.push(Value::Bytes(raw));
                }
                0x8e => {
                    let len = self.cursor.u64()?;
                    let raw = self.cursor.bounded(len)?;
                    self.stack.push(Value::Bytes(raw));
                }
                0x96 => {
                    let len = self.cursor.u64()?;
                    let raw = self.cursor.bounded(len)?;
                    self.stack.push(Value::Bytes(raw));
                }
                0x53 => {
                    let text = self.cursor.line()?;
                    self.stack.push(Value::Str(unquote(&text)));
                }
                0x56 => {
                    let text = self.cursor.line()?;
                    self.stack.push(Value::Str(text));
                }
                0x4b => self.stack.push(Value::Int(i64::from(self.cursor.byte()?))),
                0x4d => {
                    let value = u16::from_le_bytes(self.cursor.take(2)?.try_into().unwrap());
                    self.stack.push(Value::Int(i64::from(value)));
                }
                0x4a => {
                    let value = i32::from_le_bytes(self.cursor.take(4)?.try_into().unwrap());
                    self.stack.push(Value::Int(i64::from(value)));
                }
                0x49 => {
                    let text = self.cursor.line()?;
                    let value = text
                        .trim_end_matches('L')
                        .parse::<i64>()
                        .map_err(|_| ConvertError::CorruptFile(format!("INT 不可解析：{text}")))?;
                    self.stack.push(Value::Int(value));
                }
                0x4c => {
                    let text = self.cursor.line()?;
                    let value = text
                        .trim_end_matches('L')
                        .parse::<i64>()
                        .map_err(|_| ConvertError::CorruptFile(format!("LONG 不可解析：{text}")))?;
                    self.stack.push(Value::Int(value));
                }
                0x8a => {
                    let len = self.cursor.byte()? as usize;
                    let value = self.take_long(len)?;
                    self.stack.push(Value::Int(value));
                }
                0x8b => {
                    let len = self.cursor.u32()? as usize;
                    let value = self.take_long(len)?;
                    self.stack.push(Value::Int(value));
                }
                0x47 => {
                    let raw: [u8; 8] = self.cursor.take(8)?.try_into().unwrap();
                    self.stack.push(Value::Float(f64::from_be_bytes(raw)));
                }
                0x46 => {
                    let text = self.cursor.line()?;
                    let value = text.parse::<f64>().map_err(|_| {
                        ConvertError::CorruptFile(format!("FLOAT 不可解析：{text}"))
                    })?;
                    self.stack.push(Value::Float(value));
                }
                0x50 => {
                    let text = self.cursor.line()?;
                    self.stack.push(Value::Str(text));
                }
                0x51 => {
                    let value = self.pop()?;
                    let resolved = self.resolve_storage(value)?;
                    self.stack.push(resolved);
                }
                0x52 | 0x81 | 0x92 => {
                    if opcode == 0x92 {
                        let _kwargs = self.pop()?;
                    }
                    let args = self.pop()?;
                    let callable = self.pop()?;
                    self.depth += 1;
                    if self.depth > MAX_DEPTH {
                        return Err(ConvertError::CorruptFile(
                            "pickle 的 REDUCE 嵌套过深".to_string(),
                        ));
                    }
                    let result = self.reduce(callable, args)?;
                    self.depth -= 1;
                    self.stack.push(result);
                }
                0x62 => {
                    let state = self.pop()?;
                    let object = self.pop()?;
                    match (object, state) {
                        (Value::Dict(mut pairs), Value::Tuple(items)) => {
                            if items.len() % 2 != 0 {
                                return Err(self.unsupported("BUILD 状态项数"));
                            }
                            let mut iter = items.into_iter();
                            while let (Some(key), Some(value)) = (iter.next(), iter.next()) {
                                pairs.push((key, value));
                            }
                            self.stack.push(Value::Dict(pairs));
                        }
                        (object, _) => self.stack.push(object),
                    }
                }
                0x69 => {
                    let module = self.cursor.line()?;
                    let name = self.cursor.line()?;
                    if !global_allowed(&module, &name) {
                        return Err(self.unsupported("全局符号"));
                    }
                    let args = self.pop_until_mark()?;
                    let result = self.reduce(Value::Global(module, name), Value::Tuple(args))?;
                    self.stack.push(result);
                }
                0x6f => {
                    let args = self.pop_until_mark()?;
                    self.stack.push(Value::Tuple(args));
                }
                other => {
                    return Err(ConvertError::UnsupportedFormat(format!(
                        "{} 的 pickle opcode 0x{other:02x} 不在白名单（偏移 {}）",
                        self.cursor.path.display(),
                        self.cursor.position
                    )))
                }
            }
        }
    }

    fn take_long(&mut self, len: usize) -> Result<i64, ConvertError> {
        if len > 8 {
            return Err(ConvertError::UnsupportedFormat(format!(
                "{} 的长整数宽度 {len} 超过 8 字节",
                self.cursor.path.display()
            )));
        }
        let raw = self.cursor.take(len)?;
        let mut value: i64 = 0;
        for (index, byte) in raw.iter().enumerate() {
            value |= i64::from(*byte) << (8 * index);
        }
        if len > 0 && raw[len - 1] & 0x80 != 0 {
            for index in len..8 {
                value |= 0xFFi64 << (8 * index);
            }
        }
        Ok(value)
    }

    fn memoize(&mut self, index: usize) -> Result<(), ConvertError> {
        let top = self
            .stack
            .last()
            .cloned()
            .ok_or_else(|| ConvertError::CorruptFile("pickle 的 MEMO 在空栈上".to_string()))?;
        if self.memo.len() <= index {
            self.memo.resize(index + 1, Value::None);
        }
        self.memo[index] = top;
        Ok(())
    }

    fn recall(&mut self, index: usize) -> Result<(), ConvertError> {
        let value = self.memo.get(index).cloned().ok_or_else(|| {
            ConvertError::CorruptFile(format!(
                "{} 的 pickle 引用了未登记的 memo {index}",
                self.cursor.path.display()
            ))
        })?;
        self.stack.push(value);
        Ok(())
    }
}

fn int_tuple(value: &Value) -> Option<Vec<i64>> {
    match value {
        Value::Tuple(items) | Value::List(items) => items
            .iter()
            .map(|item| match item {
                Value::Int(number) => Some(*number),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

fn parse_index(text: &str, path: &Path) -> Result<usize, ConvertError> {
    text.parse::<usize>().map_err(|_| {
        ConvertError::CorruptFile(format!("{} 的 memo 下标不可解析：{text}", path.display()))
    })
}

fn unquote(text: &str) -> String {
    let trimmed = text.trim_matches('\'');
    let mut out = String::with_capacity(trimmed.len());
    let mut escaped = false;
    for ch in trimmed.chars() {
        if escaped {
            out.push(match ch {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                other => other,
            });
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else {
            out.push(ch);
        }
    }
    out
}

/// 解析 torch_bin：pickle 头 + 顺序 storage 数据。
pub(crate) fn open(path: &Path) -> Result<SourceInfo, ConvertError> {
    let (tensors, total_len) = parse_shard(path, 0)?;
    let siblings = super::read_sibling_assets(path.parent().unwrap_or_else(|| Path::new(".")));
    let tensor_bytes = sum_bytes(&tensors);
    Ok(SourceInfo {
        kind: ModelSourceKindDto::TorchBin,
        root: path.to_path_buf(),
        shards: vec![path.to_path_buf()],
        tensors,
        tensor_bytes,
        file_size_bytes: total_len,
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
    })
}

/// 目录型源复用：只返回张量表与文件长度，`shard` 由调用方指定。
pub(crate) fn parse_shard(
    path: &Path,
    shard: usize,
) -> Result<(Vec<TensorMeta>, u64), ConvertError> {
    let total_len = file_len(path)?;
    let mut unpickler = Unpickler::new(Cursor::new(path)?);
    let root = unpickler.run()?;
    let data_start = unpickler.cursor.position;

    let mut names: Vec<(String, TensorRef)> = Vec::new();
    collect_tensors(&root, &mut names);
    if names.is_empty() {
        return Err(ConvertError::UnsupportedFormat(format!(
            "{} 的 pickle 内没有 state_dict 张量",
            path.display()
        )));
    }

    let mut storage_layout: Vec<(String, Dtype, u64, u64)> = Vec::new();
    let mut cursor = Cursor::new(path)?;
    cursor.seek_to(data_start)?;
    for storage in &unpickler.storages {
        let declared = cursor.i64()?;
        if declared < 0 || declared as u64 != storage.numel {
            return Err(ConvertError::CorruptFile(format!(
                "{} 的 storage {} 元素数 {declared} 与 pickle 声明的 {} 不一致",
                path.display(),
                storage.key,
                storage.numel
            )));
        }
        let base = cursor.position;
        let byte_len = storage
            .numel
            .checked_mul(storage.dtype.element_bytes() as u64)
            .ok_or_else(|| {
                ConvertError::CorruptFile(format!("storage {} 的字节数溢出", storage.key))
            })?;
        if base.saturating_add(byte_len) > total_len {
            return Err(ConvertError::CorruptFile(format!(
                "{} 的 storage {} 数据区越过文件尾",
                path.display(),
                storage.key
            )));
        }
        storage_layout.push((storage.key.clone(), storage.dtype, base, byte_len));
        cursor.seek_to(base + byte_len)?;
    }

    let mut tensors: Vec<TensorMeta> = Vec::with_capacity(names.len());
    for (name, tensor) in &names {
        let (_, _, base, _) = storage_layout
            .iter()
            .find(|(key, _, _, _)| key == &tensor.storage.key)
            .ok_or_else(|| ConvertError::CorruptFile(format!("张量 {name} 的 storage 未解析")))?;
        let offset = tensor
            .offset
            .checked_mul(tensor.storage.dtype.element_bytes() as u64)
            .and_then(|bytes| bytes.checked_add(*base))
            .ok_or_else(|| ConvertError::CorruptFile(format!("张量 {name} 的偏移溢出")))?;
        let shape: Vec<u64> = tensor.shape.clone();
        let len = expect_bytes(&shape, tensor.storage.dtype, name)?;
        tensors.push(TensorMeta {
            name: name.clone(),
            dtype: tensor.storage.dtype,
            shape,
            shard,
            offset,
            len,
            quant_type: None,
        });
    }
    tensors.sort_by(|a, b| a.name.cmp(&b.name));
    Ok((tensors, total_len))
}

fn collect_tensors(value: &Value, out: &mut Vec<(String, TensorRef)>) {
    match value {
        Value::Dict(pairs) => {
            for (key, item) in pairs {
                let name = match key {
                    Value::Str(text) => Some(text.clone()),
                    Value::Bytes(bytes) => Some(String::from_utf8_lossy(bytes).to_string()),
                    _ => None,
                };
                if let (Some(name), Value::Tensor(tensor)) = (name, item) {
                    out.push((name, tensor.clone()));
                }
            }
        }
        Value::Tensor(_) => {
            let index = out.len();
            if let Value::Tensor(tensor) = value {
                out.push((format!("tensor.{index}"), tensor.clone()));
            }
        }
        _ => {}
    }
}
