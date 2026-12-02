# 配置组机制补强

> 性质：轻量任务（quicktask）。单议题：`assistant-config` 配置组的机制层把「锁纪律、总量上界、损坏留证、迁移判据、命令专用键、校验时机」由调用点约定收进机制层；不动构建链、不放宽关闭态与双语对齐门禁、无新增第三方依赖；源码落点 3 个目录（`crates/assistant-config/src`、`src/cmd`、`src/window`）；内联清单 14 项（13 项改动 + 1 项全量门禁；§8.2 的 2 项冒烟不在清单内、不计入完成判定）。
> 状态：已完成（O1–O6 已落地；门禁 `cargo fmt` / `cargo test` / `contract:gen` / `typecheck` / `lint` 全绿）。
> 依据：[doc-naming-spec](../../store/doc-naming-spec.md) §7、[tasklist-writing-spec](../../store/tasklist-writing-spec.md)、[I91-config-subdir-spec](./I91-config-subdir-spec.md)（配置子目录，已实施）、[I27-ext-data-store-spec](../../store/I27-ext-data-store-spec.md) §13（`MAX_BYTES` / `lock_group` 的设计来源）、[crate-architecture](../../store/crate-architecture.md)。

---

## 0 依据与现状事实

### 0.1 边界

| 约束 | 本任务如何守住 |
|---|---|
| 只动机制层与写调用点 | 源码只落 `crates/assistant-config/src`、`src/cmd`、`src/window` 三个目录；测试目录不计入 |
| 不改文件名、字段名、错误文案、启动顺序 | 四组 `GROUP` / `FILE_NAME` / `LOG_TAG` 与既有错误串原样保留 |
| 不新增第三方依赖、不动构建链 | 锁与限额只用 `std`（`OnceLock` / `HashMap` / `Mutex`） |
| 不合并配置文件、不拆组 | 组级策略差异（`Strict` vs `Lenient`）与损坏隔离必须保留 |
| 不新增 IPC 命令 | 前端契约面不变，`contract:gen` 只作为门禁重跑 |

### 0.2 术语

| 编号 | 术语 | 含义 |
|---|---|---|
| T1 | 机制层 | `conf_group.rs` / `json_config.rs` / `atomic_write.rs` / `constant.rs`：策略无关的加载、写回、恢复、补丁严格性 |
| T2 | 配置组 | 一个 `impl ConfGroup` 的类型，拥有自己的 schema、文件名、加载策略、校验规则 |
| T3 | 加载策略 | `LoadPolicy` 三态 `Strict` / `Lenient` / `LenientWithMigrate`，编译期由常量决定，运行期不分派 |
| T4 | 配置应用器 | `fn(&AppHandle, Value) -> Result<(), String>`，把补丁落到某组并触发该组副作用 |
| T5 | 副作用 | 配置落盘后对系统状态的同步（主题广播、全局快捷键重注册、窗口置顶、自启动、托盘重建等）；失败只记日志，不回滚已落盘配置 |
| T6 | 命令专用键 | 只允许命令侧写入、不接受补丁传值的字段（如 `OrbConf::ball_width` / `ball_height`，由画板尺寸派生） |

### 0.3 机制层文件事实

