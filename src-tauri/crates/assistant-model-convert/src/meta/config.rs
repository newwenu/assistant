// 参考: I95-model-convert-spec.md §6.7 — HF `config.json` → GGUF KV 映射
//
// 纯数据映射，无 IO：必需项缺失一律 `MissingConfig`，架构不在白名单一律
// `UnsupportedArchitecture`，不做「猜架构」。

use serde_json::{json, Value};

use crate::convert::ARCHITECTURES;
use crate::error::ConvertError;
use crate::read::GgufValue;

/// `general.file_type`：0 = 全 F32，1 = 以 F16/BF16 为主（llama.cpp 口径）。
pub const FILE_TYPE_ALL_F32: u32 = 0;
pub const FILE_TYPE_MOSTLY_F16: u32 = 1;

fn u32_field(config: &Value, key: &str) -> Option<u32> {
    let value = config.get(key)?;
    if let Some(int) = value.as_u64() {
        return u32::try_from(int).ok();
    }
    let float = value.as_f64()?;
    if float < 0.0 || float > u32::MAX as f64 {
        return None;
    }
    Some(float.round() as u32)
}

fn f32_field(config: &Value, key: &str) -> Option<f32> {
    config.get(key)?.as_f64().map(|value| value as f32)
}

fn required_u32(config: &Value, key: &str, arch: &str) -> Result<u32, ConvertError> {
    u32_field(config, key).ok_or_else(|| {
        ConvertError::MissingConfig(format!("config.json 缺少 {key}（{arch} 架构必需）"))
    })
}

fn required_f32(config: &Value, key: &str, arch: &str) -> Result<f32, ConvertError> {
    f32_field(config, key).ok_or_else(|| {
        ConvertError::MissingConfig(format!("config.json 缺少 {key}（{arch} 架构必需）"))
    })
}

/// HF `model_type` 与 GGUF 架构名的差异（`TBR2` 扩展时的显式别名，不做推测）。
const HF_TO_GGUF_ARCH: &[(&str, &str)] = &[("deepseek_v2", "deepseek2")];

fn gguf_arch_of(hf_name: &str) -> String {
    HF_TO_GGUF_ARCH
        .iter()
        .find(|(hf, _)| *hf == hf_name)
        .map(|(_, gguf)| gguf.to_string())
        .unwrap_or_else(|| hf_name.to_string())
}

fn hf_model_type_of(gguf_arch: &str) -> String {
    HF_TO_GGUF_ARCH
        .iter()
        .find(|(_, gguf)| *gguf == gguf_arch)
        .map(|(hf, _)| hf.to_string())
        .unwrap_or_else(|| gguf_arch.to_string())
}

/// 架构名（`model_type` 优先，回退 `architectures[0]` 去掉任务后缀），并归一成 GGUF 架构名。
pub fn arch_of(config: &Value) -> Result<String, ConvertError> {
    if let Some(model_type) = config.get("model_type").and_then(Value::as_str) {
        return Ok(gguf_arch_of(&model_type.to_ascii_lowercase()));
    }
    if let Some(first) = config
        .get("architectures")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(Value::as_str)
    {
        let trimmed = first.split("For").next().unwrap_or(first);
        return Ok(gguf_arch_of(&trimmed.to_ascii_lowercase()));
    }
    Err(ConvertError::MissingConfig(
        "config.json 缺少 model_type / architectures".to_string(),
    ))
}

/// `gemma3` 等模型的参数在 `text_config` 内，映射前先展开。
fn params(config: &Value) -> &Value {
    config.get("text_config").unwrap_or(config)
}

/// 生成 GGUF 目标必需 KV（§6.7 的 `general.*` 与 `<arch>.*` 段）。
pub fn gguf_kv(
    config: &Value,
    name: Option<&str>,
    all_f32: bool,
) -> Result<Vec<(String, GgufValue)>, ConvertError> {
    let arch = arch_of(config)?;
    if !ARCHITECTURES.contains(&arch.as_str()) {
        return Err(ConvertError::UnsupportedArchitecture(format!(
            "架构 {arch} 不在白名单 {ARCHITECTURES:?}"
        )));
    }
    let params = params(config);

    let head_count = required_u32(params, "num_attention_heads", &arch)?;
    let hidden_size = required_u32(params, "hidden_size", &arch)?;
    let head_count_kv = u32_field(params, "num_key_value_heads").unwrap_or(head_count);
    let dimension_count = u32_field(params, "head_dim")
        .filter(|value| *value > 0)
        .unwrap_or_else(|| hidden_size / head_count.max(1));

    let mut kv: Vec<(String, GgufValue)> = Vec::new();
    kv.push(("general.architecture".into(), GgufValue::Str(arch.clone())));
    kv.push((
        "general.name".into(),
        GgufValue::Str(name.unwrap_or("model").to_string()),
    ));
    kv.push((
        "general.file_type".into(),
        GgufValue::U32(if all_f32 {
            FILE_TYPE_ALL_F32
        } else {
            FILE_TYPE_MOSTLY_F16
        }),
    ));

    kv.push((
        format!("{arch}.context_length"),
        GgufValue::U32(required_u32(params, "max_position_embeddings", &arch)?),
    ));
    kv.push((
        format!("{arch}.embedding_length"),
        GgufValue::U32(hidden_size),
    ));
    kv.push((
        format!("{arch}.block_count"),
        GgufValue::U32(required_u32(params, "num_hidden_layers", &arch)?),
    ));
    kv.push((
        format!("{arch}.feed_forward_length"),
        GgufValue::U32(required_u32(params, "intermediate_size", &arch)?),
    ));
    kv.push((
        format!("{arch}.attention.head_count"),
        GgufValue::U32(head_count),
    ));
    kv.push((
        format!("{arch}.attention.head_count_kv"),
        GgufValue::U32(head_count_kv),
    ));
    kv.push((
        format!("{arch}.attention.layer_norm_rms_epsilon"),
        GgufValue::F32(required_f32(params, "rms_norm_eps", &arch)?),
    ));
    kv.push((
        format!("{arch}.rope.freq_base"),
        GgufValue::F32(required_f32(params, "rope_theta", &arch)?),
    ));
    kv.push((
        format!("{arch}.rope.dimension_count"),
        GgufValue::U32(dimension_count),
    ));
    Ok(kv)
}

