// 参考: I95-model-convert-spec.md §6.7 — HF `tokenizer.json` → GGUF 词表 / merges 映射
//
// 只做 `gpt2`（BPE）与 `llama`（SPM）两类；其余类型 `UnsupportedTokenizer`，宁拒不猜（R1）。

use std::fs;
use std::path::Path;

use serde_json::{json, Map, Value};

use crate::error::ConvertError;
use crate::read::GgufValue;

/// `llama_token_type`（与 `llama.h` 一致）。
pub const TOKEN_TYPE_UNKNOWN: u32 = 2;
pub const TOKEN_TYPE_NORMAL: u32 = 1;
pub const TOKEN_TYPE_CONTROL: u32 = 3;
pub const TOKEN_TYPE_BYTE: u32 = 6;

const BOS_CANDIDATES: &[&str] = &[
    "<s>",
    "<bos>",
    "<|begin_of_text|>",
    "<|startoftext|>",
    "[CLS]",
];
const EOS_CANDIDATES: &[&str] = &[
    "</s>",
    "<eos>",
    "<|end_of_text|>",
    "<|endoftext|>",
    "<|eot_id|>",
    "<|im_end|>",
    "[SEP]",
];
const PAD_CANDIDATES: &[&str] = &["<pad>", "[PAD]", "<|padding|>", "<|pad|>"];
const UNK_CANDIDATES: &[&str] = &["<unk>", "[UNK]", "<|unknown|>"];

fn find_token(vocab: &[String], candidates: &[&str]) -> Option<u32> {
    candidates.iter().find_map(|candidate| {
        vocab
            .iter()
            .position(|token| token == candidate)
            .map(|index| index as u32)
    })
}

/// 词表与 token 类型（按 id 稠密排列，空洞即 `CorruptFile`）。
fn collect_vocab(tokenizer: &Value) -> Result<(Vec<String>, Vec<u32>), ConvertError> {
    let model = tokenizer
        .get("model")
        .ok_or_else(|| ConvertError::MissingTokenizer("tokenizer.json 缺少 model".to_string()))?;
    let vocab = model
        .get("vocab")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            ConvertError::MissingTokenizer("tokenizer.json 缺少 model.vocab".to_string())
        })?;

    let mut max_id: Option<usize> = None;
    for value in vocab.values() {
        let id = value.as_u64().ok_or_else(|| {
            ConvertError::CorruptFile("model.vocab 的 id 不是无符号整数".to_string())
        })? as usize;
        max_id = Some(max_id.map_or(id, |current| current.max(id)));
    }
    let count = max_id.map(|id| id + 1).unwrap_or(0);
    let mut tokens: Vec<Option<String>> = vec![None; count];
    for (token, value) in vocab {
        let id = value.as_u64().unwrap() as usize;
        if tokens[id].is_some() {
            return Err(ConvertError::CorruptFile(format!(
                "model.vocab 的 id {id} 重复"
            )));
        }
        tokens[id] = Some(token.clone());
    }
    let mut out = Vec::with_capacity(count);
    for (id, token) in tokens.into_iter().enumerate() {
        out.push(
            token
                .ok_or_else(|| ConvertError::CorruptFile(format!("model.vocab 的 id {id} 空洞")))?,
        );
    }
    Ok((out, vec![TOKEN_TYPE_NORMAL; count]))
}

fn collect_added_tokens(
    tokenizer: &Value,
    tokens: &mut Vec<String>,
    types: &mut Vec<u32>,
) -> Result<Vec<(u32, String, bool)>, ConvertError> {
    let mut added: Vec<(u32, String, bool)> = Vec::new();
    let Some(items) = tokenizer.get("added_tokens").and_then(Value::as_array) else {
        return Ok(added);
    };
    for item in items {
        let id = item
            .get("id")
            .and_then(Value::as_u64)
            .ok_or_else(|| ConvertError::CorruptFile("added_tokens 的 id 缺失".to_string()))?
            as usize;
        let content = item
            .get("content")
            .and_then(Value::as_str)
            .ok_or_else(|| ConvertError::CorruptFile("added_tokens 的 content 缺失".to_string()))?;
        let special = item
            .get("special")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if id > tokens.len() {
            return Err(ConvertError::CorruptFile(format!(
                "added_tokens 的 id {id} 与词表 {} 不连续",
                tokens.len()
            )));
        }
        if id == tokens.len() {
            tokens.push(content.to_string());
            types.push(if special {
                TOKEN_TYPE_CONTROL
            } else {
                TOKEN_TYPE_NORMAL
            });
        } else if tokens[id] != content {
            return Err(ConvertError::CorruptFile(format!(
                "added_tokens 的 id {id} 与 model.vocab 冲突"
            )));
        }
        added.push((id as u32, content.to_string(), special));
    }
    Ok(added)
}

