# I80 — 保险库审计源与锁库期事件投递规格

| 项 | 值 |
|---|---|
| 状态 | 已实施（R1–R4 全部落地；OQ1–OQ4 已决、OQ5 未决但不阻塞实施） |
| 日期 | 2026-11-27 |
| 类型 | 设计规格（源裁决、投递模型、不变量、删除清单、验收） |
| 依据 | [CODE-REVIEW-PRINCIPLE](../../principle/CODE-REVIEW-PRINCIPLE.md) D2（契约单一来源）、D3（失败可分类）、D4（职责边界）、D8（状态与资源生命周期）、D11（安全与隐私）；[CODE-SPLIT-PRINCIPLE](../../principle/CODE-SPLIT-PRINCIPLE.md)（模块职责）；[doc-naming-spec](../../store/doc-naming-spec.md)（本文文件名） |
| 关联 | [I79 存储条目异步统计规格](../ui/I79-storage-entry-stats-mode-spec.md)（同一存储分区体系，本文删除 `E11` 后不得破坏其账本口径）；I61 存储管理器规格（已归档）：沿用「所有者 / 观测者 / 回收者」三分，本文删去一个分区而不新增；I67 存储余量对账规格（已归档）：删除 `E11` 后账本恒等式不受影响 |
| 影响范围 | 后端：`src-tauri/crates/assistant-vault/src/audit/{mod.rs, jsonl.rs（删除）}`、`src-tauri/crates/assistant-vault/src/security_db/{mod.rs, state.rs, biometric_ops.rs}`、`src-tauri/crates/assistant-vault/src/{lifecycle.rs, storage_section.rs}`、`src-tauri/src/cmd/vault/{lifecycle.rs, recovery.rs, mod.rs}`、`src-tauri/crates/assistant-vault/tests/{audit.rs, session_lock.rs, biometric.rs}`；前端：`src/settings/pages/storage/{lexicon.ts, __tests__/lexicon.test.ts}`、`src/vault/core/audit/parseDetail.ts` 与其测试 `src/vault/core/__tests__/parseDetail.test.ts`、`src/vault/settings/security/SecurityLogTab.tsx`、`src/i18n/locales/{zh-CN.json, en-US.json}`（删一条分区文案 + 删补录徽标文案 + 加「标签 · 计数」文案）。**无新增 crate、无新增第三方依赖、无 DTO 变更、无需 `npm run contract:gen`** |
| 一句话 | 审计只有**一个源**（`security_audit_log`，与业务同事务、静态加密）；锁库期事件不再落盘成第二份明文记录，改为**进程内有界 pending**，在下一个「连接可用点」以认证行写入；`security/audit` 目录与整个 JSONL 子系统**删除**。 |

**文档性质**：设计规格。本文只定判据、契约与不变量，不记进度。实施顺序见 §8，验收见 §9。

**编号约定**：`P1–P6` 问题、`D1–D9` 判定、`INV1–INV9` 不变量、`B1–B5` 诚实边界、`X1–X7` 拒绝方案、`R1–R4` 实施批次、`V1–V15` 验收判据、`OQ1–OQ5` 开放问题。跨文档引用带文档前缀，裸写 `§` 一律指本文。本文中的「必须 / 禁止」为可验收约束，「应当」为默认做法。

---

## 1 事实基线

以下每条都可直接在代码上核对，是本文全部判断的前提。