fn kv_get<'a>(kv: &'a [(String, GgufValue)], key: &str) -> Option<&'a GgufValue> {
    kv.iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

fn kv_u32(kv: &[(String, GgufValue)], key: &str, arch: &str) -> Result<u32, ConvertError> {
    kv_get(kv, key)
        .and_then(GgufValue::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or_else(|| ConvertError::MissingConfig(format!("GGUF 缺少 {key}（{arch} 架构必需）")))
}

fn kv_f32(kv: &[(String, GgufValue)], key: &str, arch: &str) -> Result<f32, ConvertError> {
    kv_get(kv, key)
        .and_then(GgufValue::as_f64)
        .map(|value| value as f32)
        .ok_or_else(|| ConvertError::MissingConfig(format!("GGUF 缺少 {key}（{arch} 架构必需）")))
}

/// 由 GGUF 元数据合成 `config.json`（`TBR1` 的 config 侧）：只回填 §6.7 映射过的字段，
/// 不做「补齐一切超参」的推测；架构不在白名单同样 `UnsupportedArchitecture`。
pub fn hf_config(kv: &[(String, GgufValue)]) -> Result<Value, ConvertError> {
    let arch = kv_get(kv, "general.architecture")
        .and_then(GgufValue::as_str)
        .ok_or_else(|| ConvertError::MissingConfig("GGUF 缺少 general.architecture".to_string()))?
        .to_ascii_lowercase();
    if !ARCHITECTURES.contains(&arch.as_str()) {
        return Err(ConvertError::UnsupportedArchitecture(format!(
            "架构 {arch} 不在白名单 {ARCHITECTURES:?}"
        )));
    }

    let head_count = kv_u32(kv, &format!("{arch}.attention.head_count"), &arch)?;
    let hidden_size = kv_u32(kv, &format!("{arch}.embedding_length"), &arch)?;
    let head_count_kv = kv_get(kv, &format!("{arch}.attention.head_count_kv"))
        .and_then(GgufValue::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or(head_count);
    let dimension_count = kv_get(kv, &format!("{arch}.rope.dimension_count"))
        .and_then(GgufValue::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value > 0)
        .unwrap_or_else(|| hidden_size / head_count.max(1));

    Ok(json!({
        "model_type": hf_model_type_of(&arch),
        "hidden_size": hidden_size,
        "num_hidden_layers": kv_u32(kv, &format!("{arch}.block_count"), &arch)?,
        "num_attention_heads": head_count,
        "num_key_value_heads": head_count_kv,
        "intermediate_size": kv_u32(kv, &format!("{arch}.feed_forward_length"), &arch)?,
        "max_position_embeddings": kv_u32(kv, &format!("{arch}.context_length"), &arch)?,
        "rms_norm_eps": kv_f32(kv, &format!("{arch}.attention.layer_norm_rms_epsilon"), &arch)?,
        "rope_theta": kv_f32(kv, &format!("{arch}.rope.freq_base"), &arch)?,
        "head_dim": dimension_count,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn basic_config(model_type: &str) -> Value {
        json!({
            "model_type": model_type,
            "hidden_size": 4096,
            "num_attention_heads": 32,
            "num_key_value_heads": 32,
            "num_hidden_layers": 32,
            "intermediate_size": 11008,
            "max_position_embeddings": 4096,
            "rms_norm_eps": 1e-5,
            "rope_theta": 10000.0,
        })
    }

    #[test]
    fn deepseek_v2_maps_to_deepseek2_arch() {
        let config = basic_config("deepseek_v2");
        let kv = gguf_kv(&config, Some("ds"), true).unwrap();
        assert_eq!(
            kv_get(&kv, "general.architecture").and_then(GgufValue::as_str),
            Some("deepseek2"),
            "HF model_type 必须显式别名到 GGUF 架构名"
        );
        let back = hf_config(&kv).unwrap();
        assert_eq!(
            back["model_type"], "deepseek_v2",
            "反向合成必须回到 HF 原始 model_type"
        );
    }

    #[test]
    fn phi3_is_whitelisted() {
        let config = basic_config("phi3");
        let kv = gguf_kv(&config, Some("phi"), true).unwrap();
        assert_eq!(
            kv_get(&kv, "general.architecture").and_then(GgufValue::as_str),
            Some("phi3")
        );
    }

    #[test]
    fn arch_outside_whitelist_is_rejected() {
        let config = basic_config("gpt2");
        assert!(matches!(
            gguf_kv(&config, None, true),
            Err(ConvertError::UnsupportedArchitecture(_))
        ));
    }
}
