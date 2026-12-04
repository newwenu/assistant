// 参考: I95-model-convert-spec.md §4.2 — dtype 封闭集合与三方映射的唯一真源
//
// 三方映射（safetensors 字符串 ↔ torch storage 类 ↔ GGML 类型号）只在这里定义一次，
// reader / writer / 体检都从这里取，禁止各自维护一份表。

use crate::error::ConvertError;

/// 逻辑 dtype（封闭集合）。GGUF 无 `U8` / `Bool` 类型号，故 `ggml_type` 返回 `None`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dtype {
    F64,
    F32,
    F16,
    BF16,
    I64,
    I32,
    I16,
    I8,
    U8,
    Bool,
}

impl Dtype {
    pub fn as_str(self) -> &'static str {
        match self {
            Dtype::F64 => "F64",
            Dtype::F32 => "F32",
            Dtype::F16 => "F16",
            Dtype::BF16 => "BF16",
            Dtype::I64 => "I64",
            Dtype::I32 => "I32",
            Dtype::I16 => "I16",
            Dtype::I8 => "I8",
            Dtype::U8 => "U8",
            Dtype::Bool => "BOOL",
        }
    }

    pub fn element_bytes(self) -> usize {
        match self {
            Dtype::F64 | Dtype::I64 => 8,
            Dtype::F32 | Dtype::I32 => 4,
            Dtype::F16 | Dtype::BF16 | Dtype::I16 => 2,
            Dtype::I8 | Dtype::U8 | Dtype::Bool => 1,
        }
    }

    pub fn is_float(self) -> bool {
        matches!(self, Dtype::F64 | Dtype::F32 | Dtype::F16 | Dtype::BF16)
    }

    /// safetensors 头里的 `dtype` 字符串（大写）。
    pub fn from_safetensors(name: &str) -> Option<Self> {
        match name.to_ascii_uppercase().as_str() {
            "F64" => Some(Dtype::F64),
            "F32" => Some(Dtype::F32),
            "F16" => Some(Dtype::F16),
            "BF16" => Some(Dtype::BF16),
            "I64" => Some(Dtype::I64),
            "I32" => Some(Dtype::I32),
            "I16" => Some(Dtype::I16),
            "I8" => Some(Dtype::I8),
            "U8" => Some(Dtype::U8),
            "BOOL" => Some(Dtype::Bool),
            _ => None,
        }
    }

    /// torch_bin pickle 里的 storage 类名（`_rebuild_tensor_v2` 的 storage 类型）。
    pub fn torch_storage(self) -> &'static str {
        match self {
            Dtype::F64 => "DoubleStorage",
            Dtype::F32 => "FloatStorage",
            Dtype::F16 => "HalfStorage",
            Dtype::BF16 => "BFloat16Storage",
            Dtype::I64 => "LongStorage",
            Dtype::I32 => "IntStorage",
            Dtype::I16 => "ShortStorage",
            Dtype::I8 => "CharStorage",
            Dtype::U8 => "ByteStorage",
            Dtype::Bool => "BoolStorage",
        }
    }

    pub fn from_torch_storage(name: &str) -> Option<Self> {
        match name {
            "DoubleStorage" => Some(Dtype::F64),
            "FloatStorage" => Some(Dtype::F32),
            "HalfStorage" => Some(Dtype::F16),
            "BFloat16Storage" => Some(Dtype::BF16),
            "LongStorage" => Some(Dtype::I64),
            "IntStorage" => Some(Dtype::I32),
            "ShortStorage" => Some(Dtype::I16),
            "CharStorage" => Some(Dtype::I8),
            "ByteStorage" => Some(Dtype::U8),
            "BoolStorage" => Some(Dtype::Bool),
            _ => None,
        }
    }

    /// GGML 类型号（llama.cpp `ggml.h` 的 `ggml_type`）。
    pub fn ggml_type(self) -> Option<u32> {
        match self {
            Dtype::F32 => Some(0),
            Dtype::F16 => Some(1),
            Dtype::I8 => Some(24),
            Dtype::I16 => Some(25),
            Dtype::I32 => Some(26),
            Dtype::I64 => Some(27),
            Dtype::F64 => Some(28),
            Dtype::BF16 => Some(30),
            Dtype::U8 | Dtype::Bool => None,
        }
    }

    pub fn from_ggml_type(ty: u32) -> Option<Self> {
        match ty {
            0 => Some(Dtype::F32),
            1 => Some(Dtype::F16),
            24 => Some(Dtype::I8),
            25 => Some(Dtype::I16),
            26 => Some(Dtype::I32),
            27 => Some(Dtype::I64),
            28 => Some(Dtype::F64),
            30 => Some(Dtype::BF16),
            _ => None,
        }
    }
}

