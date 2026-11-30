pub mod args;
pub mod catalog;
pub mod context;
pub mod definition;
pub mod escalation;
pub mod footer;
pub mod output;
pub mod path;
pub mod result;
pub mod sandbox;
pub mod scratch;
pub mod storage;
pub mod tool_id;
pub mod r#trait;

// 测试夹具：`cargo test` 编 lib 时（cfg(test)）以及其它 package 的集成测试
// （`test-support` feature）都需要它。以 `#[path]` 指向集成测试树里的唯一实现，
// 平台分派只写一次；对集成测试公开，故不能只挂 `#[cfg(test)]`。
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