| 编号 | 事实 | 位置 |
|---|---|---|
| N1 | `ConfGroup` 约束 `Serialize + DeserializeOwned + Clone + PartialEq + Default + Sized`，四个常量 `GROUP` / `LOG_TAG` / `FILE_NAME` / `LOAD_POLICY` | `crates/assistant-config/src/conf_group.rs` |
| N2 | 可覆写方法只有 `adopt_legacy` / `migrate` / `validate` / `get_conf_dir`；`get_conf_path` / `load` / `load_from` / `save` / `save_to` / `amend` 均为 provided 实现 | 同上 |
| N3 | `conf_group_shims!(T)` 为组生成同名固有方法，委托目标写全限定 `<$t as ConfGroup>::method`，避免同名自递归 | 同上 |
| N4 | `apply_patch::<C>(patch)` 固定动作：`load` → `prev.clone().amend(patch)` → `validate` → `save` → 返回 `(prev, next)`；**自身不加锁** | 同上 |
| N5 | `get_conf_dir()` 默认 = `dirs::config_dir()/APP_IDENTIFIER/CONF_SUBDIR/`（`CONF_SUBDIR` 由 I91 引入） | `json_config.rs`、`constant.rs` |
| N6 | `load_conf` 分支顺序固定：`recover_temp` → 主文件不存在（`adopt_legacy` / 默认值）→ 主文件；策略只改变各分支的写回与报错 | `json_config.rs` |
| N7 | `save_json_config` = `to_string_pretty` + `atomic_write` | 同上 |
| N8 | 严格加载解析失败返回错误并记 `refusing to overwrite user config`，**不写回** | 同上 |
| N9 | `amend_json_config`：当前值 → `BTreeMap` → 合并补丁 → 重新序列化 → `serde_ignored` 收集被忽略键 → 非空则整体报错 `unknown config key: ...` | 同上 |
| N10 | `atomic_write`：`create_dir_all(parent)` → 写 `<path>.tmp` → `write_all` → `sync_all` → `fs::rename` 覆盖目标 | `atomic_write.rs` |
| N11 | `recover_temp`：读 `.tmp` 成功即删除并返回字节；读失败也删除并返回 `None` | 同上 |
| N12 | 组模块经 `conf_group_shims!` 后调用点形态与迁移前一致，调用点零改动 | 各配置组文件 |
| N13 | `conf_group_shims!` 需在 `impl ConfGroup` 之后调用；`Default` 手工实现为 `Self::new()` | 同上 |

### 0.4 加载分支的实际行为

| 编号 | 策略 | `.tmp` 残留 | 主文件缺失 | 主文件损坏 | 迁移 |
|---|---|---|---|---|---|
| N14 | `Strict` | 解析成功 → `validate()` → 写回；失败 → 丢弃残留、继续后续分支 | `adopt_legacy` 有值则校验后用旧值，否则默认值；均写回 | **报错，不写回** | 不执行 |
| N15 | `Lenient` | 解析成功 → 写回 | 默认值写回 | 记 `parse error`，回落默认值并**覆盖写回** | 不执行 |
| N16 | `LenientWithMigrate` | 解析成功 → `migrate()` → 写回（无条件） | 默认值写回 | 回落默认值写回 | 解析成功时执行；写回判据为「格式化字符串不相等」 |
| N17 | 任一策略 | 加载期只有 `Strict` 调 `validate()`；`Lenient` 两态**不校验**，手改出越界值原样加载，直到下一次补丁才被拒 | — | — | — |

---

## 1 判定

| 编号 | 判定 |
|---|---|
| J1 | 组只声明「策略」与「特性专属逻辑」；目录解析、临时文件恢复、宽松/严格回退、原子写入、未知键拒绝一律由机制实现，组不得自行读写配置文件 |
| J2 | 组之间不得互相引用；跨组数据同步只能由命令层副作用完成 |
| J3 | `assistant-config` 只依赖 `assistant-protocol`；`assistant-vault → assistant-config` 是唯一反向下沉边 |
| J4 | `assistant-config` 内只允许三个核心配置组模块；特性配置组 schema 必须留在特性 crate（由 `tests/structure.rs` 守住） |
| J5 | 加载策略是编译期常量，同一组在运行期不切换，错误路径可在测试中穷举 |
| J6 | 写回只经 `atomic_write`；任何「先截断再写」的路径都不允许存在 |
| J7 | 补丁严格性放在 `amend` 一侧，**不放**在结构体反序列化（结构体不加 `deny_unknown_fields`） |
| J8 | `GROUP` 是 IPC 分发键、`FILE_NAME` 是磁盘文件名、`LOG_TAG` 是日志前缀，三者一一对应且全仓唯一 |

---

## 2 决策