/// 目标 dtype 解析（§4.2）：`None` 表示直通；显式值只允许 `F32` / `F16` / `BF16`，
/// 且源张量必须是浮点。
pub fn resolve_target_dtype(source: Dtype, requested: Option<&str>) -> Result<Dtype, ConvertError> {
    let Some(name) = requested else {
        return Ok(source);
    };
    let target = Dtype::from_safetensors(name).ok_or_else(|| {
        ConvertError::InvalidInput(format!("dtype 只接受 F32 / F16 / BF16，收到 {name}"))
    })?;
    if !matches!(target, Dtype::F32 | Dtype::F16 | Dtype::BF16) {
        return Err(ConvertError::InvalidInput(format!(
            "目标 dtype 只接受 F32 / F16 / BF16，收到 {name}"
        )));
    }
    if target == source {
        return Ok(source);
    }
    if !source.is_float() {
        return Err(ConvertError::InvalidInput(format!(
            "非浮点张量只能同 dtype 直通：{} → {}",
            source.as_str(),
            target.as_str()
        )));
    }
    Ok(target)
}

/// 单块张量字节的 dtype 重编码（§4.2）：浮点互转以 f32 为中间值，逐元素直接转换，
/// 不构造中间数组（大张量块下避免 4 倍内存放大）。
pub fn convert_block(bytes: &[u8], from: Dtype, to: Dtype) -> Result<Vec<u8>, ConvertError> {
    if from == to {
        return Ok(bytes.to_vec());
    }
    if !from.is_float() || !to.is_float() {
        return Err(ConvertError::InvalidInput(format!(
            "非浮点张量只能同 dtype 直通：{} → {}",
            from.as_str(),
            to.as_str()
        )));
    }
    let src_bytes = from.element_bytes();
    if bytes.len() % src_bytes != 0 {
        return Err(ConvertError::CorruptFile(format!(
            "{} 张量块长度 {} 不是元素宽度的整数倍",
            from.as_str(),
            bytes.len()
        )));
    }
    let count = bytes.len() / src_bytes;
    let mut out = Vec::with_capacity(count * to.element_bytes());
    for index in 0..count {
        let offset = index * src_bytes;
        let value = match from {
            Dtype::F64 => f64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap()) as f32,
            Dtype::F32 => f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()),
            Dtype::F16 => f16_to_f32(u16::from_le_bytes(
                bytes[offset..offset + 2].try_into().unwrap(),
            )),
            Dtype::BF16 => bf16_to_f32(u16::from_le_bytes(
                bytes[offset..offset + 2].try_into().unwrap(),
            )),
            _ => unreachable!("非浮点源已在上方拒绝"),
        };
        match to {
            Dtype::F64 => out.extend_from_slice(&(f64::from(value)).to_le_bytes()),
            Dtype::F32 => out.extend_from_slice(&value.to_le_bytes()),
            Dtype::F16 => out.extend_from_slice(&f32_to_f16(value).to_le_bytes()),
            Dtype::BF16 => out.extend_from_slice(&f32_to_bf16(value).to_le_bytes()),
            _ => unreachable!("非浮点目标已在上方拒绝"),
        }
    }
    Ok(out)
}

