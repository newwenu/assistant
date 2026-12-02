# 配置使用方与机制层对齐

> 性质：轻量任务（quicktask）。单议题：让配置的**使用方**与机制层已有语义（`need_write`、单次读盘、读取失败留痕）对齐；不动构建链、不放宽关闭态与双语对齐门禁、无新增第三方依赖；源码落点 3 个目录（`src-tauri/src/cmd`、`src-tauri/src/window`、`src-tauri/src/screenshot`）；内联清单 11 项（10 项改动 + 1 项全量门禁）。
> 状态：已完成（A1、B1、C1 已落地；门禁 `cargo fmt` / `cargo test` / `contract:gen` / `typecheck` / `lint` 全绿）。
> 依据：[doc-naming-spec](../../store/doc-naming-spec.md) §7、[tasklist-writing-spec](../../store/tasklist-writing-spec.md)、[quicktask-conf-group-mechanism-spec](./quicktask-conf-group-mechanism-spec.md)（机制层，已完成）、[I91-config-subdir-spec](./I91-config-subdir-spec.md)（配置子目录，已实施）。

---

## 0 依据与现状事实

### 0.1 边界

| 约束 | 本任务如何守住 |
|---|---|
| 只动使用方，不动机制层 | 不改 `src-tauri/crates/assistant-config/src` 下任何文件 |
| 不改 IPC 契约与前端 | 无新增命令、无 DTO 字段变化，`contract:gen` 只作为门禁重跑 |
| 不改字段名、错误文案、副作用表、加载策略 | 四组 `GROUP` / `FILE_NAME` / `LOAD_POLICY` 与既有错误串原样保留 |
| 不新增第三方依赖、不动构建链 | 只用到既有 `log` 与 `std` |

### 0.2 术语

| 编号 | 术语 | 含义 |
|---|---|---|
| T1 | 使用方 | 读配置（`C::load()` / `load_from`）或写配置（`update_group` / `apply_patch`）的调用点 |
| T2 | `need_write` | `update_group_at` 闭包的第二个返回值；为 `false` 时跳过校验与写回，文件 mtime 不变 |
| T3 | 写放大 | 配置内容未变化仍产生一次 `atomic_write`（临时文件 + `rename`） |
| T4 | 重复读盘 | 同一次事件（一个命令、一个窗口事件、一次解锁）内对同一组配置多次 `load` |
| T5 | 静默降级 | 读取失败后回落兜底值，但不留任何日志 |

### 0.3 现状事实

| 编号 | 事实 | 位置 |
|---|---|---|
| P1 | 机制层已提供 `update_group` / `update_group_at`，闭包返回 `need_write`；为 `false` 时跳过校验与写回 | `src-tauri/crates/assistant-config/src/conf_group.rs` |
| P2 | 已有两处调用点按「值是否变化」给 `need_write`：`apply_orb_artboard_size` 的展开分支、`persist_sync_remote_url` | `src-tauri/src/cmd/orb.rs`、`src-tauri/src/cmd/vault/mod.rs` |
| P3 | 另 4 处位置写回恒 `need_write = true`：`save_orb_position_sync`（含 4 个调用点，其中 3 处是「位置未变」或「已吸回原位」分支）、吸附动画线程尾部、`perform_exit`、巡检线程 | `src-tauri/src/cmd/orb.rs`、`src-tauri/src/cmd/app.rs`、`src-tauri/src/window/placement.rs` |
| P4 | `update_app_conf` 取 `CONF_LOCK` 后调 `apply_app_conf`，丢弃 `apply_patch` 已返回的 `(prev, merged)`；唯一调用点是 `persist_main_geometry` | `src-tauri/src/cmd/config.rs`、`src-tauri/src/window/geometry.rs` |
| P5 | `apply_app_conf` 以 `ConfApplier` 类型注册（`fn(&AppHandle, Value) -> Result<(), String>`），签名被注册表约束 | `src-tauri/src/cmd/mod.rs` |
| P6 | `persist_main_geometry` 返回 `Result<(), String>`（不携带配置）；两个消费点随后各自再 `AppConf::load()`：`CloseRequested` 取 `close_to_tray`、`apply_mode` 取 `main_*` / `mini_*` | `src-tauri/src/window/mode.rs`、`src-tauri/src/window/geometry.rs` |
| P7 | 解锁路径三次读同一组：`ssh_auto_add_on_unlock` 判开关 → `vault_ssh_auto_add_all` 再判同一开关 → `ssh_bridge_from_conf` 取 SSH 配置 | `src-tauri/src/cmd/vault/mod.rs`、`src-tauri/src/cmd/vault/ssh.rs` |
| P8 | `ssh_bridge_from_conf` 有 9 个调用点；`cipher_algo` 有 3 个调用点（均在 `entries.rs` 写条目） | 同上、`src-tauri/src/cmd/vault/entries.rs` |
| P9 | 6 处读取失败静默降级：`cipher_algo`、`get_clipboard_clear_secs`、`ssh_bridge_from_conf`、锁屏监听、`vault_setup` 的同步配置读取、`recover_leftover` | `src-tauri/src/cmd/vault/mod.rs`、`src-tauri/src/screenshot/orb_overlay/mod.rs` |
| P10 | `apply_patch` 闭包恒 `need_write = true`（空补丁也写盘），是既定语义，不在本任务调整 | `src-tauri/crates/assistant-config/src/conf_group.rs` |
| P11 | `tool_setup.rs` 的三个读取点已是「fail-closed + warn」，可作为同仓库的日志先例 | `src-tauri/src/tool_setup.rs` |

