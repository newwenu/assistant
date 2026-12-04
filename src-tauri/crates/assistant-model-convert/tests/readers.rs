// 参考: I95-model-convert-spec.md §6.2 / §5.1 — 四类源的读取与体检用例
//
// fixture 全部在用例内按格式规范动态生成（不提交二进制），来源与字节布局见各 builder 注释。

use std::fs;
use std::path::Path;

use assistant_model_convert::inspect::inspect;
use assistant_model_convert::read::open;
use assistant_model_convert::ConvertError;
use assistant_protocol::{ModelConvertErrorCodeDto, ModelSourceKindDto};

// ---------- fixture builders ----------

/// safetensors（§6.2）：8 字节小端头长 + JSON 头 + 数据区。
fn safetensors_bytes(entries: &[(&str, &str, &[u64], u64)]) -> Vec<u8> {
    let mut map = serde_json::Map::new();
    let mut offset = 0u64;
    for (name, dtype, shape, len) in entries {
        map.insert(
            name.to_string(),
            serde_json::json!({
                "dtype": dtype,
                "shape": shape,
                "data_offsets": [offset, offset + len],
            }),
        );
        offset += len;
    }
    let header = serde_json::to_string(&map).unwrap();
    let mut out = Vec::new();
    out.extend_from_slice(&(header.len() as u64).to_le_bytes());
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(&vec![0u8; offset as usize]);
    out
}

fn write_safetensors(path: &Path, entries: &[(&str, &str, &[u64], u64)]) {
    fs::write(path, safetensors_bytes(entries)).unwrap();
}

/// GGUF v3（§6.2）：magic + version + counts + KV + 张量信息 + 32 字节对齐的数据区。
fn gguf_bytes() -> Vec<u8> {
    fn push_str(out: &mut Vec<u8>, text: &str) {
        out.extend_from_slice(&(text.len() as u64).to_le_bytes());
        out.extend_from_slice(text.as_bytes());
    }

    let mut out = Vec::new();
    out.extend_from_slice(b"GGUF");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&1u64.to_le_bytes());
    out.extend_from_slice(&2u64.to_le_bytes());
    push_str(&mut out, "general.alignment");
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    push_str(&mut out, "general.architecture");
    out.extend_from_slice(&8u32.to_le_bytes());
    push_str(&mut out, "llama");
    push_str(&mut out, "w");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&2u64.to_le_bytes());
    out.extend_from_slice(&2u64.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    while out.len() % 32 != 0 {
        out.push(0);
    }
    out.extend_from_slice(&[0u8; 16]);
    out
}

/// torch 旧式 `torch.save`（protocol 2 + `_rebuild_tensor_v2`）的最小载荷。
///
/// 等价于 `torch.save({"w": torch.zeros(2, 2)}, f)` 的字节流：字典 → 键 → REDUCE 张量，
/// STOP 之后跟 numel(i64) 与 FloatStorage 数据。
fn torch_bin_bytes() -> Vec<u8> {
    fn binunicode(out: &mut Vec<u8>, text: &str) {
        out.push(b'X');
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(text.as_bytes());
    }
    fn global(out: &mut Vec<u8>, module: &str, name: &str) {
        out.push(b'c');
        out.extend_from_slice(module.as_bytes());
        out.push(b'\n');
        out.extend_from_slice(name.as_bytes());
        out.push(b'\n');
    }

    let mut out = Vec::new();
    out.extend_from_slice(&[0x80, 2]);
    out.push(b'}');
    out.push(b'q');
    out.push(0);
    out.push(b'(');
    binunicode(&mut out, "w");
    global(&mut out, "torch._utils", "_rebuild_tensor_v2");
    out.push(b'(');
    out.push(b'(');
    binunicode(&mut out, "storage");
    global(&mut out, "torch", "FloatStorage");
    binunicode(&mut out, "0");
    binunicode(&mut out, "cpu");
    out.push(b'J');
    out.extend_from_slice(&4i32.to_le_bytes());
    out.push(b't');
    out.push(b'Q');
    out.push(b'K');
    out.push(0);
    out.extend_from_slice(&[b'K', 2, b'K', 2, 0x86]);
    out.extend_from_slice(&[b'K', 2, b'K', 1, 0x86]);
    out.push(0x89);
    global(&mut out, "collections", "OrderedDict");
    out.push(b')');
    out.push(b'R');
    out.push(b't');
    out.push(b'R');
    out.push(b'u');
    out.push(b'.');
    out.extend_from_slice(&4i64.to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);
    out
}

fn tempdir() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

// ---------- 正向用例 ----------

