// 参考: I95-model-convert-spec.md §6.5 — 14 个封闭错误码与 wire DTO 的唯一映射点

use std::io;

use assistant_protocol::{ModelConvertErrorCodeDto, ModelConvertErrorDto};

/// 领域错误：`code` 供前端穷尽映射 i18n 文案，`message` 只进调试日志，`detail` 就地折叠。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConvertError {
    #[error("参数非法：{0}")]
    InvalidInput(String),
    #[error("路径不存在：{0}")]
    NotFound(String),
    #[error("格式不受支持：{0}")]
    UnsupportedFormat(String),
    #[error("方向不受支持：{0} → {1}")]
    UnsupportedDirection(String, String),
    #[error("架构不受支持：{0}")]
    UnsupportedArchitecture(String),
    #[error("tokenizer 不受支持：{0}")]
    UnsupportedTokenizer(String),
    #[error("缺少 config.json：{0}")]
    MissingConfig(String),
    #[error("缺少 tokenizer.json：{0}")]
    MissingTokenizer(String),
    #[error("文件结构损坏：{0}")]
    CorruptFile(String),
    #[error("输出已存在：{0}")]
    OutputExists(String),
    #[error("已有作业在运行")]
    Busy,
    #[error("空间不足：需要 {required} 字节，可用 {available} 字节")]
    InsufficientSpace { required: u64, available: u64 },
    #[error("已取消")]
    Cancelled,
    #[error("I/O 失败：{0}")]
    Io(String),
}

impl ConvertError {
    pub fn code(&self) -> ModelConvertErrorCodeDto {
        match self {
            ConvertError::InvalidInput(_) => ModelConvertErrorCodeDto::InvalidInput,
            ConvertError::NotFound(_) => ModelConvertErrorCodeDto::NotFound,
            ConvertError::UnsupportedFormat(_) => ModelConvertErrorCodeDto::UnsupportedFormat,
            ConvertError::UnsupportedDirection(_, _) => {
                ModelConvertErrorCodeDto::UnsupportedDirection
            }
            ConvertError::UnsupportedArchitecture(_) => {
                ModelConvertErrorCodeDto::UnsupportedArchitecture
            }
            ConvertError::UnsupportedTokenizer(_) => ModelConvertErrorCodeDto::UnsupportedTokenizer,
            ConvertError::MissingConfig(_) => ModelConvertErrorCodeDto::MissingConfig,
            ConvertError::MissingTokenizer(_) => ModelConvertErrorCodeDto::MissingTokenizer,
            ConvertError::CorruptFile(_) => ModelConvertErrorCodeDto::CorruptFile,
            ConvertError::OutputExists(_) => ModelConvertErrorCodeDto::OutputExists,
            ConvertError::Busy => ModelConvertErrorCodeDto::Busy,
            ConvertError::InsufficientSpace { .. } => ModelConvertErrorCodeDto::InsufficientSpace,
            ConvertError::Cancelled => ModelConvertErrorCodeDto::Cancelled,
            ConvertError::Io(_) => ModelConvertErrorCodeDto::Io,
        }
    }

    /// 就地展示的补充信息；无补充信息的错误返回 `None`（前端只显示文案）。
    pub fn detail(&self) -> Option<String> {
        match self {
            ConvertError::InvalidInput(detail)
            | ConvertError::NotFound(detail)
            | ConvertError::UnsupportedFormat(detail)
            | ConvertError::UnsupportedArchitecture(detail)
            | ConvertError::UnsupportedTokenizer(detail)
            | ConvertError::MissingConfig(detail)
            | ConvertError::MissingTokenizer(detail)
            | ConvertError::CorruptFile(detail)
            | ConvertError::OutputExists(detail)
            | ConvertError::Io(detail) => Some(detail.clone()),
            ConvertError::UnsupportedDirection(source, target) => {
                Some(format!("{source} → {target}"))
            }
            ConvertError::InsufficientSpace {
                required,
                available,
            } => Some(format!("required={required} available={available}")),
            ConvertError::Busy | ConvertError::Cancelled => None,
        }
    }

    pub fn to_dto(&self) -> ModelConvertErrorDto {
        ModelConvertErrorDto {
            code: self.code(),
            message: self.to_string(),
            detail: self.detail(),
        }
    }
}

impl From<ConvertError> for ModelConvertErrorDto {
    fn from(value: ConvertError) -> Self {
        value.to_dto()
    }
}

impl From<io::Error> for ConvertError {
    fn from(value: io::Error) -> Self {
        ConvertError::Io(value.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variant_maps_to_distinct_code() {
        let samples = [
            ConvertError::InvalidInput("x".into()),
            ConvertError::NotFound("x".into()),
            ConvertError::UnsupportedFormat("x".into()),
            ConvertError::UnsupportedDirection("safetensors".into(), "hf_dir".into()),
            ConvertError::UnsupportedArchitecture("x".into()),
            ConvertError::UnsupportedTokenizer("x".into()),
            ConvertError::MissingConfig("x".into()),
            ConvertError::MissingTokenizer("x".into()),
            ConvertError::CorruptFile("x".into()),
            ConvertError::OutputExists("x".into()),
            ConvertError::Busy,
            ConvertError::InsufficientSpace {
                required: 1,
                available: 0,
            },
            ConvertError::Cancelled,
            ConvertError::Io("x".into()),
        ];
        assert_eq!(samples.len(), 14);
        let mut codes = Vec::new();
        for sample in &samples {
            let code = sample.code();
            assert!(!codes.contains(&code), "错误码重复映射：{code:?} 出现两次");
            codes.push(code);
        }
    }

    #[test]
    fn dto_keeps_code_message_and_detail() {
        let err = ConvertError::OutputExists("C:/out/model.safetensors".into());
        let dto = err.to_dto();
        assert_eq!(dto.code, ModelConvertErrorCodeDto::OutputExists);
        assert_eq!(dto.detail.as_deref(), Some("C:/out/model.safetensors"));
        assert!(dto.message.contains("C:/out/model.safetensors"));

        let busy = ConvertError::Busy.to_dto();
        assert_eq!(busy.code, ModelConvertErrorCodeDto::Busy);
        assert_eq!(busy.detail, None);
    }

    #[test]
    fn io_error_keeps_os_message() {
        let err = ConvertError::from(io::Error::new(io::ErrorKind::PermissionDenied, "denied"));
        assert_eq!(err.code(), ModelConvertErrorCodeDto::Io);
        assert!(err.to_string().contains("denied"));
    }
}