| # | 事实 | 位置 |
|---|---|---|
| F1 | 权威写入唯一入口是 `audit::log(conn, event, detail)` → `log_dual(Some(conn), None, …)` → `write_db_at`，单条 `INSERT INTO security_audit_log` | `assistant-vault/src/audit/mod.rs`（`log` / `write_db_at`） |
| F2 | 存在第二通道 `AuditJsonlWriter`：按日一个 `audit-{yyyyMMdd}.jsonl`，单文件上限 8 MiB，行结构固定 `{at, event, detail}` | `assistant-vault/src/audit/jsonl.rs` |
| F3 | 「双写」（同一次调用同时写库与文件）共 11 处 / 10 个事件：`vault_unlock`、`vault_lock`、`anchor_rollback_rejected`、`dek_rotated`、`master_password_change`、`local_db_rebuilt`、`recovery_key_exported`、`biometric_unlocked`、`biometric_enrolled`、`biometric_revoked`（2 条路径）。其中 `audit_dual` 在连接缺失时退化为只写文件，故 `biometric_revoked` 在重置路径下实际只写文件 | `assistant-vault/src/security_db/{state.rs, rekey.rs, biometric_ops.rs}`、`assistant-vault/src/lifecycle.rs`（`log_dual` / `audit_dual`） |
| F4 | 只写文件的调用点共 19 处 / 6 个事件：`vault_unlock_failed`（3 条路径：命令解锁、原生解锁对话框、本地库重建失败）、`vault_unsupported_version`（1）、`recovery_export_used`（1）、`ssh_key_removed` 锁库批量（1 处循环内逐条）、`vault_repository_reset`（1）、`biometric_failed`（12 处调用、8 个封闭原因） | `src/cmd/vault/{lifecycle.rs, recovery.rs, mod.rs}`、`assistant-vault/src/lifecycle.rs`、`assistant-vault/src/security_db/biometric_ops.rs`（`audit_failure_jsonl`） |
| F5 | 解锁成功后执行 `backfill_jsonl_audit`：读游标 `JSONL_SYNC_KEY` → 全量/增量读文件 → 按白名单 `BACKFILL_EVENTS`（8 个事件名）过滤 → 查「同事件同毫秒是否已有非 `jsonl-` 原生行」→ 无则插入 `id = jsonl-{at}-{event}-{文件名}:{行号}` | `assistant-vault/src/security_db/state.rs` |
| F6 | 文件行 `detail` 与库行 `detail` 同源同值，都经过 `sanitized_entry_id` / `sanitized_fingerprint` 等收敛；**不含条目内容、不含密文、不含指纹原值** | `assistant-vault/src/audit/mod.rs`（`sanitized_*` / `parse_detail`） |
| F7 | `security_audit_log` 只有 `INSERT`，全仓**没有**任何按时间删除；`audit_retention_days` 只用于删**文件**，从不作用于表行 | `assistant-vault/src/security_db/state.rs`、`audit/jsonl.rs`（`prune_before`） |
| F8 | 存储分区 `E11` = `security/audit`，`action = SweepExpired`、`eligibility = OwnerManaged`、`policy = Config { retention_days }` | `assistant-vault/src/storage_section.rs` |
| F9 | 库重建（`rebuild_local_db`）先 `std::fs::copy` 备份当前库文件，再删库重建，只重建条目索引；**活动库内的审计历史随之清空**，旧库留在 `security/backups/`（`MAX_BACKUPS` 份） | `assistant-vault/src/security_db/rekey.rs`、`state.rs` |
| F10 | 仓库重置删除 `security/audit` 整个目录，但 `security/backups/` **不在**删除目标里 | `src/cmd/vault/lifecycle.rs`（`targets`）、`assistant-vault/src/lifecycle.rs`（`reset_repository`） |
| F11 | 审计查询（`queryAuditLog` → 前端安全日志页）**只查** `security_audit_log`；文件里的行除了补录之外没有任何读者 | `src/vault/core/slices/vaultAuditSlice.ts`、`assistant-vault/src/audit/mod.rs` |
| F12 | 应用明文日志已存在且有界：`tauri_plugin_log` Info 级、单文件 10 MiB、`KeepSome(3)`，最多 40 MiB，随包轮转 | `src-tauri/src/plugins.rs` |
| F13 | 同仓库已有「审计表按保留期清理」的模板：`db::cleanup_expired_audit(conn, days, now)`——`days == 0` 直接返回 0；否则 `DELETE FROM permission_audit WHERE at_millis < now - days * 86_400_000`；`now` 由调用方注入，启动期跑一次 | `assistant-storage/src/db.rs`、`src-tauri/src/boot/build/maintenance.rs` |
| F14 | 前端审计 `detail` 解析与后端 `parse_detail` 逐条对齐；当前 `{非 UUID}:{数字}` 两段形态一律解析为 `entryCount`，展示为「条目 未知条目 · 计数 N」 | `src/vault/core/audit/parseDetail.ts`、`src/vault/settings/security/SecurityLogTab.tsx` |
| F15 | 前端还有「补录」徽标：`id` 以 `jsonl-` 开头即渲染 `backfill_badge` + `backfill_hint`；迁移删掉 `jsonl-` 行后该分支恒为假 | `src/vault/settings/security/SecurityLogTab.tsx`、i18n 两份 locale |

---

## 2 问题