| 编号 | 决策 | 理由 |
|---|---|---|
| O1 | 组级写锁下沉到机制层：`lock_group::<C>()` 以 `C::GROUP` 为键（`OnceLock<HashMap<&'static str, &'static Mutex<()>>>`），新增 `update_group_at::<C, R>(path, mutate)` 固定「取锁 → 从 `path` 加载 → 闭包改值 → 校验 → 写回」；闭包签名为 `FnOnce(&mut C) -> (R, bool)`，`bool` 是 `need_write`，`false` 时跳过校验与写回（mtime 不变）；`update_group::<C, R>(mutate)` = `update_group_at` + `C::get_conf_path()`；`apply_patch` 改为其薄封装，闭包恒返回 `((), true)`，签名与返回 `(prev, next)` 不变 | 当前锁只在命令层 `CONF_LOCK`，`apply_patch` 自身不加锁，锁纪律是约定而非结构；粒度取「一组一把锁」，异组可并发。`path` 参数不是为了测试方便而设：`load_from` / `save_to` 已有同款形状，`update_group` 若写死 `C::get_conf_path()` 就只能在真实用户目录上被验证，等于把锁纪律的唯一证据交给不可复现的手工操作。`need_write` 不是为了通用性：8 处调用点里有 3 处（`orb.rs` 展开分支、`persist_sync_remote_url`、巡检线程）是条件写，无条件写回会改变 mtime 行为，与 O5 相冲 |
| O2 | 非命令写路径统一到 `update_group`：`cmd/app.rs` 退出 1 处、`window/placement.rs` 巡检线程 1 处、`cmd/orb.rs` 4 处、`cmd/vault/mod.rs` 2 处，共 8 处读-改-写 | 这些路径的「读-改-写」与 `patch_conf` 并发时是 lost update；统一后重复体归零、锁纪律由结构保证 |
| O3 | 新增 `ConfGroup::MAX_BYTES: Option<u64> = None`，检查点放在 `load_conf` 解析成功后与 `save_to` 调写之前 | 总量是机制不变量，不能放进组自定义的 `validate()`（覆写它的组会连带丢掉总量检查）；既有四组保持默认 `None`，行为不变 |
| O4 | `Lenient` 覆盖写回前把原字节写一份 `<FILE_NAME>.corrupt` | 当前损坏即覆盖默认值，用户手改坏的原文件被销毁、事后无法追查；一份覆盖一份，不轮转 |
| O5 | 迁移判据由「格式化字符串相等」改为 `serde_json::Value` 结构相等 | 手改过缩进/键序的文件与 `to_string_pretty` 恒不相等，会每次加载都重写一次盘 |
| O6a | 新增 `ConfGroup::COMMAND_ONLY_KEYS: &'static [&'static str] = &[]`，`apply_patch` 在合并前统一剥离并记日志 | 当前只有 `apply_orb_conf` 手工 `remove` 两个派生键，其它组同类保护为零 |
| O6b | `AppConf::validate` **不**新增数值范围，只保留「无兜底且直接破坏运行期」的规则（`language` 非空、`approval_timeout_secs != Some(0)`） | 前端 `fieldDefinitions.ts` 已声明 min / max 并在 UI 侧夹取，后端再抄一份等于新增一处必须同步的约定，字段增删时最易漏改。越界值本身可被前端展示并修正、运行期也无危害（百分比只参与比例计算不溢出、超长摘要只是更长的请求、`Some(0)` 在 `tool_setup` 侧已有兜底），后端保持宽松即保留扩展性 |
| O6c | `Lenient` / `LenientWithMigrate` 解析成功后**不**调 `validate()`（维持 N17 现状，仅 `Strict` 校验） | 加载期校验会让单个字段越界回落整份默认值并写 `.corrupt`，把「可修正的小问题」放大成「丢失全部用户设置」；校验只在写路径（补丁 / `update_group`）执行，此时拒绝不会丢数据 |

`CONF_LOCK` 保留：它守「数据 + 副作用」的整体顺序，与组级锁职责不同；获取顺序恒为 `CONF_LOCK → lock_group`，无反向路径，不会死锁。

---

## 3 配置组清单

| 编号 | 组 | `GROUP` | `FILE_NAME` | 策略 | 落点 | 校验要点 |
|---|---|---|---|---|---|---|
| G1 | `AppConf` | `app` | `config.json` | `LenientWithMigrate` | 默认（`<配置基根>/config/`） | `language` 非空；`approval_timeout_secs != Some(0)` |
| G2 | `OrbConf` | `orb` | `orb-config.json` | `Lenient` | 默认 | 两个透明度百分比 ∈ 10–100；`hover_delay_ms ≤ 5000` |
| G3 | `MascotConf` | `mascot` | `mascot-config.json` | `Lenient` | 默认 | `renderer ∈ {rive, svg, gif, disabled}`；两个颜色为 `#RRGGBB`；两个源路径非空串；`gif_border_radius ≤ 50` |
| G4 | `VaultConf` | `vault` | `vault-config.json` | `Strict` | 重写为 `<数据基根>/security/` | 自动锁定 ≤ 1440 分钟；剪贴板清除 ≤ 600 秒；`auth_sock` 绝对路径且无控制字符；同步 URL 形态受支持；SSH host 为裸主机名 |