fn collect_merges(tokenizer: &Value, model_name: &str) -> Result<Vec<String>, ConvertError> {
    let Some(merges) = tokenizer.get("model").and_then(|model| model.get("merges")) else {
        return if model_name == "gpt2" {
            Err(ConvertError::MissingTokenizer(
                "BPE 分词器缺少 model.merges".to_string(),
            ))
        } else {
            Ok(Vec::new())
        };
    };
    let items = merges
        .as_array()
        .ok_or_else(|| ConvertError::CorruptFile("model.merges 不是数组".to_string()))?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if let Some(text) = item.as_str() {
            out.push(text.to_string());
            continue;
        }
        let pair = item
            .as_array()
            .filter(|pair| pair.len() == 2)
            .ok_or_else(|| {
                ConvertError::CorruptFile("model.merges 项既非字符串也非二元组".to_string())
            })?;
        let left = pair[0]
            .as_str()
            .ok_or_else(|| ConvertError::CorruptFile("model.merges 项含非字符串".to_string()))?;
        let right = pair[1]
            .as_str()
            .ok_or_else(|| ConvertError::CorruptFile("model.merges 项含非字符串".to_string()))?;
        out.push(format!("{left} {right}"));
    }
    Ok(out)
}

/// 生成 GGUF 目标的分词器 KV（§6.7）。`chat_template` 有值才写。
pub fn gguf_kv(
    tokenizer: &Value,
    chat_template: Option<&str>,
) -> Result<Vec<(String, GgufValue)>, ConvertError> {
    let model_type = tokenizer
        .get("model")
        .and_then(|model| model.get("type"))
        .and_then(Value::as_str)
        .ok_or_else(|| {
            ConvertError::MissingTokenizer("tokenizer.json 缺少 model.type".to_string())
        })?;
    let model_name = match model_type {
        "BPE" => "gpt2",
        "Unigram" => "llama",
        other => {
            return Err(ConvertError::UnsupportedTokenizer(format!(
                "分词器类型 {other} 只支持 BPE / Unigram"
            )))
        }
    };

    let (mut tokens, mut types) = collect_vocab(tokenizer)?;
    let added = collect_added_tokens(tokenizer, &mut tokens, &mut types)?;

    if model_name == "llama" {
        for (index, token) in tokens.iter().enumerate() {
            if token.len() == 6 && token.starts_with("<0x") && token.ends_with('>') {
                types[index] = TOKEN_TYPE_BYTE;
            } else if token.starts_with('<') && token.ends_with('>') {
                types[index] = TOKEN_TYPE_CONTROL;
            }
        }
    }
    if let Some(unk) = find_token(&tokens, UNK_CANDIDATES) {
        types[unk as usize] = TOKEN_TYPE_UNKNOWN;
    }

    let merges = collect_merges(tokenizer, model_name)?;

    let bos = find_token(&tokens, BOS_CANDIDATES).ok_or_else(|| {
        ConvertError::MissingTokenizer("tokenizer.json 缺少 bos token".to_string())
    })?;
    let eos = find_token(&tokens, EOS_CANDIDATES).ok_or_else(|| {
        ConvertError::MissingTokenizer("tokenizer.json 缺少 eos token".to_string())
    })?;
    let padding = find_token(&tokens, PAD_CANDIDATES).unwrap_or(bos);

    let mut kv: Vec<(String, GgufValue)> = Vec::new();
    kv.push((
        "tokenizer.ggml.model".into(),
        GgufValue::Str(model_name.to_string()),
    ));
    kv.push((
        "tokenizer.ggml.tokens".into(),
        GgufValue::Array(tokens.into_iter().map(GgufValue::Str).collect()),
    ));
    kv.push((
        "tokenizer.ggml.token_types".into(),
        GgufValue::Array(types.into_iter().map(GgufValue::U32).collect()),
    ));
    if !merges.is_empty() {
        kv.push((
            "tokenizer.ggml.merges".into(),
            GgufValue::Array(merges.into_iter().map(GgufValue::Str).collect()),
        ));
    }
    kv.push(("tokenizer.ggml.bos_token_id".into(), GgufValue::U32(bos)));
    kv.push(("tokenizer.ggml.eos_token_id".into(), GgufValue::U32(eos)));
    kv.push((
        "tokenizer.ggml.padding_token_id".into(),
        GgufValue::U32(padding),
    ));
    kv.push((
        "tokenizer.ggml.add_bos_token".into(),
        GgufValue::Bool(model_name == "llama"),
    ));
    kv.push((
        "tokenizer.ggml.add_eos_token".into(),
        GgufValue::Bool(model_name == "llama"),
    ));
    if let Some(template) = chat_template.filter(|text| !text.is_empty()) {
        kv.push((
            "tokenizer.ggml.chat_template".into(),
            GgufValue::Str(template.to_string()),
        ));
    }

    let _ = added;
    Ok(kv)
}