---

## 1 判定

| 编号 | 判定 |
|---|---|
| J1 | 使用方只决定「值是否真的变了」，不自行决定「怎么落盘、要不要校验」——后者归机制层 |
| J2 | 同一次事件内同一组配置的读盘次数与「需要看到的状态」一一对应：只判一个字段就读一次，判两个字段也不得读两次 |
| J3 | 读取失败必须可追查：静默降级只允许出现在完全不读配置的分支 |
| J4 | 机制层契约（`ConfApplier` 签名、`apply_patch` 空补丁写盘、`update_group` 返回值形状）不由使用方改动 |
| J5 | 前端契约面不变：无新增命令、无 DTO 变化、无字段改名 |

---

## 2 决策

| 编号 | 决策 | 理由 |
|---|---|---|
| O1 | 4 处位置写回改为「位置与配置一致时给 `need_write = false`」 | 机制层已提供该能力（P1），但使用方一半恒真（P3），同一语义出现两种写法；其中 3 处调用点本身就在「位置未变」分支上，写盘只改 mtime、无内容收益 |
| O2 | `update_app_conf` 改为返回合并后的 `AppConf`；`apply_app_conf` 签名不变（新增内部函数承载「应用 + 副作用 + 返回合并值」） | `apply_patch` 已返回 `(prev, merged)`（P4），丢弃后调用点只能重读，形成「2 读 1 写」并留下 TOCTOU 窗口：写盘用的配置与判 `close_to_tray` 用的配置不是同一份。`ConfApplier` 注册表约束签名（P5），故只能在 `update_app_conf` 这一层加返回值 |
| O3 | `persist_main_geometry` 改为返回 `AppConf`；`apply_mode` 直接用返回值；`CloseRequested` 成功路径用返回值，失败分支保留一次兜底读 | 消掉 P6 的第二次读。失败分支保留读是为了不改今天的行为：写盘失败时仍按磁盘现值判 `close_to_tray`，而不是一律按 `true` |
| O4 | 删掉 `ssh_auto_add_on_unlock` 里与 `vault_ssh_auto_add_all` 重复的开关判断 | 内层判断必须保留（该命令可被前端直调）；外层纯重复（P7）。删除后读取失败从「静默 return」变成内层返回错误并由外层 `warn`，可见性反而提升 |
| O5 | 新增 `ssh_bridge_from(conf: &VaultConf)`，`vault_ssh_auto_add_all` 复用已读配置；`ssh_bridge_from_conf` 保留给其余 8 个无已读配置的调用点 | 一次解锁的 3 次读降到 1 次（P7）；其余调用点没有已读配置可复用（P8），改成 `Result` 会扩大改动面 |
| O6 | 6 处静默降级各补一条 `warn`，返回值与兜底值一律不变 | 同类失败在 `tool_setup.rs` 已有先例（P11），vault 侧无声（P9）；`cipher_algo` 尤其重要——算法与库实际加密方式不一致时库打不开，报错却指向别处。只加日志、不改行为，风险最低 |

---

## 3 改动面