| # | 问题 | 由哪条事实成立 |
|---|---|---|
| P1 | **双源同形**：同一事件既有权威行又有明文行，补录把明文行插入权威表后，除 `id` 前缀外与原生行**无法区分** | F2、F5 |
| P2 | **层级倒挂**：库不可用期间明文文件是唯一记录，且它会被升级进权威表——明文因此获得了权威地位 | F3、F5 |
| P3 | **无界**：表只增不减（`audit_retention_days` 管不到表行）；文件按日累积，总量只由「保留期天数 × 每日写入量」决定，与库大小无关但**没有绝对上限** | F2、F7 |
| P4 | **机制冗余**：游标、白名单、去重键、自回响防护、原生行存在性查询，全部只为「两源合并」存在；没有第二源，这些机制全部不需要 | F5 |
| P5 | **失效路径**：补录只在解锁成功时发生。解锁长期失败 → 明文记录永远进不了库，也永远不被展示（查询只读库） | F5、F11 |
| P6 | **无主**：`security/audit` 目录由 `AuditJsonlWriter` 写、由 `E11` 上报、由 `audit_retention_days` 控保留期，三者没有一个对象对「总量」负责 | F2、F7、F8 |

结论：这不是「上限没调好」的问题，而是**第二源本身不该存在**。任何在上限、保留期、加密、认证上的加码，都是在给一个不该存在的通道加装备。

---

## 3 判定

| # | 判定 | 理由 |
|---|---|---|
| D1 | 审计源**唯一**为 `security_audit_log`。不存在第二源，也不存在「待投递队列」这类需要合并的中间态 | §1 F1/F11；P1/P2/P4 的根因是「有两个可查的源」，取消其一即根除 |
| D2 | 锁库期事件**不落盘**为独立文件，改为**进程内有界 pending**，在下一个「连接可用点」（解锁成功 / 初始化成功）以认证行写入 | F3/F4/F10；这些事件本来就需要 `db_key` 才能进权威表，而密钥在解锁时才可用——把它当成「等到有钥匙再记账」，而不是「先记在纸上」 |
| D3 | 可无限重复的锁库期事件（`vault_unlock_failed`、`biometric_failed`）按**原因聚合计数**，一次解锁只写一行；detail 形态为 `{label}:{n}`（`wrong_password:{n}` / `{reason}:{n}`） | 这两类是唯一会线性增长的来源；计数把它变成 O(1)。该形态与既有 `{uuid}:{n}`（`entryCount`）**不同**，前端必须新增「标签 · 计数」分支，不得复用 `entry_count`（F14） |
| D4 | 不可聚合的一次性锁库期事件（`vault_repository_reset`、`recovery_export_used`、`vault_unsupported_version`、锁库批量 `ssh_key_removed`）保留事件语义按条 pending；每类硬上限 16 条，溢出时丢最旧并记丢弃数 | 语义不可合并（每条的 detail 不同），但总量必须仍是常量 |
| D5 | 每个锁库期事件在**发生时刻**必写一条 `warn!` 明文日志（应用日志），作为进程外留痕。应用日志**不是**审计源，不提供查询、不参与任何决策 | F12；进程退出会丢 pending（B1），`warn!` 是这条路径唯一可留的证据，且它落在已存在、已有界、已有主的文件里 |
| D6 | `security/audit` 目录与整个 JSONL 子系统**删除**；`E11` 分区随之删除；**不新增任何分区** | F8；分区描述的是一个不再存在的目录，留着它就是给用户看一个空目录 |
| D7 | `security_audit_log` 增加**保留期清扫**（解锁时执行，属 owner 内部维护，不是分区动作）：`retention_days == 0` 不删；否则 `DELETE FROM security_audit_log WHERE timestamp < now - retention_days * 86_400_000`，**不引入「策略生效时刻」下界**；`E7` 的资格与动作不变 | F7/F13；表行无界是独立于 P1 的真实缺陷，必须单独修。既有 `audit_effective_since` 每次启动都被重盖章为当前时刻，若拿它当下界，清扫永远空转（X7） |
| D8 | 升级迁移**一次性**且**不可逆**：删除 `security/audit` 目录；删除 `id LIKE 'jsonl-%'` 的历史洗白行（这些行从审计页永久消失，需要保留须在升级前导出，B2） | F5；洗白行是不认证的历史产物，留着就破坏 D1/INV2 |
| D9 | 禁止：把 pending 写成磁盘文件；把明文行回填进权威表；给 pending 行任何「可信 / 已验证」的外观或字段 | P2；层级只允许一档 |

---

## 4 设计

### 4.1 单一源

```
业务动作 ──► audit::log(conn, event, detail) ──► INSERT security_audit_log（与业务同事务）
                                                        │
查询 ◄──────────────── queryAuditLog ◄───────────────────┘
```