#[test]
fn safetensors_source_inspect() {
    let dir = tempdir();
    let path = dir.path().join("model.safetensors");
    write_safetensors(&path, &[("w", "F32", &[2, 2], 16), ("b", "BF16", &[2], 4)]);

    let source = open(&path).unwrap();
    assert_eq!(source.kind, ModelSourceKindDto::Safetensors);
    assert_eq!(source.tensors.len(), 2);
    assert_eq!(source.tensor_bytes, 20);
    assert_eq!(source.shard_count, 1);
    assert!(!source.is_quantized);
    assert!(source.tensors.iter().all(|t| t.quant_type.is_none()));

    let report = inspect(&path, None).unwrap();
    assert_eq!(report.path, path.display().to_string());
    assert_eq!(report.tensor_count, 2);
    assert_eq!(report.tensor_bytes, 20);
    assert_eq!(report.dtype_breakdown.len(), 2);
    assert_eq!(report.dtype_breakdown[0].dtype, "F32");
    assert_eq!(report.dtype_breakdown[0].bytes, 16);
    assert_eq!(report.tensors.len(), 2);
    assert!(!report.tensors_truncated);
    assert_eq!(report.tensors[0].name, "b");
}

#[test]
fn gguf_source_inspect() {
    let dir = tempdir();
    let path = dir.path().join("model.gguf");
    fs::write(&path, gguf_bytes()).unwrap();

    let source = open(&path).unwrap();
    assert_eq!(source.kind, ModelSourceKindDto::Gguf);
    assert_eq!(source.tensors.len(), 1);
    assert_eq!(source.arch.as_deref(), Some("llama"));
    assert_eq!(source.tensor_bytes, 16);
    let gguf = source.gguf.as_ref().expect("gguf 元数据");
    assert_eq!(gguf.alignment, 32);
    assert_eq!(
        gguf.get("general.architecture").and_then(|v| v.as_str()),
        Some("llama")
    );

    let report = inspect(&path, None).unwrap();
    assert_eq!(report.tensor_count, 1);
    assert_eq!(report.arch.as_deref(), Some("llama"));
    assert!(!report.is_quantized);
    assert_eq!(report.dtype_breakdown[0].dtype, "F32");
}

#[test]
fn torch_bin_source_inspect() {
    let dir = tempdir();
    let path = dir.path().join("pytorch_model.bin");
    fs::write(&path, torch_bin_bytes()).unwrap();

    let source = open(&path).unwrap();
    assert_eq!(source.kind, ModelSourceKindDto::TorchBin);
    assert_eq!(source.tensors.len(), 1);
    let tensor = &source.tensors[0];
    assert_eq!(tensor.name, "w");
    assert_eq!(tensor.shape, vec![2, 2]);
    assert_eq!(tensor.len, 16);
    assert!(tensor.quant_type.is_none());

    let report = inspect(&path, None).unwrap();
    assert_eq!(report.tensor_count, 1);
    assert_eq!(report.tensor_bytes, 16);
    assert_eq!(report.tensors[0].shape, vec![2, 2]);
}

#[test]
fn hf_dir_shards_and_siblings() {
    let dir = tempdir();
    let root = dir.path().join("demo");
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("config.json"),
        r#"{"model_type":"qwen2","architectures":["Qwen2ForCausalLM"],"_name_or_path":"demo"}"#,
    )
    .unwrap();
    fs::write(root.join("tokenizer.json"), "{}").unwrap();
    fs::write(root.join("chat_template.jinja"), "{{ messages }}").unwrap();
    write_safetensors(&root.join("shard-1.safetensors"), &[("a", "F32", &[2], 8)]);
    write_safetensors(&root.join("shard-2.safetensors"), &[("b", "F32", &[2], 8)]);
    fs::write(
        root.join("model.safetensors.index.json"),
        r#"{"weight_map":{"a":"shard-1.safetensors","b":"shard-2.safetensors"}}"#,
    )
    .unwrap();

    let source = open(&root).unwrap();
    assert_eq!(source.kind, ModelSourceKindDto::HfDir);
    assert_eq!(source.shard_count, 2);
    assert_eq!(source.tensors.len(), 2);
    assert_eq!(source.arch.as_deref(), Some("qwen2"));
    assert_eq!(source.name.as_deref(), Some("demo"));
    assert!(source.has_config);
    assert!(source.has_tokenizer);
    assert!(source.has_chat_template);

    let report = inspect(&root, None).unwrap();
    assert_eq!(report.shard_count, 2);
    assert_eq!(report.tensor_count, 2);
    let on_disk: u64 = ["shard-1.safetensors", "shard-2.safetensors"]
        .iter()
        .map(|name| fs::metadata(root.join(name)).unwrap().len())
        .sum();
    assert_eq!(report.file_size_bytes, on_disk);
}