| 编号 | 事实 |
|---|---|
| G5 | `AppConf::theme` 与 `VaultConf` 的加密算法是封闭枚举，非法值在反序列化阶段即被拒 |
| G6 | `AppConf::migrate` 当前为空实现，仅保留注释模板（旧迁移窗口已关闭并删除） |
| G7 | `VaultConf` 重写 `get_conf_dir()` 与 `adopt_legacy`（从同目录历史 `config.json` 接管），不经过 `config/` 子目录 |
| G8 | 快捷键默认值唯一源是常量表，`{primary}` 由 `primary_modifier()` 运行期替换；前端经 `contract:gen` 生成 `src/types/shortcutDefaults.generated.ts` |
| G9 | 窗口规格是窗口 label 与「窗口依赖哪些配置组」的唯一源，生成 `src/settings/core/runtime/windowRequirements.generated.ts` |
| G10 | 四个组的 DTO 由 `dto_bridge.rs` 以 `From` 实现桥接（孤儿规则归属本 crate），wire 字段为 camelCase |

---

## 4 生命周期

读：`recover_temp` → 主文件缺失（接管旧配置 / 默认值）→ 主文件；三分支的写回与报错按 §0.4 表。

写：序列化 → `atomic_write`。临时文件与目标同目录，先 `sync_all` 再 `rename`，进程写盘中途被杀只留 `.tmp`，由下次加载接管。

补丁：`load` → `amend` → `validate` → `save` → `(prev, next)`。`amend` 的三条性质：合并是顶层键级的（嵌套对象整体替换、不做深合并）；未知键整体拒绝且不写盘；结构体不加 `deny_unknown_fields`（读文件必须向前兼容）。

策略判据：`AppConf` 字段会演进、需迁移钩子且损坏可安全回落；`OrbConf` / `MascotConf` 是纯呈现参数、无需迁移；`VaultConf` 承载不可再生设置，静默覆盖等于丢配置，故 `Strict`。

---

## 5 调用与锁

| 编号 | 事实 | 位置 |
|---|---|---|
| K1 | 读命令直接 `C::load()`，不取锁 | `src/cmd/config.rs` |
| K2 | 写命令 `patch_conf`：取 `CONF_LOCK` → 按 `group` 在注册表找应用器 → 未命中报 `unknown config group` | 同上 |
| K3 | 注册表是动态的：`conf_side_effects()` 用 `Once` 播种 `app` / `orb` / `mascot`，`vault` 由 `vault_plugin::init()` 注册；重复注册记 error 并忽略后一次 | `src/cmd/mod.rs`、`src/feature_plugins/vault_plugin.rs` |
| K4 | 副作用表是静态数组：应用侧（自启动 / 置顶 / 快捷键 / 语言 / 主题）、悬浮球侧（置顶 / 点击穿透）；vault 侧为 SSH host 透传 | `src/cmd/config.rs`、`src/cmd/vault/mod.rs` |
| K5 | 副作用在补丁落盘后执行，逐项比较 `prev` / `next` 才触发；单项失败只记 error，不回滚 | `src/cmd/config.rs` |
| K6 | 前端在 IPC 前把顶层键 camelCase → snake_case，嵌套对象的值不转换 | `src/services/settingService.ts` |
| K7 | 启动期唯一读盘点是 `BootConf::load_all()`：一次定位目录、按显式路径读 `app` 与 `orb`，永不返回 `Err` | `src/boot/conf.rs` |
| K8 | 主窗口几何落盘走 `update_app_conf`（取 `CONF_LOCK`） | `src/window/geometry.rs` → `src/cmd/config.rs` |
| K9 | 退出时先落主窗口几何，再直接 `load` + 改位置 + `save`（**不取锁**） | `src/cmd/app.rs` |
| K10 | 悬浮球巡检线程每 800ms 判一次位置；仅当需要吸附时读配置、改位置、写回（**不取锁**）；`ensure_orb_on_screen` 在球已完整可见时返回 `None`，该轮既不读盘也不写盘 | `src/window/placement.rs` |
| K11 | 悬浮球几何 / 吸附 / 位置命令共 4 处直接 `load` + 改值 + `save`（**不取锁**） | `src/cmd/orb.rs` |
| K12 | 保险库同步状态（远端 URL / 最近同步时间）2 处直接 `load` + `save`（**不取锁**） | `src/cmd/vault/mod.rs` |