- 除 `security_audit_log` 外，**没有任何可查询的审计记录**（INV1）。
- 库内每一行都由持有 `db_key` 的连接写入，因此**天然认证**；不存在「由明文文件升级而来」的行（INV2）。
- 审计写入失败只 `warn`，不传播为业务错误——沿用现有 `log()` 返回 `()` 的类型约束（INV6）。

### 4.2 锁库期事件：等钥匙，而不是记纸上

锁库期不存在 `security.db` 连接，也不存在可用的 `db_key`。因此这些事件无法在发生时刻进入权威表。处置分三层：

| 层 | 触发时机 | 内容 | 有界性 |
|---|---|---|---|
| L1 权威行 | 连接可用时立即写 | 除下面两类之外的全部事件 | 受 D7 保留期约束 |
| L2 pending | 事件发生时刻进内存；下一个连接可用点 flush | 锁库期事件 | 常量上限（§4.3） |
| L3 明文留痕 | 事件发生时刻 `warn!` | 同 L2 的事件名 + 收敛后的 detail | 应用日志自带 40 MiB 上限（F12） |

flush 点只有两个：

1. **解锁成功**之后（此时已有 `conn` 与 `db_key`）；
2. **初始化成功**之后（用于重置场景：重置删掉了旧库，新库刚建好，`vault_repository_reset` 正好落在新库里）。

flush 语义：

- 每条 pending 行携带**事件发生时刻**的时间戳（不是 flush 时刻），保证「什么时候发生的」是真的。
- 全部 pending 行在**单个事务**内写入（`conn.transaction()`）：提交成功后才清空 pending；任一条失败则整体回滚、pending 原样保留、下次再试。因此不存在「部分行已落库、pending 未清空」这种必然重复的窗口。
- 无去重键：事务化后同一批 pending 不会重复落库；同一事件若在两次不同的 pending 周期各发生一次，那就是两次真实发生、应当有两条行。

### 4.3 pending 结构（全部上限都是编译期常量）

| 字段 | 类型 | 上限 | detail 形态 |
|---|---|---|---|
| `unlock_failures` | 计数 | 1 行 | `wrong_password:{n}`（**不是** `EntryCount`：首段是标签而非 UUID，需前端「标签 · 计数」分支） |
| `biometric_failures` | 按原因计数，封闭词表 8 项：`payload_len` / `stale_payload` / `probe_failed` / `delete_failed` / `sig_hash_missing` / `sig_changed` / `decrypt_failed` / `wrapping_key_len` | ≤ 8 键 → ≤ 8 行 | `{reason}:{n}`（同上，标签 · 计数分支） |
| `ssh_removed` | 指纹列表（`sanitized_fingerprint` 收敛后） | ≤ 16 条 → ≤ 16 行 + 至多 1 条丢弃行 | `SHA256:{digest}`（复用 `sanitized_fingerprint`） |
| `one_shot` | 事件 + detail | ≤ 16 条 → ≤ 16 行 + 至多 1 条丢弃行 | 事件原 detail |
| 丢弃计数 | 每类 1 个，**只有 `ssh_removed` / `one_shot` 两类**（聚合两类永不溢出） | 2 行 | `dropped:{n}`，仅 `n > 0` 时写出 |

- 总量上限 = 1（unlock）+ 8（biometric）+ (16+1)（ssh）+ (16+1)（one_shot）= **43 行**，**与保险库大小、条目数、使用时长无关**。两行丢弃计数已计入上限。
- 溢出策略：**丢最旧、记丢弃数**；丢弃数在 flush 时以 `dropped:{n}` 行显式写出（禁止静默丢弃）。
- 内存占用上界约数 KB，不落盘、不需要密钥、不需要所有者、不产生任何需要回收的产物。

### 4.4 事件账本（30 个变体全覆盖）

| 分类 | 事件 | 写入时机 |
|---|---|---|
| 权威行（即时） | `vault_unlock`、`vault_lock`、`vault_reveal`、`vault_reveal_rate_limited`、`vault_entry_created`、`vault_entry_updated`、`vault_entry_deleted`、`vault_entry_restored`、`vault_entry_purged`、`vault_copy_password`、`vault_copy_field`、`hibp_audit`、`hibp_leak_found`、`master_password_change`、`recovery_key_exported`、`dek_rotated`、`local_db_rebuilt`、`anchor_rollback_rejected`、`biometric_enrolled`、`biometric_unlocked`、`biometric_revoked`、`ssh_key_loaded`、`ssh_key_removed`（单条路径）、`vault_entries_exported`、`vault_entries_imported` | 连接可用时立即写（25 个） |
| pending（聚合） | `vault_unlock_failed`、`biometric_failed` | 计数 → 下一个连接可用点 flush；`biometric_failed` 无论当时是否已解锁都进 pending（2 个） |
| pending（按条） | `vault_repository_reset`、`recovery_export_used`、`vault_unsupported_version`、`ssh_key_removed`（锁库批量路径） | 进内存 → 下一个连接可用点 flush（1 个事件、2 条路径） |
| 仅明文可留 | `vault_unsupported_version`（版本拒绝时库永远打不开，可能永远等不到 flush） | `warn!` + 内存（与上表同一条，不重复计数） |