| 文件 | 改动 | 依据 |
|---|---|---|
| `src-tauri/src/cmd/orb.rs` | `save_orb_position_sync` 与吸附动画线程尾部闭包改按值比较 | O1 |
| `src-tauri/src/cmd/app.rs` | `perform_exit` 的悬浮球位置写回改按值比较 | O1 |
| `src-tauri/src/window/placement.rs` | 巡检线程吸附写回改按值比较 | O1 |
| `src-tauri/src/cmd/config.rs` | 拆出内部应用函数；`update_app_conf` 返回 `AppConf`；`apply_app_conf` 签名不动 | O2 |
| `src-tauri/src/window/geometry.rs` | `persist_main_geometry` 返回 `AppConf`；`apply_mode` 用返回值替代二次 `load` | O3 |
| `src-tauri/src/window/mode.rs` | `CloseRequested` 成功路径用返回值判 `close_to_tray`，失败分支保留兜底读 | O3 |
| `src-tauri/src/cmd/vault/mod.rs` | 删外层重复开关判断；新增 `ssh_bridge_from`；6 处中 5 处补 `warn` | O4 / O5 / O6 |
| `src-tauri/src/cmd/vault/ssh.rs` | `vault_ssh_auto_add_all` 复用已读配置 | O5 |
| `src-tauri/src/screenshot/orb_overlay/mod.rs` | `recover_leftover` 补 `warn` | O6 |

不在改动面：`src-tauri/crates/assistant-config/**`、`src-tauri/src/tool_setup.rs`（已是目标形态）、`src-tauri/src/cmd/mod.rs`（注册类型不变）、前端 `src/**`。

---

## 4 不变量

| 编号 | 不变量 | 守点 |
|---|---|---|
| I1 | 写回仍只有一个入口；`need_write` 必须反映「值是否真的变了」，位置类写回不得恒真 | A1 |
| I2 | 同一次事件的**成功路径**内，同一组配置最多读盘一次 | B1 |
| I3 | 读取失败必须留 `warn`；静默降级只允许出现在不读配置的分支 | C1 |
| I4 | `ConfApplier` 签名、`apply_patch` 空补丁写盘、`update_group` 返回值形状不变 | B1、X4 |
| I5 | 不改字段名、错误文案、副作用表、加载策略与前端契约 | 全局 |

---

## 5 清单

### A1 位置写回按值比较（§2 O1）

- [x] `save_orb_position_sync` 与吸附动画线程尾部闭包改按值比较（`src-tauri/src/cmd/orb.rs`）。验收：位置与配置一致时闭包返回 `need_write = false`、文件 mtime 不变；位置变化时照常写回且值正确。
- [x] `perform_exit` 的悬浮球位置写回改按值比较（`src-tauri/src/cmd/app.rs`）。验收：位置未变时退出流程不产生写盘。
- [x] 巡检线程吸附写回改按值比较（`src-tauri/src/window/placement.rs`）。验收：吸附结果与当前坐标一致时不写盘。

### B1 单次读盘（§2 O2–O5）

- [x] `src-tauri/src/cmd/config.rs` 拆出内部应用函数，`update_app_conf` 返回合并后的 `AppConf`，`apply_app_conf` 签名与注册类型不变（§2 O2）。验收：`register_conf_applier::<AppConf>` 编译通过；`update_app_conf` 返回值为写回后的配置。
- [x] `persist_main_geometry` 返回 `AppConf`（`src-tauri/src/window/geometry.rs`，§2 O3）。验收：`src-tauri/src/window/mod.rs` 的重导出与三个调用点编译通过。
- [x] `apply_mode` 用返回值替代二次 `load`（`src-tauri/src/window/geometry.rs`，§2 O3）。验收：该函数内不再出现 `AppConf::load()`。
- [x] `CloseRequested` 成功路径用返回值判 `close_to_tray`，失败分支保留兜底读（`src-tauri/src/window/mode.rs`，§2 O3）。验收：成功路径只读 1 次；`src-tauri/src/window/` 下 `AppConf::load()` 仅出现在该失败分支。
- [x] 删掉 `ssh_auto_add_on_unlock` 与 `vault_ssh_auto_add_all` 重复的开关判断（`src-tauri/src/cmd/vault/mod.rs`，§2 O4）。验收：该文件内不再出现 `vault_ssh_auto_add` 判断；读取失败由内层返回错误并被外层 `warn`。
- [x] 新增 `ssh_bridge_from(conf)` 供 `vault_ssh_auto_add_all` 复用（`src-tauri/src/cmd/vault/mod.rs`、`src-tauri/src/cmd/vault/ssh.rs`，§2 O5）。验收：该命令内 `VaultConf` 只读 1 次；其余 8 个 `ssh_bridge_from_conf` 调用点行为不变。

