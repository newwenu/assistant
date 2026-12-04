// 参考: docs/store/feature-gating-spec.md §3.2 R12 — 插件边界集中在 feature_plugins/，
// 声明收敛于此，`lib.rs` 只留一行 `mod feature_plugins;`（装配层不再随特性数增长）

pub(crate) mod model_convert_plugin;
pub(crate) mod serial_debug_plugin;
pub(crate) mod timekeeper_plugin;
pub(crate) mod vault_plugin;