/// f16 → f32（含次正规数归一化）。
pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits as u32) & 0x8000) << 16;
    let exp = ((bits >> 10) & 0x1F) as u32;
    let mant = (bits as u32) & 0x03FF;
    if exp == 0 {
        if mant == 0 {
            return f32::from_bits(sign);
        }
        let mut e = -14i32;
        let mut m = mant;
        while m & 0x0400 == 0 {
            m <<= 1;
            e -= 1;
        }
        let m = m & 0x03FF;
        return f32::from_bits(sign | (((e + 127) as u32) << 23) | (m << 13));
    }
    if exp == 0x1F {
        return f32::from_bits(sign | 0x7F80_0000 | (mant << 13));
    }
    f32::from_bits(sign | ((exp + 112) << 23) | (mant << 13))
}

/// f32 → f16，round-to-nearest-even（§4.2）。
pub fn f32_to_f16(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let abs = bits & 0x7FFF_FFFF;
    if abs >= 0x7F80_0000 {
        let mant = ((abs & 0x007F_FFFF) >> 13) as u16;
        let nan = if abs > 0x7F80_0000 { 0x0200 } else { 0 };
        return sign | 0x7C00 | nan | (mant & 0x03FF);
    }
    let exp = (abs >> 23) as i32 - 127;
    if exp > 15 {
        return sign | 0x7C00;
    }
    if exp < -24 {
        return sign;
    }
    let mant = abs & 0x007F_FFFF;
    if exp < -14 {
        let mant24 = mant | 0x0080_0000;
        let shift = (-exp - 1) as u32;
        let m = mant24 >> shift;
        let rem = mant24 & ((1u32 << shift) - 1);
        let half = 1u32 << (shift - 1);
        let round_up = rem > half || (rem == half && (m & 1) == 1);
        return sign | ((m + round_up as u32) as u16);
    }
    let m = mant >> 13;
    let rem = mant & 0x1FFF;
    let round_up = rem > 0x1000 || (rem == 0x1000 && (m & 1) == 1);
    let m = m + round_up as u32;
    let e = (exp + 15) as u32;
    if m == 0x400 {
        return sign | (((e + 1) as u16) << 10);
    }
    sign | ((e as u16) << 10) | (m as u16)
}

/// bf16 → f32（截断高 16 位，位模式天然保持 inf / nan / 次正规）。
pub fn bf16_to_f32(bits: u16) -> f32 {
    f32::from_bits((bits as u32) << 16)
}