/// GGUF KV 里的分词器数组（缺项为 `None`，类型不符为 `CorruptFile`）。
fn kv_str_array(
    kv: &[(String, GgufValue)],
    key: &str,
) -> Result<Option<Vec<String>>, ConvertError> {
    let Some(value) = kv.iter().find(|(name, _)| name == key).map(|(_, v)| v) else {
        return Ok(None);
    };
    let GgufValue::Array(items) = value else {
        return Err(ConvertError::CorruptFile(format!("{key} 不是数组")));
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let text = item
            .as_str()
            .ok_or_else(|| ConvertError::CorruptFile(format!("{key} 含非字符串项")))?;
        out.push(text.to_string());
    }
    Ok(Some(out))
}

fn kv_u32_array(kv: &[(String, GgufValue)], key: &str) -> Result<Option<Vec<u32>>, ConvertError> {
    let Some(value) = kv.iter().find(|(name, _)| name == key).map(|(_, v)| v) else {
        return Ok(None);
    };
    let GgufValue::Array(items) = value else {
        return Err(ConvertError::CorruptFile(format!("{key} 不是数组")));
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let id = item
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| ConvertError::CorruptFile(format!("{key} 含非无符号整数项")))?;
        out.push(id);
    }
    Ok(Some(out))
}

fn kv_u32(kv: &[(String, GgufValue)], key: &str) -> Option<u32> {
    kv.iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
        .and_then(GgufValue::as_u64)
        .and_then(|value| u32::try_from(value).ok())
}

/// 由 GGUF 词表合成 HF `tokenizer.json`（`TBR1`）：只认 `gpt2` / `llama` 两类，
/// 其余 `UnsupportedTokenizer`（合成错的词表比拒绝更糟）。
pub fn hf_tokenizer(kv: &[(String, GgufValue)]) -> Result<Value, ConvertError> {
    let model_name = kv
        .iter()
        .find(|(name, _)| name == "tokenizer.ggml.model")
        .map(|(_, value)| value)
        .and_then(GgufValue::as_str)
        .ok_or_else(|| {
            ConvertError::MissingTokenizer("GGUF 缺少 tokenizer.ggml.model".to_string())
        })?;
    if !matches!(model_name, "gpt2" | "llama") {
        return Err(ConvertError::UnsupportedTokenizer(format!(
            "GGUF 分词器类型 {model_name} 只支持 gpt2 / llama"
        )));
    }

    let tokens = kv_str_array(kv, "tokenizer.ggml.tokens")?
        .filter(|items| !items.is_empty())
        .ok_or_else(|| {
            ConvertError::MissingTokenizer("GGUF 缺少 tokenizer.ggml.tokens".to_string())
        })?;
    let types =
        kv_u32_array(kv, "tokenizer.ggml.token_types")?.filter(|items| items.len() == tokens.len());
    let merges = kv_str_array(kv, "tokenizer.ggml.merges")?.unwrap_or_default();
    if model_name == "gpt2" && merges.is_empty() {
        return Err(ConvertError::MissingTokenizer(
            "GGUF 缺少 tokenizer.ggml.merges".to_string(),
        ));
    }

    let mut vocab = Map::new();
    for (id, token) in tokens.iter().enumerate() {
        vocab.insert(token.clone(), Value::from(id as u64));
    }

    let special_ids: Vec<u32> = ["bos", "eos", "padding"]
        .iter()
        .filter_map(|name| kv_u32(kv, &format!("tokenizer.ggml.{name}_token_id")))
        .collect();
    let unk_id = types.as_ref().and_then(|items| {
        items
            .iter()
            .position(|kind| *kind == TOKEN_TYPE_UNKNOWN)
            .map(|index| index as u32)
    });
    let mut added_ids: Vec<u32> = Vec::new();
    if let Some(items) = types.as_ref() {
        for (index, kind) in items.iter().enumerate() {
            if *kind == TOKEN_TYPE_CONTROL {
                added_ids.push(index as u32);
            }
        }
    }
    for id in special_ids {
        if !added_ids.contains(&id) {
            added_ids.push(id);
        }
    }
    added_ids.sort_unstable();

    let added_tokens: Vec<Value> = added_ids
        .into_iter()
        .filter_map(|id| {
            tokens.get(id as usize).map(|content| {
                json!({
                    "id": id,
                    "content": content,
                    "single_word": false,
                    "lstrip": false,
                    "rstrip": false,
                    "normalized": false,
                    "special": true,
                })
            })
        })
        .collect();

    let unk_token = unk_id
        .and_then(|id| tokens.get(id as usize))
        .map(|token| Value::String(token.clone()))
        .unwrap_or(Value::Null);

    // GGUF 只存词表与类型，不存 Unigram 打分；合成时统一给 0.0（TBR1 的已知近似）。
    let model = if model_name == "gpt2" {
        json!({
            "type": "BPE",
            "dropout": null,
            "unk_token": unk_token,
            "continuing_subword_prefix": null,
            "end_of_word_suffix": null,
            "fuse_unk": false,
            "byte_fallback": false,
            "vocab": vocab,
            "merges": merges,
        })
    } else {
        let unigram: Vec<Value> = tokens.iter().map(|token| json!([token, 0.0])).collect();
        json!({
            "type": "Unigram",
            "unk_id": unk_id.unwrap_or(0),
            "byte_fallback": true,
            "vocab": unigram,
        })
    };

    Ok(json!({
        "version": "1.0",
        "truncation": null,
        "padding": null,
        "added_tokens": added_tokens,
        "normalizer": null,
        "pre_tokenizer": null,
        "post_processor": null,
        "decoder": null,
        "model": model,
    }))
}