K9–K12 与 K2 并发时是「读-改-写」对「读-改-写」的竞争：两侧读到同一快照，后写者覆盖先写者，先写者的字段静默消失（lost update），当前只靠「这些字段恰好不重叠」的巧合避免。

### 5.1 调用点改动面

| 类别 | 位置 | 是否改动 |
|---|---|---|
| `apply_patch` 调用点 | `src/cmd/config.rs` 的 `apply_app_conf` / `apply_orb_conf` / `apply_mascot_conf`、`src/cmd/vault/mod.rs` 的 `apply_conf` | **零改动**：`apply_patch` 签名与 `(prev, next)` 返回形状不变，四组补丁测试与副作用比较逻辑原样 |
| 裸 `load` + `save` | K9–K12 的 8 处 | **必改**：改 `update_group`；只读位置（`screenshot::is_active` 分支、DTO 转换、`outer_position` 取值）保持原样 |
| 命令专用键的手工剥离 | `src/cmd/config.rs` 的 `apply_orb_conf` 三行 `map.remove` + `warn` | **必删**：由 O6a 的 `COMMAND_ONLY_KEYS` 在 `apply_patch` 内统一处理 |
| 已持 `CONF_LOCK` 的写入口 | `src/cmd/config.rs` 的 `update_app_conf`（`src/window/geometry.rs` 调用） | **零改动**：它在外层持 `CONF_LOCK`、内层 `apply_patch` 取组锁，顺序恒为 `CONF_LOCK → lock_group`，与 K2 一致 |

非命令路径只取组锁、不取 `CONF_LOCK`：它们不触发副作用，拿 `CONF_LOCK` 只会把「数据 + 副作用」的串行面无故放大。纪律是「闭包内不得再取 `CONF_LOCK`」，否则与 `patch_conf` 构成反向顺序，存在死锁窗口。

---

## 6 不变量

| 编号 | 不变量 | 守点 |
|---|---|---|
| I1 | 配置文件只经 `atomic_write` 落地，不存在半写主文件 | N10 / N11 |
| I2 | 补丁中任何未被字段消费的键导致整体拒绝且不写盘 | N9 |
| I3 | 经 `apply_patch` 的写回必先过 `validate` | N4 |
| I4 | 结构体不得加 `deny_unknown_fields`（读文件向前兼容） | J7 |
| I5 | 组之间无 `use` 交叉；机制层不出现任何特性名或特性字段 | J2 / J4 |
| I6 | 未注册的 `group` 一律报错，不静默成功 | K2 / K3 |
| I7 | 同一字段在前后端只有一份默认值来源（快捷键、窗口规格经契约生成） | G8 / G9 |
| I8 | 写命令与副作用整体串行（`CONF_LOCK` 覆盖「落盘 + 副作用」） | K2 / K5 |
| I9 | 运行期写回只有一个入口 `update_group`：锁内完成「加载 → 改值 → 校验 → 写回」，不存在裸 `load` + `save`；字段校验只发生在写路径，加载期不因单字段越界丢弃整份配置 | O2 / O6c / B1 |

---

## 7 清单

### B1 锁纪律结构化（§2 O1–O2、§5 K8–K12）

