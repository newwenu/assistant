# 附件抽取缓存彻底清理规格

| 项 | 值 |
|---|---|
| 状态 | 待实施（清单内联） |
| 日期 | 2026-11-27 |
| 类型 | 简易规格（quicktask，命名与清单规则见 [doc-naming-spec](./doc-naming-spec.md) §7） |
| 适用性 | 满足 §7：① 单一议题（`E2` 清理语义从「只删孤儿」改为「整目录清空」）；② 无跨层契约变更（不改 DTO、不跑 `contract:gen`、不动构建链）；③ 无新增依赖；④ 源码目录 3 个（`assistant-storage`、`cmd/storage`、`app_dirs` 仅注释一行），测试、文案与文档目录按 §7 不计入；⑤ 内联清单 11 项 ≤ 15 |
| 依据 | [CODE-REVIEW-PRINCIPLE](../principle/CODE-REVIEW-PRINCIPLE.md) D1（确定行为）、D4（无双实现）、D5（一致性收敛到单点）、D6（文档与代码一致）、D8（缓存生命周期）；[CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md)（owner 边界） |
| 关联 | I61 存储管理器规格（已归档）的 `E2` 原始设计；[I79](./I79-storage-entry-stats-mode-spec.md) `E2` 采样档与失效理由；[I81](./I81-storage-entry-open-dir-spec.md) §3.2 `E2` 可开目录；[I85](./I85-storage-entry-manage-dialog-spec.md) §5.4 清理弹窗 |
| 影响范围 | 后端：`src-tauri/crates/assistant-storage/src/attachment_store.rs`（及其 `tests/attachment_store.rs`）、`src-tauri/src/cmd/storage/reclaim/executors.rs`、`src-tauri/src/cmd/storage/sample/rows.rs`、`src-tauri/src/app_dirs/registry.rs`（仅注释）、`src-tauri/tests/storage_reclaim.rs`。文案与文档：`src/i18n/locales/{zh-CN,en-US}.json`、`docs/ARCHITECTURE.md`、`docs/store/I79-storage-entry-stats-mode-spec.md`。**不改** DTO、不跑 `contract:gen`、不改前端组件 |
| 一句话 | `attachments/derived` 是**可重建的缓存**，清理动作改为「清空整个目录」而不是「只删找不到基附件的孤儿侧车」；可回收量与执行侧同源为整目录字节 |

---

## 1 现状事实

| 编号 | 事实 | 位置 |
|---|---|---|
| F1 | `E2` 清理只删孤儿：执行器先用 `list_derived()` 过滤 `entry.orphan`，再交给 `purge_derived_orphans` | `src-tauri/src/cmd/storage/reclaim/executors.rs` 的 `execute_derived` |
| F2 | 孤儿判据是「侧车 `stem` 找不到基附件」；附件还在用 → 侧车永远非孤儿 → **永远清不掉**，目录字节基本不下降 | `src-tauri/crates/assistant-storage/src/attachment_store.rs` 的 `list_derived` |
| F3 | 可回收量取孤儿字节与孤儿条数，与实际能删的量同源；但「能删」本身受 F2 限制 | `src-tauri/src/cmd/storage/sample/rows.rs` 的 `derived_sample` |
| F4 | `DerivedEntry.orphan` 只被 `rows.rs` 与 `executors.rs` 两处消费；为算孤儿，`list_derived` 内部先 `list_all()` 枚举一次附件根目录 | `attachment_store.rs`；成本已记在 `src-tauri/src/app_dirs/registry.rs` 的 `E2` 注释 |
| F5 | `AttachmentStore::derived_stats` 与 `AttachmentDirStats` 在生产代码中**无调用方**，仅被两条测试引用 | `attachment_store.rs`、`crates/assistant-storage/tests/attachment_store.rs` |
| F6 | 展示名「附件预览缓存 / Attachment preview cache」、`ARCHITECTURE.md` 写「缩略图等」，与实现（PDF 文本侧车）不符 | `src/i18n/locales/{zh-CN,en-US}.json`、`docs/ARCHITECTURE.md` |
| F7 | 动作名 `RebuildCache` 文案「重新生成缓存」，但 `E2` 与 `E4` 的执行器都只删不重建；重建由使用时惰性发生 | `executors.rs` 的 `execute_derived` / `execute_index`；`src-tauri/crates/assistant-agent/src/multimodal/pdf_text.rs` 的 `extract_or_load` |