### C1 降级留痕（§2 O6）｜依赖：B1（与 `ssh_bridge_from_conf` 同文件，顺序在后）

- [x] 6 处读取失败补 `warn`（`src-tauri/src/cmd/vault/mod.rs` 的 `cipher_algo` / `get_clipboard_clear_secs` / `ssh_bridge_from_conf` / 锁屏监听 / `vault_setup` 同步配置读取，`src-tauri/src/screenshot/orb_overlay/mod.rs` 的 `recover_leftover`）。验收：返回值与兜底值不变；读取失败时日志可见组名与原因。

### D1 门禁｜依赖：A1、B1、C1

- [x] `cargo fmt`、`cargo test`（cwd = `src-tauri`）、`npm run contract:gen`、`npm run typecheck`、`npm run lint`。验收：全绿；完成后本文件状态改为「已完成」。

---

## 6 验收口径

分两档：门禁只收可复现判据；不可复现的手工项降为冒烟，不计入完成判定。

### 6.1 门禁（自动化 + 静态判据）

| 场景 | 期望 | 覆盖 |
|---|---|---|
| 位置与配置一致 | 不写盘（mtime 不变）；闭包返回 `need_write = false` | A1 |
| 位置发生变化 | 写回且读回值与窗口一致 | A1 |
| 正常路径读盘 | `window/` 下 `AppConf::load()` 仅存在于 `mode.rs` 的失败分支 | B1 |
| 应用器注册 | `apply_app_conf` 仍可作为 `ConfApplier` 编译通过 | B1 |
| 解锁路径读盘 | `cmd/vault/mod.rs` 内无 `vault_ssh_auto_add` 判断；该命令内 `VaultConf` 读 1 次 | B1 |
| 配置损坏 | 各降级点留 `warn`，兜底值与今天一致 | C1 |
| 既有四组补丁与副作用 | 行为不变（副作用逐项比较、失败只记日志不回滚） | 回归 |

### 6.2 冒烟（手工，一次性，非门禁）

| 场景 | 期望 | 为何不可自动化 |
|---|---|---|
| 退出重开 | 主窗口几何与悬浮球位置均保留 | 需要真实窗口与进程重启；「持久化后能读回」这半程已由机制层的路径注入用例覆盖 |
| 锁屏 | 自动锁库仍生效（`vault_lock_on_screen_lock` 默认 `true`） | 依赖真实锁屏事件 |

---

## 7 不做

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 引入常驻内存的配置缓存 | 与机制层规格 X9 同源：磁盘是运行期唯一权威，加缓存即产生第二个权威，外部手改在重启前不可见 |
| X2 | 新增聚合读命令或改 DTO | 新增 IPC 契约与前端改造，正是「新增需要约定的点」 |
| X3 | 合并 `tool_setup.rs` 的三个读取点 | 审批 / 提问 / 结果保留是三个不同时机，合并即改变「现读即时生效」语义 |
| X4 | 让 `persist_main_geometry` 在几何未变时跳过写盘 | 需改 `apply_patch`「空补丁也写盘」的既定语义（P10），收益不抵 |
| X5 | 把 `VaultConf` 并入 `BootConf` | 特性配置必须留在特性 crate 与其插件生命周期内 |
| X6 | 把 `ssh_bridge_from_conf` 改为返回 `Result` | 9 个调用点、命令返回类型都要改，改动面远大于收益；留痕已由 O6 覆盖 |
| X7 | 把 `CloseRequested` 失败分支的兜底读改为固定 `true` | 会让「写盘失败时点 X 只隐藏」成为错误路径的固定行为，与今天按磁盘现值判 `close_to_tray` 不一致；该读是 I2「成功路径最多读一次」的唯一例外，静态判据已限定它只能出现在此处 |

---

## 8 未决

| 编号 | 问题 |
|---|---|
| OQ1 | A1 落地后，「窗口位置写回」是否抽成一个私有 helper（当前散在 4 个文件、5 处） |
| OQ2 | `ssh_auto_add_on_unlock` 与 `vault_ssh_auto_add_all` 是否最终合并为一个入口（当前保留两层是因为命令可被前端直调） |
| OQ3 | 是否给「应用补丁并返回合并值」加一个通用形状，供 `orb` / `mascot` 组未来出现同类调用点时复用 |