`vault_unsupported_version` 与 `recovery_export_used` 的差别：前者可能永远等不到连接（用户不重置就永远打不开），后者一定会等到下一次解锁或初始化。两者都写 pending，前者额外只靠 L3 兜底。

`detail` 形态对前端的连带要求：`wrong_password:{n}` 与 `{reason}:{n}` 的首段是**标签**、第二段是计数，与既有 `{uuid}:{n}`（`entryCount`，展示为「条目 … · 计数 N」）在解析上冲突（F14）。前后端必须同步新增 `labelCount` 分类：`segments.len() == 2 && 第二段为数字 && 首段非 UUID` → 「标签 · 计数 N」。不得把 `wrong_password` 塞进 `DETAIL_CLOSED_TAGS`（那会走 `taggedEntry`，仍会显示「未知条目」）。

### 4.5 持久性由谁负责

| 需求 | 承担者 | 说明 |
|---|---|---|
| 活动库内审计历史 | SQLCipher 库文件 | 与业务同事务，静态加密 |
| 升级前由明文补录进库的历史行 | **不保留** | 迁移一次性删除 `id LIKE 'jsonl-%'`（D8、B2）；需要保留须在升级前导出 |
| 重建 / 换库后的历史 | `security/backups/` 加密副本 | F9：重建前先 `std::fs::copy`，保留 `MAX_BACKUPS` 份 |
| 重置后的历史 | 同上（`security/backups` 不在重置目标内，F10） | 这是既有行为，本文不改，只声明（B3） |
| 锁库期事件 | pending → 权威行；进程外靠 `warn!` | B1 |

明文**不承担**任何持久性职责。这正是删掉 JSONL 后「审计历史会不会丢」的答案：丢的部分只有锁库期事件，而它本来在明文里也只是「等着被升级」的临时状态。

### 4.6 保留期清扫（D7）

- 触发点：解锁成功后，与 flush 同一段维护流程（`sweep_audit_retention(conn, now_millis)`）。
- 判据（与 F13 的 `cleanup_expired_audit` 同形，`timestamp` 单位为毫秒）：
  - `retention_days == 0` → 直接返回 0，不删任何行；
  - 否则 `DELETE FROM security_audit_log WHERE timestamp < now_millis - retention_days * 86_400_000`；边界行（`timestamp == cutoff`）保留。
- **禁止**用「策略生效时刻」当下界：现有 `audit_effective_since` 在 `SecurityDbState::new` 与每次 `set_audit_retention_days` 时都被重盖章为当前时刻，而后者每次启动都会调用；拿它当下界会让所有历史行都「早于生效时刻」而被保护，清扫永远空转（X7）。该字段随 `E11` 一并删除。
- `now_millis` 由调用方注入而非内部取时钟，便于单测确定性验证边界。
- 失败只 `warn`，不阻断解锁；删除行数 `> 0` 时记一条 `info`。
- 归属：这是**表 owner 的内部维护**，不注册为分区动作；`E7` 仍是 `NotEligible`（用户不能删库文件）。用户的手动控制面是「设置里的保留期天数」（默认 90 天）——改完下次解锁即生效。

### 4.7 分区变更（D6）

| 分区 | 现状 | 变更 |
|---|---|---|
| `E7` `security/security.db` | `NotEligible` / `None` | 不变（仅新增内部保留期清扫，资格与动作不变） |
| `E8` `security/backups` | `PruneToLimit` / `Eligible` | 不变 |
| `E11` `security/audit` | `SweepExpired` / `OwnerManaged` | **删除该条目**：目录不再存在 |
| 其余 | — | 不变 |

删除 `E11` 后存储页少一行，该分区的字节数随目录消失而减少——这是正确结果，不是账本破坏：附件账本恒等式 `total = once + shared + orphan` 只对附件条目求和（`src-tauri/src/cmd/storage/ledger.rs`），与分区行无关。前端需同步删掉 `security/audit` 的文案键与测试列表项（§7）。