#[test]
fn tensor_limit_truncates_listing_only() {
    let dir = tempdir();
    let path = dir.path().join("model.safetensors");
    write_safetensors(
        &path,
        &[
            ("a", "F32", &[2], 8),
            ("b", "F32", &[2], 8),
            ("c", "F32", &[2], 8),
        ],
    );

    let report = inspect(&path, Some(2)).unwrap();
    assert_eq!(report.tensor_count, 3);
    assert_eq!(report.tensor_bytes, 24);
    assert_eq!(report.tensors.len(), 2);
    assert!(report.tensors_truncated);

    let capped = inspect(&path, Some(u32::MAX)).unwrap();
    assert_eq!(capped.tensors.len(), 3);
    assert!(!capped.tensors_truncated);
}

// ---------- 负向用例 ----------

#[test]
fn safetensors_offsets_beyond_data_is_corrupt() {
    let dir = tempdir();
    let path = dir.path().join("bad.safetensors");
    let header = r#"{"w":{"dtype":"F32","shape":[2,2],"data_offsets":[0,64]}}"#;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(header.len() as u64).to_le_bytes());
    bytes.extend_from_slice(header.as_bytes());
    bytes.extend_from_slice(&[0u8; 16]);
    fs::write(&path, bytes).unwrap();

    let err = inspect(&path, None).unwrap_err();
    assert_eq!(err.code(), ModelConvertErrorCodeDto::CorruptFile);
}

#[test]
fn safetensors_unknown_dtype_is_unsupported() {
    let dir = tempdir();
    let path = dir.path().join("bad.safetensors");
    let header = r#"{"w":{"dtype":"F8_E4M3","shape":[2],"data_offsets":[0,2]}}"#;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&(header.len() as u64).to_le_bytes());
    bytes.extend_from_slice(header.as_bytes());
    bytes.extend_from_slice(&[0u8; 2]);
    fs::write(&path, bytes).unwrap();

    let err = inspect(&path, None).unwrap_err();
    assert_eq!(err.code(), ModelConvertErrorCodeDto::UnsupportedFormat);
}

#[test]
fn gguf_bad_magic_is_rejected() {
    let dir = tempdir();
    let path = dir.path().join("bad.gguf");
    fs::write(&path, b"NOPE0000000000000000000000").unwrap();

    let err = inspect(&path, None).unwrap_err();
    assert_eq!(err.code(), ModelConvertErrorCodeDto::CorruptFile);
}

#[test]
fn torch_bin_outside_whitelist_is_unsupported() {
    let dir = tempdir();
    let path = dir.path().join("bad.bin");
    let mut bytes = torch_bin_bytes();
    let needle: &[u8] = b"torch._utils\n_rebuild_tensor_v2\n";
    let from = bytes
        .windows(needle.len())
        .position(|window| window == needle)
        .unwrap();
    let mut replacement = Vec::new();
    replacement.extend_from_slice(b"os\n");
    replacement.extend(std::iter::repeat(b'x').take(needle.len() - 4));
    replacement.push(b'\n');
    bytes[from..from + needle.len()].copy_from_slice(&replacement);
    fs::write(&path, bytes).unwrap();

    let err = inspect(&path, None).unwrap_err();
    assert_eq!(err.code(), ModelConvertErrorCodeDto::UnsupportedFormat);
}

#[test]
fn hf_dir_index_referencing_missing_shard_is_corrupt() {
    let dir = tempdir();
    let root = dir.path().join("broken");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("config.json"), r#"{"model_type":"llama"}"#).unwrap();
    write_safetensors(&root.join("shard-1.safetensors"), &[("a", "F32", &[2], 8)]);
    fs::write(
        root.join("model.safetensors.index.json"),
        r#"{"weight_map":{"a":"shard-1.safetensors","b":"shard-9.safetensors"}}"#,
    )
    .unwrap();

    let err = inspect(&root, None).unwrap_err();
    assert_eq!(err.code(), ModelConvertErrorCodeDto::CorruptFile);
}

#[test]
fn hf_dir_without_config_is_missing_config() {
    let dir = tempdir();
    let root = dir.path().join("no-config");
    fs::create_dir(&root).unwrap();
    write_safetensors(&root.join("shard-1.safetensors"), &[("a", "F32", &[2], 8)]);

    let err = inspect(&root, None).unwrap_err();
    assert_eq!(err.code(), ModelConvertErrorCodeDto::MissingConfig);
    assert!(matches!(err, ConvertError::MissingConfig(_)));
}
