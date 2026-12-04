pub mod core;
pub mod wire;

pub use wire::*;

/// Unix **毫秒**时间戳。wire 上为 JSON number，最大可精确表示值为 2^53-1。
pub type Millis = i64;