---

## 5 不变量

| # | 不变量 | 可验收形式 |
|---|---|---|
| INV1 | 唯一源：`queryAuditLog` 只读 `security_audit_log`；不存在第二个可查询记录面 | 全仓不存在除该表之外的审计读者 |
| INV2 | 认证：进入该表的每一行都由持有 `db_key` 的连接写入；不存在由明文升级而来的行 | 无 `jsonl-` 前缀 id；无「读文件 → INSERT」路径 |
| INV3 | 有界：pending ≤ 常量行数；表行 ≤ 保留期窗口；**磁盘审计产物 = 0 字节** | 无 `security/audit` 目录；无审计专用文件 |
| INV4 | 无密钥：不为审计引入第二把密钥，不新增 keyring 条目 | 无 AEAD、无设备密钥、无 keyring 写入 |
| INV5 | 事件时刻留痕：每个锁库期事件在发生点必有一条 `warn!`，与 pending/flush 是否成功无关 | 日志中可见事件名与收敛后 detail |
| INV6 | 失败不阻断：审计失败只 `warn`，绝不传播为业务错误 | 写入函数返回 `()` |
| INV7 | 从属：pending 行与明文日志行**永不**被展示为审计记录、**永不**参与任何决策 | 查询面与决策面都不读它们 |
| INV8 | 保留期只删窗口外：`retention_days == 0` 不删；`retention_days = N` 只删 `timestamp < now - N * 86_400_000` 的行，边界行（`== cutoff`）保留；**不引入**「策略生效时刻」下界 | 单测锁定（注入 `now_millis`） |
| INV9 | 分区不变：除 `E11` 被删除外，其余分区的资格 / 策略 / 动作与本文前一致 | 存储页快照对比 |

---

## 6 诚实边界

| # | 边界 | 后果 | 为何接受 |
|---|---|---|---|
| B1 | 进程在锁库态退出，pending 丢失 | 该次锁库期事件不会出现在审计页，只剩应用日志里的一行 | 唯一替代方案是落盘（P1/P2/P3 的全部代价）；用户已明确「明文价值较低」 |
| B2 | 升级迁移一次性删除 `id LIKE 'jsonl-%'` 的历史补录行，**不可恢复** | 这些历史从审计页永久消失 | 它们是不认证的历史产物（INV2），留着就把明文血统带进权威表；需要保留须在升级前导出（D8） |
| B3 | 仓库重置不清 `security/backups` | 重置后旧审计历史仍在加密备份里 | 既有行为（F10），本文不改；如要清，属独立的「重置彻底性」议题 |
| B4 | 本地库重建后活动库审计历史清空 | 重建前的历史只能从加密备份查 | 既有行为（F9）；重建只重建条目索引，本就不带审计 |
| B5 | 应用日志是明文，同账户进程可读 | 事件名 + 收敛后的 detail 可被同账户读取 | F6：detail 已收敛，不含条目内容 / 密文 / 指纹原值；且该级别的元数据在明文日志里本来就存在（F12） |

以上五条必须在文档与代码注释中显式声明，禁止用「已解决」措辞掩盖。

---

## 7 删除清单与改动点

### 7.1 删除（R1）

| 对象 | 位置 |
|---|---|
| `AuditJsonlWriter`、`JsonlRecord`、`PruneReport`、`log_dual`、`read_since`、`append` / `append_at`、`prune_before`、`is_audit_file`、`file_date`、`MAX_FILE_BYTES`、`FAILURE_WARN_EVERY`；`audit/mod.rs` 的 `pub mod jsonl` 与 `pub use jsonl::*` | `assistant-vault/src/audit/jsonl.rs`（整文件） |
| `audit_jsonl`、`audit_writer`、`audit_dual`、`audit_dir()`、`backfill_jsonl_audit`、`try_backfill_jsonl_audit`、`JSONL_SYNC_KEY`、`BACKFILL_EVENTS`、`J_CHANNEL_EVENTS`、`audit_effective_since` 字段 | `assistant-vault/src/security_db/{state.rs, mod.rs}` |
| `KEY_AUDIT` 分区条目、`audit_policy()`、`audit_stats()`、`policy()` 中的 `KEY_AUDIT` 分支、审计目录统计分支 | `assistant-vault/src/storage_section.rs` |
| `security/audit` 前端文案键与测试列表项 | `src/settings/pages/storage/lexicon.ts`、`__tests__/lexicon.test.ts`、i18n 两份 locale |
| 「补录」徽标：`BACKFILL_PREFIX`、`isBackfilled`、`backfill_badge` / `backfill_hint` 文案键（F15） | `src/vault/settings/security/SecurityLogTab.tsx`、i18n 两份 locale |
| 依赖上述 API 的测试 | `assistant-vault/tests/{audit.rs, session_lock.rs, biometric.rs}`（改为读表断言） |