/// f32 → bf16，round-to-nearest-even（§4.2）。
pub fn f32_to_bf16(value: f32) -> u16 {
    let bits = value.to_bits();
    if bits & 0x7FFF_FFFF > 0x7F80_0000 {
        return ((bits >> 16) as u16) | 0x0040;
    }
    let rounding = 0x0000_7FFF + ((bits >> 16) & 1);
    bits.wrapping_add(rounding).wrapping_shr(16) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_way_mapping_round_trips() {
        for dtype in [
            Dtype::F64,
            Dtype::F32,
            Dtype::F16,
            Dtype::BF16,
            Dtype::I64,
            Dtype::I32,
            Dtype::I16,
            Dtype::I8,
            Dtype::U8,
            Dtype::Bool,
        ] {
            assert_eq!(Dtype::from_safetensors(dtype.as_str()), Some(dtype));
            assert_eq!(
                Dtype::from_torch_storage(dtype.torch_storage()),
                Some(dtype)
            );
            if let Some(ty) = dtype.ggml_type() {
                assert_eq!(Dtype::from_ggml_type(ty), Some(dtype));
            }
        }
        assert_eq!(Dtype::U8.ggml_type(), None);
        assert_eq!(Dtype::Bool.ggml_type(), None);
        assert_eq!(Dtype::BF16.ggml_type(), Some(30));
        assert_eq!(Dtype::element_bytes(Dtype::BF16), 2);
    }

    #[test]
    fn resolve_target_dtype_rejects_illegal_combinations() {
        assert_eq!(resolve_target_dtype(Dtype::F32, None), Ok(Dtype::F32));
        assert_eq!(
            resolve_target_dtype(Dtype::F32, Some("F16")),
            Ok(Dtype::F16)
        );
        assert!(resolve_target_dtype(Dtype::I32, Some("F16")).is_err());
        assert!(resolve_target_dtype(Dtype::F32, Some("I8")).is_err());
        assert!(resolve_target_dtype(Dtype::F32, Some("Q4_0")).is_err());
    }

    #[test]
    fn f16_round_trip_keeps_representable_values() {
        for value in [0.0f32, -0.0, 1.0, -2.5, 65504.0, 6.103_515_6e-5] {
            let bits = f32_to_f16(value);
            assert_eq!(f16_to_f32(bits), value, "f16 往返失真：{value}");
        }
        assert_eq!(f32_to_f16(0.0).to_le_bytes(), [0x00, 0x00]);
        assert_eq!(f32_to_f16(-0.0).to_le_bytes(), [0x00, 0x80]);
        assert_eq!(f32_to_f16(1.0), 0x3C00);
        assert_eq!(f32_to_f16(f32::INFINITY), 0x7C00);
        assert_eq!(f32_to_f16(1e10), 0x7C00);
        assert_eq!(f32_to_f16(f32::NAN) & 0x7C00, 0x7C00);
    }

    #[test]
    fn f16_subnormal_and_overflow_edges() {
        assert_eq!(f16_to_f32(0x0001), f32::from_bits(0x3380_0000));
        assert_eq!(f32_to_f16(5.960_464_5e-8), 0x0001);
        assert_eq!(f32_to_f16(2.980_232_2e-8), 0x0000);
        assert_eq!(f32_to_f16(1.0e-8), 0x0000);
        assert_eq!(f32_to_f16(65520.0), 0x7C00);
    }

    #[test]
    fn f16_rounds_half_to_even() {
        assert_eq!(f32_to_f16(f32::from_bits(0x3F80_1000)), 0x3C00);
        assert_eq!(f32_to_f16(f32::from_bits(0x3F80_3000)), 0x3C02);
    }

    #[test]
    fn bf16_rounds_half_to_even() {
        assert_eq!(f32_to_bf16(1.0), 0x3F80);
        assert_eq!(bf16_to_f32(0x3F80), 1.0);
        assert_eq!(f32_to_bf16(f32::from_bits(0x3F80_8000)), 0x3F80);
        assert_eq!(f32_to_bf16(f32::from_bits(0x3F81_8000)), 0x3F82);
        assert_eq!(f32_to_bf16(f32::INFINITY), 0x7F80);
        let nan = f32_to_bf16(f32::NAN);
        assert_eq!(nan & 0x7F80, 0x7F80);
        assert_ne!(nan & 0x007F, 0);
    }

    #[test]
    fn convert_block_recodes_floats_and_passes_non_floats_through() {
        let src = [1.0f32, -2.5, 0.0];
        let mut bytes = Vec::new();
        for value in src {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let half = convert_block(&bytes, Dtype::F32, Dtype::F16).unwrap();
        assert_eq!(half.len(), 6);
        let back = convert_block(&half, Dtype::F16, Dtype::F32).unwrap();
        assert_eq!(back, bytes);

        assert_eq!(
            convert_block(&bytes, Dtype::F32, Dtype::F32).unwrap(),
            bytes
        );
        assert!(convert_block(&bytes, Dtype::F32, Dtype::I32).is_err());
        assert!(convert_block(&[1, 2, 3], Dtype::F32, Dtype::F16).is_err());
    }
}
