// 参考: I95-model-convert-spec.md §4.1 — 格式检测：后缀候选 + magic / opcode 校验
//
// 只回答「这是什么」，不读张量；代价上界是每个文件读一次头部窗口（torch_bin 最多 8 MiB）。

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use assistant_protocol::ModelSourceKindDto;

use crate::error::ConvertError;

const GGUF_MAGIC: [u8; 4] = *b"GGUF";
const GGUF_MIN_VERSION: u32 = 2;
const GGUF_MAX_VERSION: u32 = 3;
const SAFETENSORS_HEAD_WINDOW: usize = 64;
const SAFETENSORS_HEADER_LIMIT: u64 = 100 * 1024 * 1024;
const PICKLE_PROTO_MARKER: u8 = 0x80;
const PICKLE_PROTO_MIN: u8 = 2;
const PICKLE_PROTO_MAX: u8 = 5;
const TORCH_BIN_SCAN_BYTES: u64 = 8 * 1024 * 1024;
const TORCH_BIN_SYMBOL: &[u8] = b"_rebuild_tensor_v2";

/// 检测源格式（§4.1）：目录先判 HuggingFace 布局，文件按后缀候选再验 magic。
pub fn detect(path: &Path) -> Result<ModelSourceKindDto, ConvertError> {
    let meta = fs::metadata(path).map_err(|err| map_io_error(err, path))?;
    if meta.is_dir() {
        return detect_dir(path);
    }
    detect_file(path)
}

fn detect_dir(path: &Path) -> Result<ModelSourceKindDto, ConvertError> {
    let config = path.join("config.json");
    if !config.is_file() {
        return Err(ConvertError::MissingConfig(config.display().to_string()));
    }
    let entries = fs::read_dir(path).map_err(|err| map_io_error(err, path))?;
    let mut has_weights = false;
    for entry in entries {
        let entry = entry.map_err(|err| map_io_error(err, path))?;
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name.ends_with(".safetensors") || name.ends_with(".bin") {
            has_weights = true;
            break;
        }
    }
    if !has_weights {
        return Err(ConvertError::UnsupportedFormat(format!(
            "{} 内没有权重文件（.safetensors / .bin）",
            path.display()
        )));
    }
    Ok(ModelSourceKindDto::HfDir)
}

fn detect_file(path: &Path) -> Result<ModelSourceKindDto, ConvertError> {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "safetensors" => verify_safetensors(path),
        "gguf" => verify_gguf(path),
        "bin" | "pt" | "pth" => verify_torch_bin(path),
        other => Err(ConvertError::UnsupportedFormat(format!(
            "后缀不受支持：{}（期望 .safetensors / .gguf / .bin / .pt）",
            if other.is_empty() {
                "(无后缀)"
            } else {
                other
            }
        ))),
    }
}