### 7.2 新增 / 修改（R2 / R3）

| 对象 | 改动 |
|---|---|
| `PendingAudit`（结构 + 上限常量 + 溢出丢最旧 + `dropped:{n}`） | `security_db/state.rs` 新增，`Arc` 共享，随 `SecurityDbState` 生命周期 |
| `record_locked_event(event, detail)` | 统一入口：进 pending + `warn!`；替换全部 `audit_jsonl` 调用点 |
| `flush_pending_audit(conn, now_millis)` | 解锁成功后、`initialize` 成功后各调一次；**单事务**写入，提交成功才 `drain()` |
| `sweep_audit_retention(conn, now_millis)` | 解锁成功后执行（§4.6） |
| `migrate_legacy_audit(state, conn)` | 一次性：删 `security/audit` 目录 + `DELETE … WHERE id LIKE 'jsonl-%'` |
| `log()` 实现 | `log_dual(Some(conn), None, …)` → 直接 `write_db_at(conn, event, detail, now_millis())` |
| `export_recovery_key` | 去掉 `audit_writer()` 与双写，只写库（`recovery_key_exported` 归 L1） |
| `reset_repository` | `audit_jsonl(VaultRepositoryReset, None)` → `record_locked_event(…)` |
| `ssh_remove_all_on_lock` | 同上，逐条 `record_locked_event(SshKeyRemoved, …)` |
| `biometric_ops.rs` 的 `audit_failure_jsonl`（12 处调用 / 8 原因） | 改为 `record_locked_event(BiometricFailed, "{reason}")`；聚合键为原因，detail 为 `{reason}:{n}` |
| `biometric_revoked` 的无连接分支（重置路径） | `audit_dual` 在 `conn == None` 时的降级路径改走 `record_locked_event` |
| `cmd/vault/lifecycle.rs` 的解锁失败 / 版本拒绝 / 重建失败、`recovery.rs` 的恢复导出 | 同上（共 19 处纯文件点） |
| `cmd/vault/lifecycle.rs` 的 `targets` | 保留 `security/audit` 一项**仅用于清掉升级前的遗留目录**，加注释说明它不再是活目录 |
| `parseDetail.ts` | 新增 `labelCount` 分类（F14）；`DETAIL_CLOSED_TAGS` 与 `entryCount` 判定顺序需保证 UUID 优先 |
| `SecurityLogTab.tsx` | 新增 `labelCount` 渲染分支；删除 `isBackfilled` 徽标分支（F15） |

---

## 8 实施批次

| 批次 | 内容 | 完成判据 |
|---|---|---|
| R1 删 | 按 §7.1 删除 JSONL 子系统、`E11`、前端文案与测试 | 全仓无 `jsonl` / `audit_writer` / `KEY_AUDIT` 引用；编译通过 |
| R2 增 | `PendingAudit` + `record_locked_event` + `flush_pending_audit` + `sweep_audit_retention` + 迁移 | 单测覆盖上限、溢出、flush 失败保留、保留期边界 |
| R3 改 | §7.2 的调用点改造 | 30 个事件变体各自命中 §4.4 的对应层 |
| R4 验 | `cargo test`（`assistant-vault` 与 `src-tauri`）、`npm run lint`、前端 `lexicon` 与 `parseDetail` 测试 | §9 全部通过 |

执行约束：R1 与 R2 必须在同一提交内完成（中间态既无文件又无 pending，会静默丢锁库期事件）。

---

## 9 验收

