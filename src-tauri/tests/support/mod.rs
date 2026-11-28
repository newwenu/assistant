// 参考: docs/store/I75-startup-layering-spec.md §5 — 两套门禁共用的源码扫描原语
// 参考: docs/store/I83-consistency-gate-elimination-design.md §2.5 — 命令真源解析共用原语

pub mod command_source;
pub mod scan;