## 2 判定

| 编号 | 判定 | 依据 |
|---|---|---|
| D1 | `E2` 语义改为「整目录清空」：删 `derived/` 下全部常规文件（**含在用附件的侧车**），保留基根目录本身。重建交给 `extract_or_load` 在下次发送时惰性完成，不在这里重建 | F1、F2、F7 |
| D2 | 判据不再依赖 orphan：删 `DerivedEntry.orphan` 与 `derived_stem` / `base_stem`，`list_derived` 去掉 `list_all()` 前置枚举（省一次遍历） | F2、F4 |
| D3 | 可回收量 = 目录全部字节与条数，与执行侧同一遍历、同一判据 | F3 |
| D4 | 执行器**自枚举**、不接收计划名单（沿用「执行不认计划」）；保留 `mtime < sampledAt` 的 fail-closed 与伴生残留清理 | 既有 §5.2 纪律 |
| D5 | 动作沿用 `RebuildCache`，不改 DTO；只把文案改成「清空缓存 / Clear cache」——`E4` 同享该文案且语义一致（同样是删完惰性重建） | F7；避免 `contract:gen` |
| D6 | 资格保持静态 `Eligible`（`reason = DerivedCache`）：空目录时按钮可点、结果为 `removed = 0`。不引入「空目录不可点」的新 reason 值，否则动 DTO | 见 X2 |
| D7 | 命名统一为「抽取缓存」：derived 里没有缩略图，只有 PDF 文本侧车 | F6 |
| D8 | 删掉生产无调用方的 `derived_stats` / `AttachmentDirStats`；其两条测试改指向 `list_derived`，保留伴生 `.tmp` 与符号链接两条过滤向量 | F5 |

## 3 目标形态

```text
清理前
attachments/
├── <sha>.pdf            ← 基附件（E1，不动）
└── derived/
    ├── <sha>.extract-v1.txt   ← 在用附件的侧车（今天删不掉）
    └── <gone>.extract-v1.txt  ← 孤儿（今天能删）

清理后（E2「清空缓存」）
attachments/
├── <sha>.pdf            ← 保留
└── derived/             ← 保留基根，目录内清空
下次发送同一 PDF → extract_or_load 未命中 → 重新抽取 → 侧车重建
```

## 4 清单

### B1 owner（`assistant-storage`）

- [ ] B1-1 删 `DerivedEntry.orphan`、`derived_stem`、`base_stem`；`list_derived` 去掉 `list_all()` 前置枚举，只做一次 `derived/` 目录遍历（过滤符号链接、非常规文件、伴生后缀三条不变）。验收：`orphan` 全库无引用，`list_derived` 不再触碰附件根目录
- [ ] B1-2 `purge_derived_orphans(names, sampled_at)` 改为 `purge_all_derived(sampled_at)`：自枚举 `derived/`，删全部常规文件（非符号链接、非常规文件、非伴生后缀、`mtime < sampled_at`），`failed` / `skipped` 口径不变，末尾仍调 `clean_derived_companions`。验收：存在基附件的侧车也被删、基附件不受影响；重复执行第二次全 `skipped` 且不报错
- [ ] B1-3 删 `derived_stats` 与 `AttachmentDirStats`。验收：`cargo check` 无未使用告警

### B2 管理器（`cmd::storage`）