| # | 判据 |
|---|---|
| V1 | 保险库锁定状态下反复输错密码 N 次，解锁后审计页出现**一条** `vault_unlock_failed`，detail 为 `wrong_password:N` |
| V2 | 同一场景下 `security/audit` 目录不存在，磁盘无任何审计产物（INV3） |
| V3 | 锁库后 SSH 批量移除 3 个密钥 → 下次解锁出现 3 条 `ssh_key_removed` 认证行，且时间戳为移除时刻而非解锁时刻 |
| V4 | 仓库重置后重新初始化 → 新库内出现 `vault_repository_reset` 认证行 |
| V5 | 版本拒绝（打不开库）→ 应用日志出现 `warn!` 行；不产生文件；若随后重置并初始化，该事件作为认证行出现在新库 |
| V6 | pending 溢出（构造 20 条同类）→ 落库 16 条 + 1 条 `dropped:4` |
| V7 | flush 中途失败（注入）→ 整批事务回滚，pending 不清空，下次解锁重写；表内**不出现半批行** |
| V8 | `retention_days = 0` → 清扫不删任何行；`retention_days = 1` 且存在 2 天前的行 → 该行被删，窗口内行保留（INV8） |
| V9 | `vault_unlock_failed` 的 `wrong_password:N` 与 `biometric_failed` 的 `{reason}:N` 在前端显示为「标签 · 计数 N」，不出现「未知条目」；UUID 形态仍走条目分支（F14） |
| V10 | 全仓 grep：无 `jsonl-` 行插入路径；迁移后旧库中 `id LIKE 'jsonl-%'` 为 0 |
| V11 | 存储页不再出现「安全审计日志」条目，其余分区条目、资格、策略、动作与变更前逐项一致（INV9） |
| V12 | `queryAuditLog` 的返回集合与表内容逐行一致（INV1），无第二个数据面 |
| V13 | 审计写入失败（只读连接注入）时业务动作仍成功返回，只出现 `warn`（INV6） |
| V14 | 前端 `lexicon` 测试与 i18n 键集合一致，无悬挂键 |
| V15 | 迁移幂等：在已含 `jsonl-` 行的旧库上执行两次，第二次无副作用（行数不变、无报错、`security/audit` 目录不被重建） |

---

## 10 拒绝方案

| # | 方案 | 拒绝理由 |
|---|---|---|
| X1 | 保留 JSONL，加字节上限 + 手动回收 + 保留 AEAD 认证 | 上限与回收只是让第二源**更体面**；P1/P2/P4 一个都没解决，还多引入一把设备密钥与其所有者（INV4） |
| X2 | 保留 JSONL 但**不再补录** | 文件失去唯一读者，成为纯写不读的盲区；锁库期事件永远不会出现在审计页（P5 变成永久） |
| X3 | 把锁库期事件直接写进 `security_audit_log`（绕过密钥） | 需要第二把可无密码使用的密钥，等于给权威表开一个无认证写入通道，层级彻底倒挂 |
| X4 | 用 SQLite 侧车表（明文库）暂存 pending | 等于换了个扩展名的 JSONL，同样是无主第二源；且引入明文库文件与其生命周期 |
| X5 | 引入 `seq` / `gap` / `trust` 字段做连续性校验 | 只有「永久并行双源」才需要证明连续性；单源模型下缺行只可能来自 B1，用连续性机制治 B1 是过度设计 |
| X6 | 新增 `E17` 分区专管 pending 文件 | 违反「不新增分区」；且分区描述的是磁盘产物，而本设计磁盘产物为零 |
| X7 | 保留期清扫沿用「策略生效时刻」（`audit_effective_since`）作为下界 | 该值在每次 `SecurityDbState::new` 与每次 `set_audit_retention_days`（启动必调）都被重盖章为当前时刻，所有历史行都「早于生效时刻」而被保护，清扫永远空转；要让它有意义就得持久化生效时刻，等于为一个已失效的语义新增表字段 |

---

## 11 开放问题

| # | 问题 | 结论 |
|---|---|---|
| OQ1 | 锁库期事件是否值得为「进程退出不丢」付落盘代价？ | **已决：不值得**。用户已判定明文价值低；落盘即回到 P1–P4 |
| OQ2 | `recovery_key_exported` 是否需要跨重置保留？ | **已决：不额外保留**。它是 L1 认证行；重置后旧历史在加密备份里（B3） |
| OQ3 | 保留期清扫是否需要用户可见的「立即清理」按钮？ | **已决：不需要**。保留期天数即手动控制面，改完下次解锁生效；再加按钮就要加一个只作用于表的分区动作 |
| OQ4 | pending 是否需要暴露行数给前端？ | **已决：不暴露**。flush 后即为可查认证行；暴露内存计数要加契约字段，收益为零 |
| OQ5 | 聚合计数里的标签（`wrong_password` / `payload_len` 等）是否要在审计页本地化？ | **未决，不阻塞实施**。当前按原样显示标签（`labelCount` 分支只负责排版）；若要翻译，需在 `parseDetail` 结果上再做一层词表映射，且后端 `detail` 仍是英文标签（wire 不承载展示文案） |