//! 模型格式互转（I95）：纯本地权重容器搬运，无网络、无外部进程、无 Python 运行时。
//!
//! 模块边界见 I95-model-convert-spec.md §6.1；`read/*` 与 `write/*` 只通过「张量流」接口
//! 交互，不得互相直接引用。

pub mod convert;
pub mod error;
pub mod inspect;
pub mod job;
pub mod kind;
pub mod meta;
pub mod read;
pub mod tensor;
pub mod write;

pub use convert::{capabilities, validate_start, ARCHITECTURES, SHARD_BYTES_DEFAULT};
pub use error::ConvertError;
pub use inspect::inspect;
pub use job::{CancelFlag, JobEvents, JobReporter, JobSlot};
pub use read::{GgufMeta, GgufValue, SourceInfo, TensorMeta};
pub use tensor::Dtype;