- [x] `crates/assistant-config/src/conf_lock.rs` 新增 `lock_group`（§2 O1）。验收：同组两次获取互斥、异组不互斥的用例通过。
- [x] `crates/assistant-config/src/conf_group.rs` 新增 `UpdateError` 与 `update_group_at` / `update_group`（§2 O1）。验收：闭包 `FnOnce(&mut C) -> (R, bool)`，`need_write = false` 时不写盘（mtime 不变）；返回 `(prev, next, R)`（`prev` 供副作用逐项比较）；加载失败、闭包拒绝、校验失败、写盘失败四路各有用例；`update_group_at` 接受任意路径，用例落临时目录。
- [x] 同文件把 `apply_patch` 改为 `update_group` 薄封装（§2 O1）。验收：签名与返回形状不变，闭包恒 `((), true)`（空补丁仍写盘，与现状一致），既有四组补丁测试全绿。
- [x] `crates/assistant-config/src/lib.rs` 导出 `lock_group` / `update_group` / `update_group_at` / `UpdateError`（§2 O1）。验收：`cargo test` 编译通过，无 unused 警告。
- [x] 8 处非命令读-改-写改 `update_group`：`src/cmd/app.rs` 退出 1 处、`src/window/placement.rs` 巡检线程 1 处、`src/cmd/orb.rs` 4 处、`src/cmd/vault/mod.rs` 2 处（§2 O2）。验收：这些位置不再出现「直接 `load` 后 `save`」，只读位置（`screenshot::is_active` 分支、DTO 转换）保持原样。
- [x] 并发回归用例（§2 O2、§6 I8 / I9）。验收：两线程在起点 `Barrier` 对齐后各自 `update_group_at` 同一临时路径、闭包内先睡 50ms 再改不同字段，终态两个字段都在；把 `lock_group` 临时改为返回独立锁后同一用例必须失败，用以证明用例真能捕获 lost update。

### B2 整文件上界（§2 O3、§6 I1）｜依赖：B1

- [x] `ConfGroup::MAX_BYTES` 常量（§2 O3）。验收：四个既有组默认行为不变。
- [x] `load_conf` 解析成功后与 `save_to` 写之前两处检查（§2 O3）。验收：超限写回被拒且不留半写文件；塞入超限合法 JSON 时加载报错。

### B3 兜底与校验（§2 O4–O6）｜依赖：B1（O6a 落在 `apply_patch`，须在 B1 第三条之后）

- [x] `Lenient` 覆盖写回前留 `.corrupt` 副本（§2 O4）。验收：非法 JSON 加载后回落默认值、生成 `.corrupt`、主文件为默认值。
- [x] 迁移判据改 `serde_json::Value` 结构相等（§2 O5）。验收：只重排缩进不改内容时加载后不写盘（mtime 不变）。
- [x] `ConfGroup::COMMAND_ONLY_KEYS` + `apply_patch` 统一剥离；`src/cmd/config.rs` 删掉手工 `remove`（§2 O6a）。验收：补丁传派生键仍被忽略并记 warn。
- [x] `AppConf::validate` 不新增数值范围（§2 O6b）。验收：越界补丁按写路径规则放行（后端宽松、不新增同步约定点），`language` 为空与 `approval_timeout_secs = Some(0)` 仍被拒。
- [x] `Lenient` 两态加载期不调 `validate`（§2 O6c）。验收：手改出越界值原样加载，不回落默认值、不写 `.corrupt`。
- [x] 门禁：`cargo fmt`、`cargo test`（cwd = `src-tauri`）、`npm run contract:gen`、`npm run typecheck`、`npm run lint`。验收：全绿；完成后本文件状态改为「已完成」。

---

## 8 验收口径

分两档：门禁只收**可复现**的判据（任何一次 `cargo test` 都能给出同一结论）；不可复现的手工项一律降为冒烟，不计入完成判定。依据：[tasklist-writing-spec](../../store/tasklist-writing-spec.md) §3.2 要求完成判据可观察，门禁额外要求可复现。

### 8.1 门禁（自动化）

| 场景 | 期望 | 覆盖 |
|---|---|---|
| 并发写同组两字段 | 两个字段都在；把组级锁换成每组独立锁后同一用例失败 | B1 |
| 手改出非法 JSON | 回落默认值、生成 `.corrupt`、主文件为默认值，日志可见解析错误 | B3 O4 |
| 手改出越界数值 | 原样加载，不回落默认值、不写 `.corrupt`（`Strict` 组加载仍报错且不覆盖）；越界补丁按写路径规则放行 | B3 O6b / O6c |
| 补丁含未知键 | 整体拒绝，文件 mtime 不变 | 既有 |
| 手改重排缩进但内容不变 | 加载后不写盘（mtime 不变） | B3 O5 |
| 超限文件 | 加载报错；写回被拒且无半写文件 | B2 |
| 残留 `.tmp` | 下次加载接管 | 既有 |

### 8.2 冒烟（手工，一次性，非门禁）

| 场景 | 期望 | 为何不可自动化 |
|---|---|---|
| 退出重开 | 主窗口几何与悬浮球位置均保留 | 需要真实窗口与进程重启；「持久化后能读回」这半程已由 B1 的路径注入用例覆盖，手工只验证「窗口真的回到原位」 |
| 拖动悬浮球越界触发吸附 | 球被吸回屏幕内，位置落盘 | 依赖真实多显示器几何与拖动时序 |