fn verify_safetensors(path: &Path) -> Result<ModelSourceKindDto, ConvertError> {
    let mut file = File::open(path).map_err(|err| map_io_error(err, path))?;
    let len = file
        .metadata()
        .map_err(|err| map_io_error(err, path))?
        .len();
    if len < 9 {
        return Err(ConvertError::CorruptFile(format!(
            "{} 长度 {len} 不足以容纳 safetensors 头",
            path.display()
        )));
    }
    let mut head = [0u8; 8];
    file.read_exact(&mut head)
        .map_err(|err| map_io_error(err, path))?;
    let header_len = u64::from_le_bytes(head);
    if header_len == 0 || header_len > SAFETENSORS_HEADER_LIMIT {
        return Err(ConvertError::CorruptFile(format!(
            "{} 的 JSON 头长度 {header_len} 越界",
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
    let mut window = vec![0u8; SAFETENSORS_HEAD_WINDOW.min(header_len as usize)];
    file.read_exact(&mut window)
        .map_err(|err| map_io_error(err, path))?;
    let first = window.iter().find(|byte| !byte.is_ascii_whitespace());
    if first != Some(&b'{') {
        return Err(ConvertError::CorruptFile(format!(
            "{} 的 JSON 头不是对象",
            path.display()
        )));
    }
    Ok(ModelSourceKindDto::Safetensors)
}

fn verify_gguf(path: &Path) -> Result<ModelSourceKindDto, ConvertError> {
    let mut file = File::open(path).map_err(|err| map_io_error(err, path))?;
    let mut head = [0u8; 8];
    file.read_exact(&mut head)
        .map_err(|err| map_io_error(err, path))?;
    if head[..4] != GGUF_MAGIC {
        return Err(ConvertError::CorruptFile(format!(
            "{} 的 magic 不是 GGUF",
            path.display()
        )));
    }
    let version = u32::from_le_bytes(head[4..8].try_into().unwrap());
    if !(GGUF_MIN_VERSION..=GGUF_MAX_VERSION).contains(&version) {
        return Err(ConvertError::UnsupportedFormat(format!(
            "{} 的 GGUF 版本 {version} 不在支持范围 {GGUF_MIN_VERSION}..={GGUF_MAX_VERSION}",
            path.display()
        )));
    }
    Ok(ModelSourceKindDto::Gguf)
}

fn verify_torch_bin(path: &Path) -> Result<ModelSourceKindDto, ConvertError> {
    let mut file = File::open(path).map_err(|err| map_io_error(err, path))?;
    let len = file
        .metadata()
        .map_err(|err| map_io_error(err, path))?
        .len();
    let window_len = TORCH_BIN_SCAN_BYTES.min(len) as usize;
    let mut window = vec![0u8; window_len];
    file.read_exact(&mut window)
        .map_err(|err| map_io_error(err, path))?;
    if window.first() != Some(&PICKLE_PROTO_MARKER) {
        return Err(ConvertError::UnsupportedFormat(format!(
            "{} 不是 pickle 协议 2+ 的 torch_bin",
            path.display()
        )));
    }
    let proto = window.get(1).copied().unwrap_or(0);
    if !(PICKLE_PROTO_MIN..=PICKLE_PROTO_MAX).contains(&proto) {
        return Err(ConvertError::UnsupportedFormat(format!(
            "{} 的 pickle 协议 {proto} 不在支持范围 {PICKLE_PROTO_MIN}..={PICKLE_PROTO_MAX}",
            path.display()
        )));
    }
    if !window
        .windows(TORCH_BIN_SYMBOL.len())
        .any(|slot| slot == TORCH_BIN_SYMBOL)
    {
        return Err(ConvertError::UnsupportedFormat(format!(
            "{} 前 {window_len} 字节内缺少 _rebuild_tensor_v2，不是 state_dict",
            path.display()
        )));
    }
    Ok(ModelSourceKindDto::TorchBin)
}

fn map_io_error(err: io::Error, path: &Path) -> ConvertError {
    match err.kind() {
        io::ErrorKind::NotFound => ConvertError::NotFound(path.display().to_string()),
        _ => ConvertError::Io(format!("{}: {err}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn write_file(path: &Path, bytes: &[u8]) {
        fs::write(path, bytes).unwrap();
    }

    fn safetensors_head() -> Vec<u8> {
        let mut bytes = 2u64.to_le_bytes().to_vec();
        bytes.extend_from_slice(b"{}");
        bytes
    }

    fn gguf_head(version: u32) -> Vec<u8> {
        let mut bytes = GGUF_MAGIC.to_vec();
        bytes.extend_from_slice(&version.to_le_bytes());
        bytes.extend_from_slice(&[0u8; 16]);
        bytes
    }

    fn torch_bin_head(with_symbol: bool) -> Vec<u8> {
        let mut bytes = vec![PICKLE_PROTO_MARKER, 2u8];
        if with_symbol {
            bytes.extend_from_slice(b"X\x04\x00\x00\x00_rebuild_tensor_v2");
        }
        bytes.extend_from_slice(&[0u8; 64]);
        bytes
    }

    #[test]
    fn missing_path_is_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope.safetensors");
        assert_eq!(
            detect(&missing).unwrap_err().code(),
            assistant_protocol::ModelConvertErrorCodeDto::NotFound
        );
    }

    #[test]
    fn directory_requires_config_and_weights() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            detect(dir.path()),
            Err(ConvertError::MissingConfig(_))
        ));

        write_file(&dir.path().join("config.json"), b"{}");
        assert!(matches!(
            detect(dir.path()),
            Err(ConvertError::UnsupportedFormat(_))
        ));

        write_file(&dir.path().join("model.safetensors"), &safetensors_head());
        assert_eq!(detect(dir.path()).unwrap(), ModelSourceKindDto::HfDir);
    }

    #[test]
    fn safetensors_needs_valid_json_head() {
        let dir = tempfile::tempdir().unwrap();

        let good = dir.path().join("good.safetensors");
        write_file(&good, &safetensors_head());
        assert_eq!(detect(&good).unwrap(), ModelSourceKindDto::Safetensors);

        let truncated = dir.path().join("truncated.safetensors");
        write_file(&truncated, &[1u8; 8]);
        assert!(matches!(
            detect(&truncated),
            Err(ConvertError::CorruptFile(_))
        ));

        let not_object = dir.path().join("array.safetensors");
        let mut bytes = 3u64.to_le_bytes().to_vec();
        bytes.extend_from_slice(b"[1]");
        write_file(&not_object, &bytes);
        assert!(matches!(
            detect(&not_object),
            Err(ConvertError::CorruptFile(_))
        ));
    }

    #[test]
    fn gguf_checks_magic_and_version() {
        let dir = tempfile::tempdir().unwrap();

        let good = dir.path().join("v3.gguf");
        write_file(&good, &gguf_head(3));
        assert_eq!(detect(&good).unwrap(), ModelSourceKindDto::Gguf);

        let bad_magic = dir.path().join("magic.gguf");
        write_file(&bad_magic, b"GGML\0\0\0\0");
        assert!(matches!(
            detect(&bad_magic),
            Err(ConvertError::CorruptFile(_))
        ));

        let bad_version = dir.path().join("v1.gguf");
        write_file(&bad_version, &gguf_head(1));
        assert!(matches!(
            detect(&bad_version),
            Err(ConvertError::UnsupportedFormat(_))
        ));
    }

    #[test]
    fn torch_bin_requires_pickle_proto_and_symbol() {
        let dir = tempfile::tempdir().unwrap();

        let good = dir.path().join("model.bin");
        write_file(&good, &torch_bin_head(true));
        assert_eq!(detect(&good).unwrap(), ModelSourceKindDto::TorchBin);

        let legacy = dir.path().join("legacy.bin");
        write_file(&legacy, b"(dp0\n");
        assert!(matches!(
            detect(&legacy),
            Err(ConvertError::UnsupportedFormat(_))
        ));

        let no_symbol = dir.path().join("plain.bin");
        write_file(&no_symbol, &torch_bin_head(false));
        assert!(matches!(
            detect(&no_symbol),
            Err(ConvertError::UnsupportedFormat(_))
        ));
    }

    #[test]
    fn unknown_extension_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("weights.ckpt");
        write_file(&path, b"whatever");
        assert!(matches!(
            detect(&path),
            Err(ConvertError::UnsupportedFormat(_))
        ));
    }
}