/// 从 GGUF KV 取 chat template（缺项或空串为 `None`）。
pub fn chat_template_from_kv(kv: &[(String, GgufValue)]) -> Option<String> {
    kv.iter()
        .find(|(name, _)| name == "tokenizer.ggml.chat_template")
        .map(|(_, value)| value)
        .and_then(GgufValue::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// 读取同目录的 chat template（`chat_template.jinja` 优先，回退 `tokenizer_config.json`）。
pub fn read_chat_template(dir: &Path) -> Option<String> {
    if let Ok(text) = fs::read_to_string(dir.join("chat_template.jinja")) {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    let text = fs::read_to_string(dir.join("tokenizer_config.json")).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value
        .get("chat_template")
        .and_then(Value::as_str)
        .filter(|template| !template.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpt2_kv() -> Vec<(String, GgufValue)> {
        let tokenizer = json!({
            "model": {
                "type": "BPE",
                "vocab": {"<s>": 0, "</s>": 1, "a": 2, "b": 3},
                "merges": ["a b"],
            },
        });
        gguf_kv(&tokenizer, None).unwrap()
    }

    #[test]
    fn gpt2_gguf_synthesizes_bpe_tokenizer() {
        let tokenizer = hf_tokenizer(&gpt2_kv()).unwrap();
        assert_eq!(tokenizer["model"]["type"], "BPE");
        assert_eq!(tokenizer["model"]["vocab"]["a"], 2);
        assert_eq!(tokenizer["model"]["merges"], json!(["a b"]));
    }

    #[test]
    fn llama_gguf_synthesizes_unigram_tokenizer() {
        let tokenizer = json!({
            "model": {
                "type": "Unigram",
                "vocab": {"<s>": 0, "</s>": 1, "hello": 2},
            },
        });
        let kv = gguf_kv(&tokenizer, None).unwrap();
        let back = hf_tokenizer(&kv).unwrap();
        assert_eq!(back["model"]["type"], "Unigram");
        assert_eq!(back["model"]["vocab"].as_array().unwrap().len(), 3);
        assert_eq!(back["model"]["byte_fallback"], true);
    }

    #[test]
    fn unsupported_model_is_rejected() {
        let kv = vec![(
            "tokenizer.ggml.model".to_string(),
            GgufValue::Str("bert".to_string()),
        )];
        assert!(matches!(
            hf_tokenizer(&kv),
            Err(ConvertError::UnsupportedTokenizer(_))
        ));
    }
}