- [ ] B2-1 `execute_derived` 直接调 `purge_all_derived(plan.sampled_at)`，不再 `list_derived` 过滤；枚举失败仍归 `OwnerUnavailable`，删除失败仍归 `Io`。验收：清空后 `removed_bytes` 等于清空前整目录字节
- [ ] B2-2 `derived_sample` 的 `reclaimable` 改为整目录字节与条数（不再算孤儿）。验收：计划 `expected_bytes` 与执行 `removed_bytes` 一致
- [ ] B2-3 `src-tauri/src/app_dirs/registry.rs` 中 `E2` 的 `stats_mode` 注释改写：删掉「`list_derived` 内部会再枚举一次附件目录（即 `E1` 已付的遍历再付一遍）」，后半句改为「条数由 `derived/` 自身驱动、无结构上界」。`StatsMode::Deferred` 不变（仍无上界）。验收：注释与 `list_derived` 实现一致

### B3 测试

- [ ] B3-1 `crates/assistant-storage/tests/attachment_store.rs`：`purge_derived_orphans_is_idempotent` 改为 `purge_all_derived_removes_every_sidecar`，新增「基附件存在 + 侧车」用例断言侧车被删、基附件保留；幂等断言（第二次全 `skipped`）保留
- [ ] B3-2 两条 `derived_stats_*` 测试改指向 `list_derived`：伴生 `.tmp` 不计入、符号链接跳过、空目录为空态而非降级
- [ ] B3-3 `src-tauri/tests/storage_reclaim.rs`：`execute_removes_derived_orphans_and_index_files` 改为在「附件仍被引用」场景下断言 `E2` 全清；计划 `expected_bytes` 断言改为整目录字节

### B4 文案与文档

- [ ] B4-1 `src/i18n/locales/{zh-CN,en-US}.json`：条目名改「附件抽取缓存 / Attachment extraction cache」，动作 `rebuildCache` 文案改「清空缓存 / Clear cache」。验收：`npm run check` 文案阶段通过，`lexicon.test.ts` 不依赖文案正文
- [ ] B4-2 `docs/ARCHITECTURE.md` 的 `derived/` 注释改「PDF 文本侧车」；[I79](./I79-storage-entry-stats-mode-spec.md) 的 `E2` 失效说明改为「侧车写入 / 清空会改变整目录字节」，不再以「删附件使侧车变孤儿」为由。验收：两处文档无「缩略图」「孤儿」残留表述

## 5 不做

| 编号 | 不做项 | 理由 |
|---|---|---|
| X1 | 不新增 `ClearCache` 动作，不跑 `contract:gen` | 动作沿用 `RebuildCache` 且 `E4` 语义相同；新增枚举值会触发 DTO 与前端映射改动，超出 quicktask 适用条件 |
| X2 | 不做「空目录不可点」的动态资格 | `StorageReclaimReasonDto` 无「空缓存」档，借 `Unknown` 会把「确实为空」说成「判据不可算」，属 DTO 变更 |
| X3 | 不动 `E1` 的孤儿逻辑与 `delete_attachments` 里的侧车删除 | 那两条是引用正确性问题，与「缓存可清」无关 |
| X4 | 不加「仅删超过 N 天」的保留策略 | `ReclaimPolicyDto` 无天数位；加需 DTO 变更，另立 |
| X5 | 不改前端组件（不引入逐文件列表、不新增按钮） | `E2` 语义就是整目录清空，逐条勾选反而制造「部分清空」的模糊态 |

## 6 验收

- `cargo test --test storage_reclaim`（cwd = `src-tauri`）、`cargo test -p assistant-storage`（cwd = `src-tauri`）全绿。
- `npm run check`（格式 / 类型 / 规则 / 吞没 / 文案 / 契约）全绿。
- 手工：带 PDF 附件的会话里点 `E2` 清理 → `derived/` 清空、`attachments/` 下原文件不动 → 再次发送同一 PDF，模型仍能收到抽取文本（惰性重建生效）。
- 手工：目录为空时点清理 → `Done` + `removed = 0`（已知行为，见 X2），不得报错。