「拖动吸附的同时在设置页改透明度」不再作为验收项：它要求人工把吸附（仅球越界时发生，K10）与 IPC 补丁对齐到同一个读-改-写窗口，成功率不构成可复现判据。该场景的证据由 B1 的并发用例承担——用例把窗口放大到 50ms 并在撤锁时必然失败，比人工更快、更确定。

---

## 9 不做

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 合并为单个配置文件 | 组级策略差异与损坏隔离会一起丢掉 |
| X2 | 通用 `get_conf(group) -> Value` 命令 | 绕过组级 `validate` 与 DTO 契约，把未校验结构暴露给前端 |
| X3 | 事务、批量写、通用 KV | 写放大与锁粒度同阶，收益不足以抵消复杂度 |
| X4 | 改文件名、字段名、错误文案、启动顺序 | 属既有可观察行为 |
| X5 | 改 `CONF_LOCK` 语义 | 它守「数据 + 副作用」顺序，与组级锁职责不同 |
| X6 | 在 `assistant-config` 内用 `#[cfg(feature = ...)]` 门控特性配置组 | 特性 schema 必须留在特性 crate |
| X7 | 组间依赖注入 / 跨组引用 | 会让加载顺序成为隐式契约 |
| X8 | 重构 `load_conf` 三分支 | 已被四组共用，动它没有对应收益 |
| X9 | 引入常驻内存的配置缓冲（`State<Mutex<AppConf>>` 一类缓存 + 单锁），让运行期不再读盘 | ①磁盘是现行运行期唯一权威（K7/K10 的注释与实现都按此写），加缓存即产生第二个权威，外部手改在重启前不可见；②8 处写者各自持有缓存副本时，lost update 只是从文件层搬到内存层，仍要靠「所有写者都走同一把锁」才成立——那正是 O1 要建立的东西，先建锁再加缓存等于把同一问题做两遍；③缓存失效要覆盖迁移、接管遗留目录、`Strict` 组重载，成本远高于本任务；④`BootConf` 已承担「启动期只读快照」的职责，再叠一层会与 J-判定「机制层不持有运行期状态」冲突。重新评估条件：若实测吸附路径的读盘开销成为可观测瓶颈，或单实例约束取消，另开任务评估，不在本任务内做 |
| X10 | 用 trait 抽象「存储后端」（`ConfStore` + 内存实现）以便测试 | 只为测试引入一层间接，等于让机制层为测试让步；路径注入（`load_from` / `save_to` / `update_group_at`）已能覆盖全部需要，且与既有形状一致 |
| X11 | 在 `assistant-config` 里复制前端的字段数值范围（min / max） | 前端 `fieldDefinitions.ts` 是范围的唯一源并在 UI 侧夹取；后端再抄一份就是新增一处必须同步的约定，字段增删时最易漏改，且越界值可被前端修正、运行期无危害 |
| X12 | 在 `Lenient` / `LenientWithMigrate` 的加载期跑字段校验并按「损坏」回落 | 单个字段越界即丢弃整份配置并写 `.corrupt`，负影响大于收益；校验留在写路径，拒绝时不丢数据 |

---

## 10 未决

| 编号 | 问题 |
|---|---|
| OQ1 | `OrbConf` / `MascotConf` 字段演进时是否升级为 `LenientWithMigrate`，取决于是否出现过「旧键必须改名」 |
| OQ2 | `BootConf::load_all()` 硬编码 `app` + `orb`，是否改为遍历核心组清单，取决于核心组数量是否继续增长 |
| OQ3 | `.corrupt` 是否需要上限（当前一份覆盖一份，不累积） |
| OQ4 | `MAX_BYTES` 默认 `None` 是否改为「所有组必须显式声明」 |
| OQ5 | `UpdateError` 是否区分「校验失败」与「补丁被拒」（当前合并为 `Rejected`） |
| OQ6 | 顶层 camelCase → snake_case 是字符串替换，键名含连续大写时会产出双下划线；是否改为契约生成的反向映射表 |
| OQ7 | §8.2 的两项冒烟是否需要转为自动化：取决于是否引入带真实窗口的测试运行时；在此之前它们不进门禁，也不作为完成判据 |