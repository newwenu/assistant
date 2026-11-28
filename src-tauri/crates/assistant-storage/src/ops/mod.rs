//! 存储领域操作（D2）：只收 `&Connection`，返回领域结构；不依赖 `tauri`、不依赖协议 DTO、不发事件。
//!
//! 应用层（`src-tauri/src/cmd/**`、`src-tauri/src/adapters/**`）负责取锁、调用本模块、
//! 把领域结构装配成 DTO；SQL 一律留在这里，应用层不得出现 SQL 字面量或 `rusqlite`
//! 读写 API（G8，只允许引用 `Connection` 类型）。
//!
//! 一张表只有一个 DML 归属：表结构在 `db.rs`，其余读写与清理都在对应子模块，
//! 其它模块只能调用、不得复制 SQL 或留下转发壳（G12）。

pub mod ledger;
pub mod permission;
