# I27 — 扩展配置（工具配置的配置化管理）

| 项 | 值 |
|---|---|
| 状态 | 设计规格（v7：**一条目一文件（A′ 目录分片）**，取代 v6 的单文件 `extensions.json`） |
| 日期 | 2026-12-02 |
| 类型 | 配置条目 + 目录登记 + IPC + 前端接入 + 验收 |
| 依据 | CODE-REVIEW-PRINCIPLE（D1 单一职责、D2 无镜像、D4 边界、D6 契约、D11 原子性）；CODE-SPLIT-PRINCIPLE |
| 关联 | I84（配置基根与受管登记表，`RootScope::Config`）、I91（配置子目录 `CONF_SUBDIR`）、I75（启动期配置读盘）、I79（`stats_mode` 分档）、I81（可开目录判据）、I85（存储条目管理弹窗）、I77（`E19` 临时区范式）、I61（`SelfFilesOnly` 先例 `E1` / `E4`）；任务清单：[I27-ext-data-store-tasklist](./I27-ext-data-store-tasklist.md) |
| 一句话 | 工具（扩展）的少量配置**不新开基根**，落成配置基根下的一个受管目录 `E20`：`<config>/com.assistant/config/extensions/`，**一个扩展一个文件** `ext-<ext_id>.json`，复用配置层的原子写与临时文件恢复；**工具的业务数据仍由工具自己实现**（§3.4） |

**定位声明**：本文不为任何具体工具设计。文中 `serial-debug` / `timekeeper` 只作示例，不进入验收判据；任何工具——核心工具或可选特性工具——都以同一套接口接入，接入与否由工具自身决定（D11）。

---

## 1. 判定

| 编号 | 判定 |
|---|---|
| D1 | 不新增基根。落点是配置基根下的一个受管目录：`<config>/com.assistant/config/extensions/`（配置子目录见 I91），登记为 `E20`，`scope: Config`、`coverage: SelfFilesOnly` |
| D2 | **一个扩展一个文件**：文件名 `ext-<ext_id>.json`，内容是该扩展的**不透明 JSON 对象**；应用不定义、不解析、不校验字段语义 |
| D3 | 应用只提供「受管目录 + 三个窄命令 + 结构限额」，不镜像任何工具的配置结构，不为任何工具新增字段 |
| D4 | 明文 UTF-8 JSON，不加密、不混淆、不压缩 |
| D5 | 不建统一数据库、不建 KV 表：每个条目就是一个整文件，读写都是「整个对象」 |
| D6 | 登记为 `E20`：`scope: Config`、`coverage: SelfFilesOnly`、`stats_mode: Inline`、`risk: Forbidden`、`inventory: true`（§5） |
| D7 | 存储管理器不提供清空：`action: None` / `eligibility: NotEligible` / `reason: BusinessData`；重置入口在工具自身（§7.4） |
| D8 | 校验是**结构**校验：`ext_id ∈ [a-z0-9-]{1,32}` 且首尾非 `-`；值必须是 JSON object；单文件 ≤ 64 KiB；超限硬拒绝，不截断 |
| D9 | 写入一律**原子替换**且**逐文件独立**：复用 `assistant_config::atomic_write`（临时文件 + `rename`），写 A 不触碰 B；读不加锁（唯一例外：`get` 接管残留 `.tmp` 时的写回，见 §4.2） |
| D10 | `ext_id` 取前端工具 id：核心工具在 `src/tools/<id>/meta.ts` 的 `id`（由 `src/tools/framework/registry.ts` glob `../*/meta.ts` 聚合），特性工具在 `src/features/<feature>/tool/meta.ts`（经 `src/features/aggregate.ts` 注入 `setFeatureTools`）；LLM 工具与 MCP 工具不属本单元（N9） |
| D11 | 接入是**工具自身的选择**：本规格不规定任何工具必须接入，也不承担任何工具既有存储的迁移（§7.3） |
| D12 | **数据存储不在本设施内**：记录 / 历史 / 索引 / 日志 / 大文件 / 二进制归工具自己的特性 crate（§3.4、N20） |
| D13 | 不进启动快照：启动期不加载任何扩展配置，只在工具读写时按需打开单个文件（§4.3）。唯一豁免是「已知单条目启动点查」（§4.3 末），仅限位置声明这类装配期必须知道的事实 |
| D14 | 不复用 `patch_conf` 命令、不复用 `amend`、不注册 `conf_side_effects`：扩展键命名归工具，不能过前端 `patchToSnakeCase`；写入口是 `ExtStore`（§6.4） |
| D15 | **不实现 `ConfGroup`**：`ConfGroup::FILE_NAME` 是 `&'static str` 常量，与「文件名随 `ext_id` 变化」结构冲突。`ExtStore` 只复用 `load_json_config_strict` / `save_json_config_with_limit` / `atomic_write` / `recover_temp` 四个原语，因此不触发装配契约 A8、不注册 conf applier、不声明 `MAX_BYTES`（§4.6） |
| D16 | **命名靠结构、不靠规则表**：`ext-` 前缀 + 固定后缀 `.json` + `ext_id` 字符集不含 `.` / `/` / 大写 / 空格，使平台保留名、尾点、大小写折叠、隐藏文件、路径穿越**全部不可达**，无需任何平台特定判据（§3.7） |
| D17 | 复杂度承诺：点查（`get`）与点写（`set` / `delete`）只碰目标条目文件，**不随条目数增长**；统计是唯一的 O(N) 操作，且 N 由工具数封顶（§4.6 末、INV15） |

---

## 2. 现状（事实基线）

| 事实 | 位置 |
|---|---|
| 配置组契约：`ConfGroup`（`GROUP` / `LOG_TAG` / `FILE_NAME` / `LOAD_POLICY` / `MAX_BYTES` / `COMMAND_ONLY_KEYS` + `load` / `save` / `amend` / `validate` / `adopt_legacy` / `migrate`）；`FILE_NAME` 是 `&'static str`，一个组恒定一个文件 | `src-tauri/crates/assistant-config/src/conf_group.rs` |
| **R0 机制已落地**：`MAX_BYTES` 常量 + `load_conf` 与 `save_to` 两处检查；`conf_lock::lock_group`；`update_group` / `update_group_at` 返回 `(旧值, 新值, 闭包产出)`；`UpdateError::{Load, Rejected, Write}`；`apply_patch` 已改为 `update_group` 的薄封装 | `conf_group.rs`、`conf_lock.rs`、`json_config.rs` |
| `lock_group` 的锁键是 `C::GROUP`（`&'static str`），登记表 `HashMap<&'static str, &'static Mutex<()>>` | `conf_lock.rs` |
| 装配契约 A8：每个 `impl ConfGroup` 必须在 `cmd/mod.rs` 调 `register_conf_applier::<T>`；`GROUP` 字面量必须与模块名逐字相等 | `src-tauri/tests/assembly_contract.rs` |
| 配置基根：`dirs::config_dir()/com.assistant`，其下 `config/` 子目录（`CONF_SUBDIR`，I91） | `json_config.rs`、`assistant_config/src/constant.rs` |
| 已有三个配置组：`AppConf`（`config.json`，`LenientWithMigrate`）、`OrbConf`（`orb-config.json`）、`MascotConf`（`mascot-config.json`），全部 `scope: Config` / `SingleFile` / `Inline` / `Forbidden` | `app_conf.rs`、`orb_conf.rs`、`mascot_conf.rs`、`app_dirs/registry.rs` |
| `RootCoverage` 已有 `SelfFilesOnly`（「只统计该目录第一层文件，不含子目录」）；现有用户 `E1`（`attachments`）、`E4`（`tool-index`） | `app_dirs/registry.rs` |
| 可开目录判据是纯函数 `openable(root) = root.coverage != RootCoverage::SingleFile`，**无硬编码条目列表** | `app_dirs/registry.rs`、`cmd/storage/open_dir.rs` |
| 受管条目路径唯一拼串点 `managed_path_of(entry)`，按登记表 `segments` 拼接；不为任何条目新增专用 getter | `app_dirs/roots.rs` |
| `fs_stats` 只有 `file_stats`（单文件）与 `tree_stats`（递归整树），**没有「只统计第一层文件」的入口**；`SelfFilesOnly` 目前由 owner 自己实现（`index_stats` / `list_all`） | `app_dirs/fs_stats.rs`、`cmd/storage/sample/rows.rs` |
| `fs_stats` 的遍历口径：**伴生文件（`-journal` / `-wal` / `-shm` / `.tmp` / `.lock`）按普通文件计入**，理由是「对账扫描 `inventory::walk` 也计入，两侧同口径才不留假余量（G11）」 | `app_dirs/fs_stats.rs`、`inventory/walk.rs` |
| 对账扫描 `inventory::walk` 从条目根**递归**遍历、不过滤伴生文件；`SingleFile` 条目根是文件本身，目录条目根是目录 | `inventory/walk.rs` |
| 原子写 `atomic_write` 用 `path.with_extension("tmp")` + `rename`，并自动 `create_dir_all(parent)`；`recover_temp` **逐文件**接管残留临时文件（`load_conf` 首步） | `atomic_write.rs`、`json_config.rs` |
| 采样分派把 `E15`/`E17`/`E18` 合并成一支，复用 `sample_config_file`（`fs_stats::file_stats` → `from_io`） | `cmd/storage/sample/collect.rs`、`rows.rs` |
| `MANAGED_ROOTS` 13 条、`EXPECTED_ENTRY_COUNT = 13`、`OWNER_DECLARED_SEGMENTS` 只放行 `CONF_SUBDIR`（`E15`/`E17`/`E18` 三条配置条目共享该首段） | `app_dirs/registry.rs` |
| `sandbox_host_paths` 把除 `ToolScratch` 外的全部受管条目逐项加入沙箱读拒绝列表；不存在的项不加入、且禁止创建 | `boot/build/tools.rs` |
| `patch_conf` 的前端服务对 patch 键做 `patchToSnakeCase`；命令层持 `CONF_LOCK` | `src/services/settingService.ts`、`src-tauri/src/cmd/config.rs` |
| 工具若需持久状态，现有唯一先例是 `window.localStorage`（键 `serial_debug.prefs`，且该键里同时混着配置与 `history` 发送记录）；localStorage 物理上落在 `E14`（WebView2 profile）内，而 `E14` 的资格判定把整个 profile 判为可重建缓存 | `src/features/serial_debug/tool/localPrefs.ts`、`entries/decl.rs`、`entries/eligibility.rs` |
| 全仓无 `ext_conf` / `extensions` 代码；v6 的单文件方案**未实施** | — |

三条关键推论：

1. 工具配置既不是应用设置（应用不认识字段），也不该另立基根：它需要的「原子写 + 结构限额 + 观测 + 损坏隔离」这四件事，配置层与受管目录层已经各自具备一半，拼起来即可，再开一条独立基根等于复制（D1 / §3.2）。
2. 「一个文件装全部扩展」会让**一个条目的损坏波及其它全部条目**，且每次点写都要重写整份文件——这两点都是结构性的，与具体哪个工具无关（§3.3）。
3. 工具配置放 `localStorage` 会被判为「派生缓存、可回收」，用户清理 WebView 缓存即丢（§3.5）。

---

## 3. 边界

### 3.1 与既有配置组的分工

| 条目 | 落点 | 内容 | 谁读 | 写入口 |
|---|---|---|---|---|
| `AppConf`（`E15`） | `config/config.json` | 应用级设置（主题、语言、快捷键…） | 应用 | `patch_conf`（`group = "app"`） |
| `OrbConf`（`E17`） | `config/orb-config.json` | 悬浮球设置 | 应用 | `patch_conf`（`group = "orb"`） |
| `MascotConf`（`E18`） | `config/mascot-config.json` | 吉祥物设置 | 应用 | `patch_conf`（`group = "mascot"`） |
| `ExtConf`（`E20`，本文） | `config/extensions/ext-<id>.json` | **扩展（工具）自有的少量配置**，应用不认识 | 各工具 | `get_ext_conf` / `set_ext_conf` / `delete_ext_conf` |
| 工具业务数据（**不在本单元**） | 工具自定 | 记录 / 历史 / 索引 / 日志 / 大文件 | 工具 | 工具自身的特性 crate（§3.4） |

分工判据是**谁认识字段**：应用认识 → 应用配置组；只有工具认识 → `extensions/` 里的一个文件；是数据而非配置 → 工具自建。

### 3.2 文件形态

```text
<config>/com.assistant/          # 配置基根（RootScope::Config）
  config/                        # CONF_SUBDIR（I91）
    config.json                  # E15 AppConf
    orb-config.json              # E17 OrbConf
    mascot-config.json           # E18 MascotConf
    extensions/                  # E20 ExtConf（目录条目，SelfFilesOnly）
      ext-serial-debug.json
      ext-timekeeper.json
```

`ext-serial-debug.json`：

```json
{
  "baudRate": 115200,
  "autoConnect": true,
  "lineEnding": "LF"
}
```

`ext-timekeeper.json`：

```json
{
  "defaultDurationMinutes": 25,
  "soundOn": false
}
```

- **一个文件 = 一个扩展**，文件内容就是该扩展的配置对象本身（不包一层 `{"value": …}`，也不带 `extId` 字段——身份由文件名承载）。
- 文件名由 `ext_id` 经固定前缀 / 后缀构造：`ext-<ext_id>.json`（§3.7、§4.1）。
- 空态是「目录不存在」或「目录为空」：**读不落盘**——没有任何扩展接入时，磁盘上不产生任何文件（与 v6 单文件方案的 `{}` 落盘相反，§4.2）。
- 目录内**不允许子目录**：写入路径只写第一层文件，因此 `SelfFilesOnly` 的统计范围与对账的递归扫描范围恒等（§5.5）。

### 3.3 为什么是「一条目一文件（A′ 目录分片）」

| 方案 | 条目级损坏隔离 | 点查 / 点写复杂度 | 判定 |
|---|---|---|---|
| 单文件 `extensions.json`（v6 草案） | ✗ 一份损坏 = 全部扩展不可读 | 点写重写整份（≤512 KiB） | 否决（X3） |
| 按域多文件（`ext-<domain>.json`） | 只隔离到「域」 | 点写重写整个域 | 否决（域划分是应用知识，违反 D2 / D3） |
| 两级键（一个文件内 `{domain: {id: …}}`） | ✗ | 仍是整文件重写 | 否决（多一层应用不认识的语义） |
| **一条目一文件（A′）** | ✓ 坏一个只影响那一个 | ✓ 只碰一个文件 | **采用** |

A′ 的三条结构性收益：

1. **损坏隔离**：`Strict` 语义下沉到单文件粒度——`ext-a.json` 解析失败只让 `a` 报错，`b` 照常可读可写。这是单文件方案无法提供的（一份坏 JSON 会让所有扩展一起失败）。
2. **O(1) 点读写**：`get` / `set` / `delete` 只打开目标文件，成本与已接入的扩展数量无关（D17 / INV15）。
3. **故障半径 = 一个文件**：半写、残留 `.tmp`、只读、磁盘满，全部只影响那一个扩展；`recover_temp` 也按文件执行，不会出现「一次恢复抹掉全部」。

代价与对策：

| 代价 | 对策 |
|---|---|
| 文件名由 id 拼出 → 出现路径校验面 | 用固定前缀 + 固定后缀 + 封闭字符集，使危险形态**结构不可达**（§3.7） |
| 需要一条目录登记（而不是一条文件登记） | `E20` 一条，`coverage: SelfFilesOnly`；`openable` 判据已自动支持（§5.3） |
| 存储页会出现「一个目录」而非「一个文件」 | 正是期望：用户可直接在系统文件管理器里看到每个扩展的配置（§8） |
| 统计要遍历第一层 N 个文件 | N = 已接入工具数，结构性上界小；且 `Inline` 一次 `read_dir` + N 次 `metadata` 与 `E1` / `E4` 同量级（§5.5） |
| 目录总量没有单点硬上限 | 上界由「工具数 × 单文件 64 KiB」结构给出；不做运行期扫描判据（N18、§4.5） |

### 3.4 为什么不做「数据存储」（本规格的核心收窄）

1. **形态不同**。配置是「小、整体读改写、需要时全量载入」；数据是「大、追加、按时间或键检索、分页、去重、建索引」。用整文件读写承载数据，工具要么整份重写（写放大），要么在文件名或键名里自己编码分片——两者都是坏设计。
2. **语义归属不同**。配置语义是「用户偏好」，应用可以不理解；数据语义含**保留期、孤儿判定、排序键、去重键、迁移规则**，只有工具知道。应用一旦承载，就必须提供 TTL / 索引 / 分页 / 迁移，等价于镜像 schema（违反 D3）。
3. **限额形态不同**。配置可以硬限额（64 KiB）且不伤真实用例；数据不能限额——一旦限额，工具只能切碎或另存，「限额」就变成产品约束。
4. **自建方式明确**。需要数据存储的工具在**自己的特性 crate** 内定义配置组、目录与命令，可选登记为受管条目并由该 crate 自述 owner 段——`assistant-vault` 就是现成先例（`VaultConf` + 自述的 `E16` 配置条目）。保留策略、索引形态、清理时机全部归工具；本规格不提供、不登记、不代为清理（N20）。
5. **兜底**。若工具仍把记录塞进 `ext-<id>.json`，那是滥用而非本规格的用法：单文件 64 KiB 的硬限额会让它很快撞墙（D8 硬拒绝），而不是被默许成「数据仓」。

### 3.5 为什么不用 `localStorage`

`E14`（WebView2 profile）的静态声明是 `RebuildCache` / `DerivedCache`，动态判据 `webview_eligibility` 也按「profile 由 WebView2 持有、可重建」定档；而 localStorage 就存放在该 profile 内（`EBWebView/Default/Local Storage`）。用户清理 WebView 缓存 = 连工具配置一起丢，且无法只保护工具配置（它与浏览器缓存同一条目）。数据分类错误只能靠「换落点」解决——落到配置基根后，`E20` 是 `Forbidden`，存储管理器不提供任何清理（D7）。

### 3.6 与配置子目录（I91）的关系

I91 把三条配置条目统一收进配置基根下的 `config/` 子目录，因此 `E20` 也落在 `config/` 下，与它们同级。

要点：

- `E20` 的 `segments` 是 `&[CONF_SUBDIR, EXTS_DIR_NAME]`，首段仍是 `config/`；`OWNER_DECLARED_SEGMENTS` **无需追加**任何条目（`CONF_SUBDIR` 已在放行名单里）。
- `config/` 本身**不是**任何条目的根：`E15`/`E17`/`E18` 的根是各自**文件**路径，`E20` 的根是 `config/extensions/` **目录**。三者互不重叠，对账不会重复计数。
- `extensions/` 下的第一层只有 `ext-*.json`；对账从 `config/extensions/` 递归遍历，因无子目录而与 `SelfFilesOnly` 统计同范围（§5.5）。
- `E20` 是仓库里**唯一**的 `Config + 非 SingleFile` 组合，且必须是 `SelfFilesOnly`（N16）。

### 3.7 为什么文件名是 `ext-<id>.json`（结构式，不用规则表）

如果把 id 直接当文件名（`<id>.json`），要保证跨平台安全就必须引入一份**平台规则判据**，而这份判据会随平台与文件系统差异漂移：

| 隐患 | `<id>.json` 需要什么判据 | `ext-<id>.json` |
|---|---|---|
| Windows 保留设备名（`con` / `prn` / `aux` / `nul` / `com1..9` / `lpt1..9`，**大小写不敏感**） | 一份保留名清单 + 折叠比对，且随平台维护 | 结构不可达：`ext-con` 不是设备名 |
| 尾点 / 尾空格（Windows 静默截断，两个 id 落同一文件） | 首尾字符判据 | 后缀恒为 `.json`；`ext_id` 字符集不含 `.` 与空格 |
| 大小写不敏感卷折叠（`Foo` 与 `foo` 同一文件） | 大小写归一化判据 | `ext_id` 字符集只含小写，不存在两个写法 |
| 隐藏文件（首字符 `.`，资源管理器不显示） | 首字符判据 | 文件名首字符恒为 `e` |
| 路径分隔符 / 点段（`..`、`/`、`\`） | 分隔符与点段判据 | `ext_id` 字符集不含 `.` / `/` / `\` |
| 组件长度上限（255 / 各 FS 差异） | 长度判据 | 文件名上界 = 4 + 32 + 5 = 41 字节 |
| Unicode 归一化差异（macOS NFC / NFD） | 归一化判据 | `ext_id` 只允许 ASCII |
| macOS / Linux 的 `.` 与 `-` 前导歧义 | 前导字符判据 | 前缀固定为 `ext-` |

结论：**全部隐患塌缩成一条字符集规则** `ext_id ∈ [a-z0-9-]{1,32}`（首尾非 `-`），它不是「平台特性判据」，而是文件名的**规范形**；平台差异不再需要任何分支。这也让 `ext_id` 的校验规则与 v6 单文件方案**完全一致**——换方案没有换契约。

不选「无前缀 + 黑名单」的理由：黑名单是第二份判据（与字符集规则并存），漏一项就是一个用户永远存不进去的 id，且错误发生在 `rename` 那一层、报上来的是 IO 错误而不是「名字非法」——失败原因被错误地归因。

---

## 4. 条目文件与存储 `ExtStore`

新增 `src-tauri/crates/assistant-config/src/ext_conf.rs`，`lib.rs` 加 `pub mod ext_conf;`。

### 4.1 常量与文件名映射

```rust
/// 受管目录名（首段由 `CONF_SUBDIR` 提供，本常量是第二段）。
pub const EXTS_DIR_NAME: &str = "extensions";
/// 文件名前缀：使平台保留名 / 尾点 / 大小写折叠 / 隐藏文件结构不可达（§3.7）。
pub const EXT_FILE_PREFIX: &str = "ext-";
pub const EXT_FILE_SUFFIX: &str = ".json";
/// 单条目文件上界（序列化后字节）。
pub const MAX_ENTRY_BYTES: u64 = 64 * 1024;
/// 目录级写锁键（不用 `ConfGroup::GROUP`：本条目不是配置组，§4.6）。
/// 私有：串行化由 `ExtStore` 自己承担，调用方不需要也不应持有这把锁。
const EXT_LOCK_KEY: &str = "ext";

/// `ext_id` → 文件名。唯一的「id 参与路径」的构造点，且是拼接而非解析。
pub fn ext_file_name(ext_id: &str) -> String {
    format!("{EXT_FILE_PREFIX}{ext_id}{EXT_FILE_SUFFIX}")
}
```

- `ext_id` 校验（`validate_ext_id`）：长度 `1..=32`；所有字节 ∈ `[a-z0-9-]`；首尾不得为 `-`。不合规返回 `InvalidExtId`，**不写盘**。
- 不做「反向解析文件名 → id」：没有任何功能需要它（不列目录内容、不做单键浏览，N19）。

### 4.2 读写入口 `ExtStore`

```rust
pub struct ExtStore { dir: PathBuf }

impl ExtStore {
    /// 目录由调用方给（生产 = `AppDirs::managed_path_of(CoreEntry::ExtConf)`；单测 = 临时目录）。
    pub fn new(dir: PathBuf) -> Self;
    /// 不依赖 `AppDirs` 的装配期点查构造器：目录固定为
    /// `json_config::get_conf_dir()/extensions`。只走纯路径推导，不读任何配置，
    /// 调用方无从把它换成会回指可迁移根的实现（I93e §1 约束 2 / INV31）。
    pub fn for_default_dir() -> Result<Self, ExtConfError>;
    pub fn get(&self, ext_id: &str) -> Result<Option<Value>, ExtConfError>;
    pub fn set(&self, ext_id: &str, value: Value) -> Result<(), ExtConfError>;
    pub fn delete(&self, ext_id: &str) -> Result<bool, ExtConfError>;
}
```

固定流程：

```text
get(ext_id):
  校验 ext_id                          # 不可信输入，先于任何磁盘访问
  path = dir.join(ext_file_name(id))
  tmp = path.with_extension("tmp")
  tmp 存在:                            # 只有慢路径进锁；无 tmp 时全程无锁（INV10）
      _guard = lock_named(EXT_LOCK_KEY)   # 锁必须先于 recover_temp：它要删 tmp，
                                          # 与 set 的 atomic_write 竞争同一文件
      bytes = recover_temp(path)       # 读出并删除残留 .tmp；锁内只取一次锁
      bytes 为 None（已被并发删掉） -> 继续按主文件读，仍持锁至本块结束
      bytes.len() > MAX_ENTRY_BYTES -> Corrupt（不写回、不落盘）
      解析失败 / 非 object -> Corrupt（不写回、不落盘）
      atomic_write(path, bytes)        # 唯一写回点：把残留 .tmp 落成主文件
      return Some(value)
  path 不存在 -> None                  # 不创建目录、不写盘
  metadata.len() > MAX_ENTRY_BYTES -> Corrupt   # 读侧一律 Corrupt，见 §4.5
  load_json_config_strict(path)        # 解析失败 -> Corrupt，且不改写文件
  非 object -> Corrupt                 # 手改出来的非对象，按损坏处理（不静默忽略）

set(ext_id, value):
  校验 ext_id；value 必须是 object
  bytes = serde_json::to_string_pretty(&value)   # 与落盘同一口径，见 §4.5
  bytes.len() > MAX_ENTRY_BYTES -> ValueTooLarge（不写盘）
  _guard = lock_named(EXT_LOCK_KEY)    # 目录级写锁（§4.6）
  save_json_config_with_limit(path, &value, Some(MAX_ENTRY_BYTES))
      -> 内部再序列化一次（同 pretty，≤64 KiB 成本可忽略）+ atomic_write

delete(ext_id):
  校验 ext_id
  _guard = lock_named(EXT_LOCK_KEY)
  删除 path 与 path.with_extension("tmp")   # 见下「必须同时删 tmp」
  path 不存在且无 tmp -> false（不写盘、不建目录）
```

**`recover_temp` 不写回主文件**：它的真实契约是「读出 `.tmp` 字节 → 删除 `.tmp` → 返回 `Option<Vec<u8>>`」，与 `load_conf` 的差别就在这里——`load_conf` 拿到字节后自己负责写回。因此 `get` 必须在 `Some(bytes)` 分支里**显式 `atomic_write` 落成主文件**，否则「只有残留 `.tmp`、没有主文件」时会把配置读成空（V13 会直接失败）。写回前先做大小与解析校验：`.tmp` 内容非法时按 `Corrupt` 报错、**不写回、也不落盘**（`recover_temp` 已删掉 `.tmp`，脏数据自然消失）。

**`delete` 必须同时删 `ext-<id>.tmp`**：`atomic_write` 的临时文件名是 `path.with_extension("tmp")`，即 `ext-<id>.tmp`。若只删主文件，下次 `get` 的 `recover_temp` 会把残留临时文件**恢复**成主文件——用户刚删掉的配置复活。这是 A′ 相对单文件方案新增的一条正确性约束。

其它要点：

- `get` **空态不落盘**：目录不存在或文件不存在时返回 `None`，不创建目录、不写文件（不复用 `load_conf` 的「缺失即落默认值并写回」语义，§4.6）。**唯一写盘点**是「存在残留 `.tmp` 时的接管写回」（§4.2 上文），且该路径的锁在 `recover_temp` **之前**取得。
- 锁必须包住 `recover_temp`，不能只包住写回：`recover_temp` 会**删除** `.tmp`，而 `set` 的 `atomic_write` 正在同一个 `.tmp` 上 `create → rename`。只在写回前取锁时，并发 `get` 会在锁外读到半截字节（误判 `Corrupt`）并把 `set` 的临时文件删掉，使一次成功写入变成 `ENOENT`。代价是「有 `.tmp`」这一慢路径全程持锁；**无 `.tmp` 的常规读路径仍然无锁**（INV10）。
- `set` 只在成功时写盘；失败（校验 / 限额 / IO）不留半写文件（`atomic_write` 保证）。
- 锁粒度是「一个目录一把锁」：`lock_named(EXT_LOCK_KEY)`。不做 per-ext 锁——`lock_named` 的键是 `&'static str`，per-ext 键需要把动态 `String` `Box::leak` 到 `'static`，那是无界内存泄漏；而写入时机是用户点保存、单文件 ≤64 KiB，争用可忽略（OQ2 已关闭）。
- 目录级锁不影响 O(1)：锁是**互斥**成本，不是 I/O 复杂度；`set` 仍只碰一个文件（INV15）。
- 不需要 `spawn_blocking` 之外的并发控制：命令层把 `get` / `set` / `delete` 放进 `tauri::async_runtime::spawn_blocking`，锁在阻塞线程内获取。

### 4.3 不进启动快照

启动期不加载任何扩展配置：

1. 没有任何工具在启动阶段读它；
2. 把「工具数 × 单文件解析」放进启动路径，等于给启动时间加一个与用户实际使用无关的项；
3. 少一处启动失败面。

A′ 让这一条更彻底：启动期连「遍历目录」都不做——不需要知道有哪些扩展存在（N15）。

**豁免：已知单条目启动点查**（唯一豁免，[I93e](./I93e-custom-root-spec.md) §2.4）。某些扩展的**位置声明**必须在装配期就知道（否则「模型放在哪」只能靠猜或回退默认），因此允许在装配期对**一个已知 `ext_id`** 做一次点查。全部条件：

1. 只读**一个**已知条目，不枚举目录、不感知其它扩展存在；
2. 单文件 ≤ 64 KiB，一次 `recover_temp` + 一次读；
3. 不写盘（除 `get` 接管残留 `.tmp` 的既有路径外）；
4. 任何失败（缺失 / 损坏 / 非对象 / 超限）按「未声明」降级，**不**进入启动失败面，也不覆盖用户文件（§4.4 的 `Strict` 在该点查路径上降级为「忽略」）；
5. 除该声明外，其它任何扩展配置**不得**在装配期读取；新增需求必须回到本节修订。

判据：豁免是「**位置声明**」这一语义专属的，不是「装配期可以随便读扩展配置」。一个扩展若既在装配期读声明、又在装配期读业务配置，即违反本条。

### 4.4 为什么 `Strict`（损坏不写回）

`AppConf` 是应用自己的配置，损坏时回落默认值可由用户在设置页重新调好；`ext-<id>.json` 是**某个工具**的配置，应用**没有 UI 能重建**其中任何内容。因此策略取「失败可见、不覆盖」（CODE-REVIEW D13 失败可见）。

A′ 让这条策略的收益最大化：`Strict` 的失败半径从「全部扩展」收窄到「一个扩展」。

### 4.5 校验分工与限额

| 时机 | 校验内容 | 依据 |
|---|---|---|
| `get` / `set` / `delete` 入参 | `ext_id`：`1..=32`、`[a-z0-9-]`、首尾非 `-` | 键来自 webview，视为不可信输入（D8） |
| `set` 入参 | `value` 必须是 `Value::Object`；序列化后 ≤ 64 KiB | 单条目硬限额（D8 / INV7） |
| `get` 加载期 | 文件大小 ≤ 64 KiB；JSON 可解析且为 object；超限 / 解析失败 / 非对象一律 `Corrupt` | 手改出超大 / 非对象文件时不得把脏数据当合法配置返回（`Strict`）。**读侧不产生 `ValueTooLarge`**：该变体只描述「用户要写的值过大」 |

**上界只有一层：单文件 64 KiB**（D8 / INV7）。

不做「目录级运行期硬上限（文件数 / 总字节）」：任何这样的判据都必须在写前扫描整个目录，`set` 就从 O(1) 退化成 O(N)，与 D17 / INV15 直接冲突。目录规模的上界改由**结构**给出：

- 每个工具只有一个 `ext_id`（D10），已接入的工具数由工具注册表封顶 → 文件数上界 = 工具数；
- 每个文件 ≤ 64 KiB（硬限额）→ 目录总字节上界 = 工具数 × 64 KiB。

即「结构上界替代运行期判据」，代价是该上界是**设计假设**而非强制：一个绕过工具注册表、凭空捏造 `ext_id` 的调用方能写更多文件。这一点记入 OQ1（是否值得为它牺牲点写 O(1)）。

上界不依赖 `validate()`：限额检查发生在序列化之后、`atomic_write` 之前（D8「超限硬拒绝、不截断」）。

**限额口径必须与落盘口径一致（pretty）**：`save_json_config_with_limit` 内部用 `serde_json::to_string_pretty` 判上界（[json_config.rs](../../src-tauri/crates/assistant-config/src/json_config.rs) `save_json_config_with_limit`），因此 `ExtStore::set` 的预检也必须用 `to_string_pretty`，**不得用紧凑 `to_string`**。理由有两条：

1. 紧凑序列化比 pretty 小，用紧凑值判「≤64 KiB」会放过实际落盘后超限的值，随后被 `save_json_config_with_limit` 以字符串错误 `"config exceeds …"` 拒绝——错误分类错位（前端收到 `io:` 而非 `too_large:`）。
2. 预检与落盘两次序列化的口径必须相同，否则临界值的行为不可预测。

代价是 `set` 序列化两次（每次 ≤64 KiB，仅在用户点保存时发生），可忽略；这样换来的是「超限时由 `ExtStore` 直接返回 `ValueTooLarge`，永远不会走到 `save_json_config_with_limit` 的错误分支」，不需要对第三方错误字符串做匹配。

### 4.6 为什么 `ExtStore` 不实现 `ConfGroup`

| 冲突点 | 说明 |
|---|---|
| `FILE_NAME: &'static str` | 配置组的文件名是编译期常量，而 A′ 的文件名随 `ext_id` 变化。若强行 `impl`，只能给一个假常量再全程走 `*_at(path)` 变体——契约说谎，且后来者会误以为存在 `config/<假名>.json` |
| `MAX_BYTES` 语义 | 它是「**该组那个文件**」的上界；A′ 需要的是「**每个条目文件**」的上界，作用域不同。参数化的 `save_json_config_with_limit(path, v, Some(n))` 才是正确形状 |
| 装配契约 A8 | `impl ConfGroup` 会强制 `register_conf_applier::<ExtConf>`。而 applier 的语义是「对配置组做顶层浅合并补丁」，对「一个目录里 N 个文件」没有意义——为了过结构对账去注册一个恒拒绝的 applier，是纯噪声（N21 的原意是「不要另建补丁入口」，A′ 连入口都没有） |
| `load_conf` 的写回语义 | `load_conf` 在文件缺失时落默认值并写盘。`get` 必须**空态不落盘**（§4.2），否则「读一次」就会给每个扩展凭空建一个 `{}` 文件；`get` 唯一的写盘点是接管残留 `.tmp`，那不是「缺失落默认值」 |

因此 `ExtStore` 只复用四个**原语**，不实现契约：

```text
recover_temp(path)                      # 读出并删除残留 .tmp；不写回，写回由调用方做
load_json_config_strict(path)           # 只读解析，失败不改写
save_json_config_with_limit(path, …)    # 序列化 + 上界 + atomic_write
atomic_write(path, bytes)               # .tmp + rename
```

`conf_lock::lock_named(EXT_LOCK_KEY)` 提供目录级写锁（§13.2）。锁键是**模块私有**常量：串行化由 `ExtStore` 自己承担，外部拿不到这把锁，也就不可能把「写 + 读回」包进同键锁区间而重入（`lock_named` 不可重入）。

复杂度小结（D17 / INV15）：`get` 1 次 `.tmp` 存在性探测 + 1 次 `metadata` + 1 次读（仅接管残留 `.tmp` 时多 1 次读 + 1 次写，且该分支持锁）；`set` 1 次写；`delete` 2 次 `remove_file`。三者都不遍历目录，**与已接入扩展数无关**。唯一的 O(N) 是统计（§5.5），且只发生在存储页刷新时。

### 4.7 错误与 wire 映射

`assistant-config` 内定义：

```rust
pub enum ExtConfError {
    InvalidExtId,
    ValueNotObject,
    ValueTooLarge { bytes: u64 },
    Corrupt(String),
    Io(std::io::Error),
}
```

命令层把它映射成 `Err(String)`，前缀固定，便于前端分支：

| 变体 | 前缀 | 产生时机 | 文案要点 |
|---|---|---|---|
| `InvalidExtId` | `invalid_id:` | 三条命令入参（先于任何磁盘访问） | 标识符不合法（`[a-z0-9-]`，≤32，首尾非 `-`） |
| `ValueNotObject` | `not_object:` | 仅 `set` 入参 | 配置必须是 JSON 对象 |
| `ValueTooLarge` | `too_large:` | **仅 `set` 入参**（pretty 序列化后 > 64 KiB） | 超过单条目 64 KiB 上界 |
| `Corrupt` | `corrupt:` | 仅 `get` 加载期（文件超大 / 解析失败 / 非对象 / 残留 `.tmp` 内容非法） | 该条目文件已损坏（**只影响这一个扩展**，§3.3） |
| `Io` | `io:` | 三条命令的磁盘操作 | 读写失败（权限 / 磁盘） |

读侧不产生 `ValueTooLarge`、写侧不产生 `Corrupt`：两侧的错误集合不重叠，前端按前缀分流即可确定「是用户要写的值太大」还是「盘上那份已损坏」。

不新增 `CommandErrorCodeDto` 变体：这三条命令走 `Err(String)`，与 `patch_conf` 同一形态；前缀即分类，前端按前缀分流，无需扩协议枚举。

---

## 5. 目录登记 `E20`

### 5.1 枚举与常量

`src-tauri/src/app_dirs/registry.rs`：

| 改动 | 现状 → 目标 |
|---|---|
| `CoreEntry` | 追加 `ExtConf`（排在 `MascotConfig` 之后） |
| `CoreEntry::ALL` | 追加 `CoreEntry::ExtConf` |
| `CoreEntry::id()` | `ExtConf => "E20"` |
| `Owner` | 追加 `ExtConf`；`Owner::label()` → `"ExtConf"` |
| `EXPECTED_ENTRY_COUNT` | `13` → `14` |
| `OWNER_DECLARED_SEGMENTS` | **不改**（`CONF_SUBDIR` 已在名单内，`E20` 的首段就是它） |
| `dir_name` 常量表 | **不改**（`extensions` 不是基根第一层名；与 `E15`/`E17`/`E18` 同理，字面量归 owner crate，即 `ext_conf::EXTS_DIR_NAME`） |

`segments` 的第二段必须引用 `assistant_config::ext_conf::EXTS_DIR_NAME`，不在 `registry.rs` 写第二份 `"extensions"` 字面量（D2 无镜像）。

### 5.2 登记行

```rust
ManagedRoot {
    entry: CoreEntry::ExtConf,
    key: "config/extensions",
    scope: RootScope::Config,
    segments: &[CONF_SUBDIR, assistant_config::ext_conf::EXTS_DIR_NAME],
    coverage: RootCoverage::SelfFilesOnly,
    owner: Owner::ExtConf,
    stats_mode: StatsMode::Inline,
    risk: RiskTier::Forbidden,
    inventory: true,
}
```

### 5.3 字段取值理由

| 字段 | 取值 | 理由 |
|---|---|---|
| `scope` | `Config` | 它是用户偏好、可随手重建、不含业务数据；`Data` 语义会把它带进「数据可清理」的语境 |
| `coverage` | `SelfFilesOnly` | 目录内只有第一层 `ext-*.json`（写入路径只写第一层），递归遍历与第一层遍历范围恒等，用递归口径没有收益、只有额外风险面 |
| `stats_mode` | `Inline` | 第一层 `read_dir` + N 次 `metadata`（N = 工具数）与 `E15`/`E17`/`E18` 的 `file_stats` 同量级，无需 `Deferred` 的后台补算与租约 |
| `risk` | `Forbidden` | 含用户偏好，删了不可恢复（应用无法重建），归入「禁止清理」档 |
| `inventory` | `true` | 需要参与对账（`scanBytes` 与 `observed` 两侧同口径，G11） |
| `open_dir` | 派生 | `openable(root) = coverage != SingleFile` → `SelfFilesOnly` **自动可开**，无需为 `E20` 新增判据（§5.6） |

`key` 取 `"config/extensions"`：登记表自检（V19）要求 `key == segments.join("/")`，因此这里不能写成 `"extensions"` 或 `"config/extensions/"`。

### 5.4 穷尽 `match` 的补齐清单

登记表加了枚举变体后，编译期会点名下列位置；逐项补齐（**全部是加分支，不改既有分支语义**）：

| 位置 | 现有形态 | 目标 |
|---|---|---|
| `cmd/storage/entries/decl.rs`（静态声明） | `CoreEntry::Config \| OrbConfig \| MascotConfig` 一支，共享 `note: "配置文件承载用户设置，只展示占用，不提供清理入口"` | **单独一支**：`action: None` / `NotEligible` / `BusinessData` / `policy: default` / `auto_active: false` / `counts_self_logs: false` 与配置条目相同，但 `note` 必须是「扩展（工具）自有的配置；删除后工具会回到默认值」（§8）。**不并入 or-pattern**——or-pattern 会共享 `note`，把扩展说成「用户设置」是错误文案 |
| `cmd/storage/entries/eligibility.rs`（动态判据） | 同一条 or-pattern 落到 `None` | 并入 `ExtConf` |
| `cmd/storage/reclaim/execute.rs`（执行器） | `Config \| OrbConfig \| MascotConfig` 一支（无执行器 → `NotEligible`） | 并入 `ExtConf` |
| `cmd/storage/sample/collect.rs`（现场采样） | `Config \| OrbConfig \| MascotConfig` 复用 `sample_config_file` | **新增独立分支** `ExtConf => sample_ext_dir(root)`——它是目录条目，不能复用 `file_stats`（§5.5） |
| `cmd/storage/sample/cache.rs`（后台补算 `sample_core`） | 同一支 | **新增独立分支**，与 `collect.rs` 同源同形（两份分派必须逐条一致，这是既有纪律） |
| `cmd/storage/sample/rows.rs` | 只有 `sample_config_file` | 新增 `sample_ext_dir(root) -> EntrySample`（`fs_stats::self_files_stats` → `from_io`） |
| `src-tauri/src/app_dirs/fs_stats.rs` | `file_stats` / `tree_stats` | 新增 `self_files_stats`（§5.5） |
| `cmd/storage/open_dir.rs` 单测 | 断言 `SingleFile` 条目无目标 | 追加一行：`("config/extensions", "/data/root/config/extensions")` 有目标 |
| `src/settings/pages/storage/lexicon.ts` | `ENTRY_NAME_KEYS` 13 条 | 追加 `"config/extensions": "settings.storage.entries.names.extensions"` |
| `src/i18n/locales/{zh-CN,en-US}/settings.json` | `entries.names.*` | 追加 `extensions`（中文「扩展配置」/ 英文「Extension config」） |
| `src/types/storage.contract.ts` | 由登记表生成，13 条 | 跑 `npm run contract:gen` 重新生成（禁止手改）；`lexicon.ts` 的 `satisfies Record<StorageEntryId, …>` 会在缺键时直接报错，这就是门禁 |

`dir_name.rs`、`roots.rs`、`open_dir.rs` 主体、`sandbox_host_paths`、`inventory/classify.rs` 均**无需改动**：路径由 `managed_path_of` 拼、可开性由 `openable` 判、沙箱按登记表逐项枚举、对账按 `coverage` 分派。

### 5.5 机制缺口：`self_files_stats`

现状的 `fs_stats` 只有两个入口，都不满足 `E20` 的需求：

| 入口 | 行为 | 为何不可用 |
|---|---|---|
| `file_stats(path)` | 单个文件的 `len` / `modified` | `E20` 的根是目录 |
| `tree_stats(dir)` | **递归**遍历子目录 | 递归会走进 `extensions/` 之外的任何东西；`SelfFilesOnly` 的语义就是「只看第一层」 |

`E1`（`attachments`）/ `E4`（`tool-index`）同为 `SelfFilesOnly`，但它们各自在自己的 owner crate 里实现了统计（`list_all` / `index_stats`），`app_dirs` 侧没有通用入口。`E20` 的 owner 是 core 自己，**不应**再在 core 里写第二套遍历（D2 无镜像）。

因此新增：

```rust
/// 只统计该目录第一层的常规文件（不递归、不跟随符号链接、跳过子目录）。
/// 口径与 `inventory::walk` 一致：伴生文件（`.tmp` 等）按普通文件计入（G11）。
pub fn self_files_stats(dir: &Path) -> std::io::Result<DirStats>
```

实现要点：

1. `read_dir` 逐项 `symlink_metadata`：符号链接跳过（不跟随，避免越界与环）、子目录跳过、非常规文件跳过。
2. **不过滤伴生文件**。`atomic_write` 的临时文件名是 `ext-<id>.tmp`，与主文件同目录；对账扫描（`inventory::walk`）把它计入 `scanBytes`，若统计侧过滤就会留出**假余量**（G11 的同一坑）。`.tmp` 只是瞬时残留，由下一次 `get` 的 `recover_temp` 清掉，因此两侧同口径即可，无需特判。
3. 目录不存在 → `Ok(DirStats::default())`（不报错、不创建）。
4. `oldest_at` / `newest_at` 取第一层文件的 `modified` 极值，与 `tree_stats` 同语义。

与 `tree_stats` 的区别只有一处：**深度 0，不递归**。因为 `extensions/` 下不允许子目录（§3.2），两者的观测结果恒等——这一点是 `SelfFilesOnly` 的正当性依据，也是 N16 要求 `E20` 必须是 `SelfFilesOnly` 的原因。

### 5.6 自动获得的行为（不需要为 `E20` 写任何专用代码）

| 行为 | 依据 |
|---|---|
| 存储页显示「扩展配置」条目、字节与文件数 | `views()` 遍历 `MANAGED_ROOTS` + `sample_ext_dir` |
| 「打开目录」按钮 | `openable(root) = coverage != SingleFile` → `SelfFilesOnly` 为真；`open_target` 由 `managed_path_of` 给路径（§5.3） |
| 无「清理」按钮 | `risk: Forbidden` + `action: None` + `NotEligible` |
| 沙箱读拒绝（AI 工具读不到这些文件） | `sandbox_host_paths` 按登记表逐项加入；目录在首次 `set` 时被 `create_dir_all` 建出，之后每次启动都在名单内 |
| 对账（`scanBytes` vs `observed`） | `inventory: true` + `observe` 对目录根递归遍历；与 `self_files_stats` 同口径（§5.5） |
| 不参与启动快照 | 无任何启动期加载点（§4.3） |

唯一需要人写的是：`E20` 的**观测函数**（`self_files_stats`）与三条命令（§6）。

---

## 6. 命令与协议

### 6.1 命令表

| 命令 | 入参 | 出参 | 语义 |
|---|---|---|---|
| `get_ext_conf` | `extId: string` | `{ value: JSON } \| null` | 读一个扩展的配置；文件不存在 → `null`（**不写盘**） |
| `set_ext_conf` | `extId: string`, `value: JSON` | `null` | 整份覆盖写该扩展的配置文件（原子替换，只碰这一个文件） |
| `delete_ext_conf` | `extId: string` | `boolean` | 删除该扩展的配置文件（含残留 `.tmp`）；原本不存在 → `false` |

三条命令的共同约束：

- `extId` 先过 `validate_ext_id`，不合规直接 `Err("invalid_id: …")`，**不做任何磁盘访问**（不可信输入）。
- `value` 必须是 JSON object（`set`），否则 `Err("not_object: …")`。
- 全部走 `tauri::async_runtime::spawn_blocking`（文件 IO 不占 async 线程）。
- 落点由 `AppDirs::resolve()?.managed_path_of(CoreEntry::ExtConf)` 给出，**不在命令层拼路径**（INV1）。

`get` 返回 `null` 而不是 `{}`：让工具能区分「用户从未设置过」与「用户明确保存了一个空对象」。单文件方案里这个区分不可得（`load_conf` 缺失即落 `{}`），A′ 顺带把它解决了。

### 6.2 DTO

只有一个输出 DTO，落点是 **`src-tauri/crates/assistant-protocol/src/ext_conf.rs`**（`lib.rs` 挂 `pub mod ext_conf;`，re-export 段加 `pub use ext_conf::*;`）。它与 `OrbConfDto`、`StorageBreakdownDto` 同一真源、同一生成器：**不新建契约文件**（`src/types/` 是「一真源一产物」，protocol 侧只有 `protocol.contract.ts`），**不新增生成测试**。

| 项 | 取值 |
|---|---|
| 类型名 | `ExtConfValueDto` |
| 字段 | `value: serde_json::Value`（唯一字段，**非 `Option`**） |
| serde | `#[serde(rename_all = "camelCase")]`；无 `Option` 字段，不需要 `skip_serializing_if` |
| TS | `value` 上打 `#[ts(type = "unknown")]`；derive 含 `TS`，**不带 `export`** |
| 登记 | `protocol_bindings.rs` 的 `use` 与 `declarations` 各加 1 行 |
| 生成物 | `src/types/protocol.contract.ts` 里的 `ExtConfValueDto`（`value: unknown`） |

- **不设输入 DTO**。命令入参是扁平的 `ext_id: String` / `value: serde_json::Value`，与 `patch_conf(group: String, patch: serde_json::Value)` 完全同形；单字段入参再包一层 DTO 只会多出「前端要写 `{ request: { extId } }`」的壳，换不到校验能力（`deny_unknown_fields` 只对结构体入参生效，扁平入参由 Tauri 按参数名直接绑定）。
- `value` 用 `#[ts(type = "unknown")]`，与 `MessageToolCallDto::arguments`、`OsToolExecRequestDto::params` 同款。不写 `JsonValue`：`protocol_bindings` 只渲染裸 `decl`、不产出依赖 import，`JsonValue` 会变成悬空类型名；`src/vault/core/contract/serde_json/JsonValue.ts` 属 vault 域，core 不得引用（分层边界）。
- `TS` 派生漏登记会被 `source_names` / `declared_names` 双向差集断言直接点名（I95 N8）——这就是门禁，不需要新测试。
- 不用 `#[ts(export)]`：全局 `TS_RS_EXPORT_DIR` 是单值且已被 vault 占用（I62 G4）。

`get_ext_conf` 的返回类型是 **`Option<ExtConfValueDto>`**：

```rust
#[command]
pub async fn get_ext_conf(ext_id: String) -> Result<Option<ExtConfValueDto>, String>
```

- 「未设置」由**外层 `None`（wire 上的 `null`）**表达，DTO 内的 `value` 恒为对象、**不是 `Option`**。这样前端只需一次判空（`stored ? … : defaults`），不必再区分「外层 null / 内层 null」两套空态。
- `null` 由 serde 直接产出，不需要 `skip_serializing_if`；DTO 字段本身没有 `Option`，因此也不存在「键缺失 vs 值 null」的歧义。
- `value` 的「必须是 JSON object」由后端在 `set` 时校验（§4.5），DTO 层不做形状约束——wire 类型是 `unknown`，收窄点在前端 `defineExtConfig`（§7.2）。

### 6.3 注册

`src-tauri/src/ipc.rs` 的 `generate_handler!` 追加三条命令；`cmd/mod.rs` 增 `pub mod ext_conf;`（**不**调用 `register_conf_applier`——`ExtStore` 不是 `ConfGroup`，D15 / §4.6，因此 A8 不会点名它）。

### 6.4 为什么不复用 `patch_conf` / `amend`

| 障碍 | 说明 |
|---|---|
| 键命名 | `patch_conf` 的前端服务对 patch 键做 `patchToSnakeCase`；扩展键命名归工具，应用不能替它改大小写（改了就是应用认识了字段，违反 D2） |
| 语义 | `patch_conf` 是「对某个配置组做顶层浅合并」，扩展配置是「整份覆盖一个对象」——合并在 `null` / 数组 / 嵌套对象上的行为由应用定义，等于把扩展的合并语义交给应用 |
| 入口唯一性 | `amend` / `conf_side_effects` 是配置组专用副作用链；扩展配置没有任何应用侧副作用 |
| 分组 | `patch_conf(group = "ext")` 需要把「N 个文件」伪装成一个组，必然在组内再做一次 `ext_id` 分派——多一层应用不认识的语义（X7） |

结论：`ExtStore` 是唯一写入口，且**只有**这三条命令能到达它（N21 的正向表述）。

---

## 7. 前端接入

### 7.1 服务层

`src/services/extConfService.ts`（统一走 `tauriInvoke`，不直接用 `@tauri-apps/api/core` 的 `invoke`：项目服务层要求经 [`src/services/system/tauriInvoke.ts`](../../src/services/system/tauriInvoke.ts) 统一日志与错误归一）：

```ts
import type { ExtConfValueDto } from "@/types/protocol.contract";
import { tauriInvoke as invoke } from "./system/tauriInvoke";

export const extConfService = {
  getExtConf: (extId: string): Promise<ExtConfValueDto | null> =>
    invoke<ExtConfValueDto | null>("get_ext_conf", { extId }),

  setExtConf: (extId: string, value: unknown): Promise<null> =>
    invoke<null>("set_ext_conf", { extId, value }),

  deleteExtConf: (extId: string): Promise<boolean> =>
    invoke<boolean>("delete_ext_conf", { extId }),
};
```

- 服务以对象导出的形态与既有服务层一致（`settingService` / `storageService` / `providerService` / `mcpService` 同款），不另开具名函数导出。

- 类型一律取 `contract:gen` 的生成物（`ExtConfValueDto` 在 `src/types/protocol.contract.ts`，§6.2），**不手写**；生成物缺类型时 `typecheck` 直接报错，这就是门禁。
- `value` 在 wire 上是 `unknown`（§6.2 的 `#[ts(type = "unknown")]`），服务层**不猜形状**：后端在 `set` 时校验「必须是 JSON object」（§4.5），前端的收窄点在下游 `defineExtConfig`（§7.2）。
- `getExtConf` 的 `null` 是**外层空态**（未设置），与 DTO 内 `value` 恒为对象一致（§6.2）。

不做缓存、不做防抖：读一次是一次 IO（单文件、≤64 KiB），缓存会引入「谁是真相」的问题（D2）。

### 7.2 工具侧的窄封装

`src/tools/framework/extConf.ts`：

```ts
import { extConfService } from "@/services/extConfService";

type JsonObject = Record<string, unknown>;

export interface ExtConfig<T extends JsonObject> {
  extId: string;
  load: () => Promise<T>;
  save: (value: T) => Promise<null>;
  reset: () => Promise<boolean>;
}

export function defineExtConfig<T extends JsonObject>(
  extId: string,
  defaults: T,
): ExtConfig<T> {
  return {
    extId,
    load: async () => {
      const stored = await extConfService.getExtConf(extId);
      return stored ? mergeDefaults(defaults, stored.value) : { ...defaults };
    },
    save: (value) => extConfService.setExtConf(extId, value),
    reset: () => extConfService.deleteExtConf(extId),
  };
}

function mergeDefaults<T extends JsonObject>(defaults: T, stored: unknown): T {
  if (stored === null || typeof stored !== "object" || Array.isArray(stored)) {
    return { ...defaults };
  }
  return Object.assign({ ...defaults }, stored);
}
```

- `extId` 由工具自己传（D10：取 `meta.ts` 的 `id`），**不**由框架推断——推断需要扫描注册表，会让「工具 id → 文件」出现第二个映射点。
- 合并策略（默认值 + 盘上值）是工具侧的事，不是应用侧的事：应用只存不透明对象。
- 类型 `T` 只约束工具自己的代码，不上 wire（wire 是 `unknown`）；约束取 `JsonObject`（`Record<string, unknown>`，与仓库既有写法一致）而非 `object`，使 `save(value)` 直接满足 `setExtConf(value: unknown)`，**不需要任何类型断言**（项目禁止 `as unknown as`）。
- `mergeDefaults` 的 `stored: unknown` 是**唯一的收窄点**：`null` / 非对象 / 数组一律回落默认值。后端已保证盘上恒为对象（§4.4），这里不是重复校验，而是 wire 类型为 `unknown` 的必然收窄。
- `mergeDefaults` 用 `Object.assign` 而非展开 + 断言：`Object.assign` 的返回类型是 `T & object`，可直接赋给 `T`，全程无断言。

### 7.3 迁移

本规格**不**承担任何工具既有存储的迁移（D11）。以 `serial_debug` 为例，现状是 `localStorage` 的 `serial_debug.prefs`，且该键里**同时混着**配置与 `history` 发送记录——迁移必须先拆键（配置进 `ext-serial-debug.json`、记录归工具自己的数据存储），这是工具侧的工作，不是本设施的工作。

硬约束：迁移**不得**把 `history` 写进 `ext-serial-debug.json`（那是数据，§3.4 / N20；64 KiB 限额会直接撞墙）。

### 7.4 重置入口

存储管理器不提供清空（D7）。工具若要提供「恢复默认」，实现为 `deleteExtConf(extId)`（删掉整份配置，下次 `load` 回到 `defaults`），入口放在工具自己的设置区。

---

## 8. 存储管理器里的表现

| 项 | 表现 | 来源 |
|---|---|---|
| 条目名 | 「扩展配置」 | `lexicon.ts` + i18n |
| 分区 | 配置（`scope: Config`） | 登记表 |
| 占用 | 第一层文件字节和 + 文件数（`SelfFilesOnly`） | `self_files_stats` |
| 时间 | 第一层文件 `modified` 的极值 | 同上 |
| 清理 | **无按钮**（`NotEligible` + `BusinessData`） | `decl.rs` 静态声明 |
| 打开目录 | **有**（`SelfFilesOnly` 自动可开） | `openable` |
| 说明文案 | 「扩展（工具）自有的配置；删除后工具会回到默认值」 | `note` |
| 空态 | 目录不存在 → 显示 0 字节 / 0 文件，不报错、不创建 | §5.5 |

「打开目录」是 A′ 相对 v6 多出来的一个正面效果：用户可以直观看到「哪些扩展写过配置、各占多少」，且这不需要新增任何浏览命令（N19 仍然成立——浏览交给系统文件管理器）。

---

## 9. 与可选特性构建

- 三条命令与 `E20` 登记**无条件编译**：登记表是静态常量表，不随 feature 裁剪；`assistant-config` 是所有构建都依赖的核心 crate。
- 扩展配置的**内容**与特性无关：`extensions/` 里出现哪些文件，取决于用户实际用了哪些工具（含可选特性工具）；未安装该特性的构建里，对应文件即使存在也不会被读（没有工具去读它），不构成错误。
- 可选特性工具接入本设施**不需要**在 core 里加任何东西：它只需要调三条命令（D11）。

---

## 10. 不变量

| 编号 | 不变量 |
|---|---|
| INV1 | 落点唯一：`<config>/com.assistant/config/extensions/`，由 `managed_path_of(CoreEntry::ExtConf)` 拼出；命令层与前端都不拼路径 |
| INV2 | 无路径穿越面：文件名只由 `ext-` + 合规 `ext_id` + `.json` 拼接；`ext_id` 字符集不含 `.` / `/` / `\` / 大写 / 空格，危险形态结构不可达（D16） |
| INV3 | 工具自治：应用不定义、不解析、不校验任何扩展配置字段（D2 / D3） |
| INV4 | 明文 UTF-8 JSON；不加密、不压缩、不混淆（D4） |
| INV5 | 不可回收：`risk: Forbidden`、`action: None`、`eligibility: NotEligible`；存储管理器无清理入口（D7） |
| INV6 | 原子写：任何成功写入都是「整份替换」，不存在半写文件；失败不留残留主文件（D9） |
| INV7 | 限额硬拒绝：单条目序列化后 > 64 KiB 直接拒绝，**不截断、不部分写**（D8） |
| INV8 | 登记一致：`CoreEntry::ALL` 含 `ExtConf`；`MANAGED_ROOTS` 含 `E20` 且 `key == "config/extensions"`；`EXPECTED_ENTRY_COUNT == 14`；`OWNER_DECLARED_SEGMENTS` 不变；登记表自检（V19）通过 |
| INV9 | 非目标封闭：不在本单元提供记录 / 历史 / 索引 / 日志 / 大文件 / 二进制存储（§3.4 / N20） |
| INV10 | 写入串行：同一进程内 `set` / `delete` / 「残留 `.tmp` 接管」由 `lock_named(EXT_LOCK_KEY)` 互斥，且该锁**包住 `recover_temp` 的读 + 删 + 写回**；`get` 的常规读路径（无 `.tmp`）**不加锁**（读的是原子替换后的完整文件） |
| INV11 | 不静默覆盖：条目文件损坏（解析失败 / 非对象 / 超大）时 `get` 报错且**不改写**；其它扩展条目不受影响（§3.3 / §4.4） |
| INV12 | 启动无关：启动期不加载、不遍历任何扩展配置（D13 / §4.3） |
| INV13 | 配置专用：`ext-<id>.json` 只承载用户偏好；数据形态一律出界（§3.4） |
| INV14 | 上界不依赖 `validate()`：限额在序列化后、落盘前检查；`MAX_BYTES` 机制对单文件组仍有效，但 `E20` 不经它（D15） |
| INV15 | 复杂度：`get` / `set` / `delete` 均为 O(1)（不遍历目录、不随条目数增长）；统计是唯一 O(N)，且只在存储页刷新时发生，N 由工具数封顶（D17） |
| INV16 | 命名结构安全：不维护任何平台保留名 / 大小写 / 尾点 / 归一化判据；安全性来自前缀 + 后缀 + 字符集（D16 / §3.7） |
| INV17 | 删除彻底：`delete` 同时移除主文件与同名 `.tmp`，残留临时文件不得让已删配置复活（§4.2） |

---

## 11. 不做

| 编号 | 不做 |
|---|---|
| N1 | 不新建基根目录；不把扩展配置放到配置基根之外（D1） |
| N2 | 不为任何具体工具定义配置字段、schema 或默认值（D3） |
| N3 | 不做加密 / 混淆 / 压缩（D4） |
| N4 | 不建 SQLite 表、不建 KV、不做两级键（D5） |
| N5 | 不做按域分文件 / 按工具分子目录 / 一扩展多文件：**一条目恒等于一个文件**（§3.3） |
| N6 | 不提供 `list_ext_conf`（枚举所有扩展）：没有任何 UI 需要它，且它会引入「目录内容即真相」的第二判据 |
| N7 | 不做版本号 / 迁移框架：扩展配置由工具自己演进，应用不做中间人 |
| N8 | 不做 schema 校验：只校验「是 object」与「≤64 KiB」（D8） |
| N9 | 不为 LLM 工具、MCP 工具、Agent 工具的配置提供落点（它们的配置归各自框架） |
| N10 | 不在启动快照里出现（D13） |
| N11 | 不复用 `patch_conf` / `amend` / `conf_side_effects`（D14 / §6.4） |
| N12 | 不做按调用方鉴权：同一进程内的 webview 均可读写；安全边界靠「沙箱读拒绝 + 结构限额」 |
| N13 | 不提供跨扩展共享区：共享配置没有归属，必然演变成应用要认识的 schema |
| N14 | 不做「配置同步 / 云备份」 |
| N15 | 不做启动期目录枚举：不需要知道存在哪些扩展（§4.3） |
| N16 | `Config + 非 SingleFile` 只允许 `E20` 这一处，且必须是 `SelfFilesOnly`；不允许 `RecursiveTree`（目录内不放子目录，§3.2 / §5.5） |
| N17 | 不做「一个扩展一个子目录 / 一个扩展多个文件」：一个条目恒等于一个文件，故障半径才能恒等于一个文件（§3.3） |
| N18 | 不做目录级运行期硬上限（文件数 / 总字节）：需要写前扫描，会让 `set` 退化为 O(N)（§4.5 / OQ1） |
| N19 | 存储页不内建文件浏览 / 编辑 / 单键删除：只给「打开目录」，交给系统文件管理器（§8） |
| N20 | 不承载工具业务数据（记录 / 历史 / 索引 / 日志 / 大文件 / 二进制）；需要时工具在自己的特性 crate 内自建（§3.4） |
| N21 | 不新增第二个写入口：`ExtStore` 只能被三条命令到达 |
| N22 | 不做「扩展配置导入 / 导出」 |

---

## 12. 已否决的旧草案

| 编号 | 草案 | 否决理由 |
|---|---|---|
| X1 | `tool-data/` 通用**数据**存储目录（v3） | 数据语义（保留期 / 索引 / 分页 / 迁移）只有工具知道；应用一旦承载就等价于镜像 schema（§3.4） |
| X2 | `tool-config/` 独立**配置**目录（v4） | 另立基根 = 复制「原子写 + 限额 + 观测 + 登记」四件事，且新基根要新增 `RootScope`、`dir_name`、沙箱项、备份项（D1） |
| X3 | **单文件 `extensions.json`**（v6，本文取代） | 一份损坏 = 全部扩展不可读；每次点写重写整份（≤512 KiB）；`get` 缺失即落 `{}` 导致「从未设置」与「空对象」不可区分（§3.3） |
| X4 | 一扩展多文件 / 一扩展一个子目录 | 故障半径从「一个文件」扩散到「一组文件」，且与 `SelfFilesOnly` 口径冲突（N5 / N17） |
| X5 | 可重定位 / SQLCipher / KV 后端 | 过度设计；配置是明文小对象，加密与可重定位都没有真实需求（N3 / N4） |
| X6 | 放 `localStorage` | 落在 `E14` 内，被判定为「派生缓存、可回收」，清缓存即丢（§3.5） |
| X7 | `patch_conf(group = "ext")` 复用补丁链 | 键命名权归工具（`patchToSnakeCase` 会改键）；且「N 个文件」不是「一个组」（§6.4） |
| X8 | 用 `apply_patch` 作为写入口 | `apply_patch` 是顶层浅合并语义，与「整份覆盖一个不透明对象」冲突（§6.4） |
| X9 | 无前缀文件名 `<id>.json` + 平台保留名黑名单 | 黑名单是第二份判据，随平台漂移；漏项时失败被错误归因为 IO 错误（§3.7 / D16） |

---

## 13. 机制层（现状与一处小增补）

### 13.1 R0 已落地（本规格的机制前提已具备）

| 能力 | 状态 | 对 `E20` 的作用 |
|---|---|---|
| `ConfGroup::MAX_BYTES` + `load_conf` / `save_to` 两处检查 | **已实现** | `E20` **不用**（不是配置组，D15）；对既有单文件组仍有效 |
| `conf_lock::lock_group` | **已实现** | `E20` **不直接用**（它不是 `ConfGroup`，没有 `C::GROUP` 可取；改为 `lock_named`，见 §13.2） |
| `update_group` / `update_group_at` + `UpdateError` | **已实现** | `E20` **不用**：`set` 是「整份覆盖」，不存在读-改-写窗口 |
| `apply_patch` 改为 `update_group` 薄封装 | **已实现** | 与本单元无关 |
| `atomic_write` / `recover_temp` | **已实现** | **`E20` 直接复用**（D9 / §4.6） |
| `load_json_config_strict` / `save_json_config_with_limit` | **已实现** | **`E20` 直接复用**（§4.6） |

结论：v6 假设「单文件 512 KiB → 需要 `MAX_BYTES` + 组级锁 + 读改写事务」。A′ 把这个假设整体去掉了（每文件 64 KiB、逐文件覆盖写、无读改写窗口），因此 R0 对 `E20` 不再必需。R0 已落地且对既有组零影响，作为通用能力保留（`CapConf` 等单文件组可用），**不回退**。

### 13.2 需要的一处小增补：`conf_lock::lock_named`

现状 `lock_group<C: ConfGroup>()` 内部用 `C::GROUP` 查登记表。`E20` 需要一个「不属于任何 `ConfGroup` 的静态键」的锁，因此把键的取法抽出来：

```rust
/// 组级锁 = 以 `C::GROUP` 为键的命名锁。
pub fn lock_group<C: ConfGroup>() -> MutexGuard<'static, ()> {
    lock_named(C::GROUP)
}

/// 命名锁：键必须是 `&'static str`（登记表按 `'static` 键复用同一把 Mutex）。
pub fn lock_named(key: &'static str) -> MutexGuard<'static, ()> { /* 现有 lock_group 的实现体 */ }
```

- 仍然**只有一张锁登记表**（不新增第二套机制），因此不存在「两套锁同时持有」的死锁面。
- `ExtStore` 用 `lock_named(EXT_LOCK_KEY)`（`EXT_LOCK_KEY = "ext"`，模块私有，外部不可见）。
- 持锁期间不得调用任何「解析可迁移根」的函数（`available_root()` / `target_root()`）：那会在锁内触发 `OnceLock` 首次初始化，而其闭包可能读本存储（`.tmp` 接管分支要再取同一把锁 → 同线程重入死锁；跨线程则 ABBA）。
- 不做 per-ext 锁：键必须 `'static`，动态 `ext_id` 需要 `Box::leak`，那是无界泄漏；目录级锁的争用成本可忽略（§4.2）。
- 回归面：`lock_group` 的既有单测（同组互斥 / 异组并发）必须全部保持通过——它只是变成薄封装，行为不变。

### 13.3 为什么不给 `ExtStore` 造一个「目录配置组」抽象

一旦造出「一个组对应一个目录、组内按 key 分文件」的新契约，就会得到第二套与 `ConfGroup` 平行的机制（各自的上界、锁、加载策略、装配契约校验）。两套机制的差异只在于「文件数」，而 `E20` 是唯一使用者——为单点需求造平行机制，正是 D1 禁止的复制。`ExtStore` 是**一个具体的存储实现**（4 个方法 + 4 个原语），不是抽象层。

---

## 14. 实施批次

| 批次 | 内容 | 依赖 | 完成判据 |
|---|---|---|---|
| **R0a（已落地）** | 机制增强：`MAX_BYTES` + 两处检查、`lock_group`、`update_group(_at)`、`UpdateError`、`apply_patch` 适配 | — | 已完成；`conf_group_mechanism.rs` 全绿 |
| **R0b** | `conf_lock::lock_named`：抽出键的取法，`lock_group` 变薄封装 | R0a | 既有锁单测全绿；新增 `lock_named` 同键互斥 / 异键并发用例 |
| **R0c** | `assistant-config/src/ext_conf.rs`：常量、`ext_file_name`、`validate_ext_id`、`ExtConfError`、`ExtStore::{new,get,set,delete}` | R0b | 单测覆盖 §15 的 V3–V13（含 `.tmp` 接管写回与非法 `.tmp` 两条） |
| **R1** | 登记与观测：`CoreEntry::ExtConf` / `Owner::ExtConf` / `EXPECTED_ENTRY_COUNT=14` / `E20` 登记行；`fs_stats::self_files_stats`；`rows::sample_ext_dir`；`collect.rs` 与 `cache.rs` 新分支；`decl.rs` **单独一支**、`eligibility.rs` / `execute.rs` 并入 or-pattern；`open_dir.rs` 测试行；`lexicon.ts` 词表键与中 / 英 i18n 条目名（`npm run contract:gen` 重生成 `storage.contract.ts`） | R0c | `cargo test`（含登记自检 V19、装配契约 A8）全绿；`typecheck` 全绿 |
| **R2** | 协议与命令：`assistant-protocol/src/ext_conf.rs` 的 `ExtConfValueDto`（含 `protocol_bindings.rs` 登记）；`cmd/ext_conf.rs` 三条命令；`ipc.rs` 注册；错误前缀映射 | R1 | `cargo test` + 协议绑定测试全绿 |
| **R3** | 前端设施：`extConfService.ts`、`framework/extConf.ts`、`npm run contract:gen`（`storage.contract.ts` 已在 R1 生效） | R2 | `npm run typecheck` + `npm run lint` 全绿 |
| **R4（可选）** | 首个接入方（如 `serial_debug` 拆键迁移） | R3 | 归该工具自身的批次，不进本文验收 |

顺序理由：R0b / R0c 先落地，`ExtStore` 才可独立单测（临时目录，不依赖 Tauri）；R1 只做「接线」，此时编译期会点名所有穷尽 `match`，逐项补齐即完成；R2 才暴露 wire；R3 依赖 `contract:gen` 生成的条目 id。

---

## 15. 验收

### 15.1 静态（编译期 / 契约）

| 编号 | 判据 |
|---|---|
| V1 | `CoreEntry::ALL` 含 `ExtConf`，`EXPECTED_ENTRY_COUNT == 14`，`id() == "E20"`；登记表自检（计数匹配 / `key == segments.join("/")` / 首段 ∈ `OWNER_DECLARED_SEGMENTS`）通过 |
| V2 | 装配契约 A8 通过：`conf_structs` 与 `conf_applier_types` 的差集**不包含** `ExtConf`（它不 `impl ConfGroup`）；`*_conf.rs` 的 `GROUP` 字面量检查改为**先判 `impl ConfGroup for`**，`ext_conf.rs` 属非配置组存储、直接跳过（真配置组漏写 `GROUP` 过不了编译，检查不会失效） |

### 15.2 单元（Rust）

| 编号 | 判据 |
|---|---|
| V3 | `validate_ext_id`：接受 `serial-debug` / `a` / 32 字符；拒绝空串 / 33 字符 / `Serial-Debug` / `serial_debug` / `serial.debug` / `../x` / `-a` / `a-` / `con ` / 含空格 |
| V4 | `ext_file_name("serial-debug") == "ext-serial-debug.json"`；任何合规 id 产出的文件名都**不含** `.`（除后缀）、`/`、`\`、空格，且不以 `.` 开头 |
| V5 | `set` 后 `get` 读回同一对象；文件落在 `<dir>/ext-<id>.json`；不产生其它文件 |
| V6 | 序列化后 > 64 KiB → `ValueTooLarge`，**磁盘上无该文件**、无残留 `.tmp` |
| V7 | `get` 不存在的 id → `Ok(None)`，且**目录未被创建**（空态不落盘） |
| V8 | 主文件内容为非法 JSON → `get` 返回 `Corrupt`，且文件内容**逐字节未变**（不写回） |
| V9 | 主文件是 JSON 数组 / 字符串 / 数字 → `Corrupt`（非对象按损坏处理） |
| V10 | **损坏隔离**：写坏 `ext-a.json` 后，`get("b")` 仍正常、`set("b", …)` 仍成功，`a` 的文件内容不变 |
| V11 | `delete` 返回 `true` 并移除主文件；再 `delete` 返回 `false` 且不建目录 |
| V12 | **删除不复活**：残留 `ext-a.tmp` 存在时 `delete("a")` 后，`get("a")` 仍为 `None`（`.tmp` 一并被删） |
| V13 | 残留 `ext-a.tmp`（无主文件）且内容合法时，`get("a")` 返回该值，并把它**写回主文件**（`recover_temp` 本身不写回，写回由 `get` 做）；若 `.tmp` 内容非法 → `Corrupt` 且**不写回、不落盘**（`.tmp` 已被 `recover_temp` 删除） |
| V20 | 机制回归：`MAX_BYTES` 两处检查、`update_group` 的 `(旧,新,产出)` 与 `UpdateError` 分类、`need_write=false` 不写盘、命令专用键剥离——全部保持通过 |
| V21 | 机制回归：`lock_group` 同组互斥 / 异组并发保持通过 |
| V22 | 机制回归：`patch_conf` 经 `update_group` 的行为与改造前一致 |
| V23 | `lock_named`：同键互斥（第二个获取阻塞到第一个释放）、异键并发（互不阻塞） |

### 15.3 观测与页面（手工）

| 编号 | 判据 |
|---|---|
| V30 | 存储页出现「扩展配置」条目，分区为配置；字节与文件数与 `extensions/` 第一层实际值一致 |
| V31 | 该条目**有**「打开目录」按钮，点击打开 `config/extensions/`（系统文件管理器） |
| V32 | 该条目**无**任何清理按钮；`eligibility` 为 `NotEligible`，`reason` 为 `BusinessData` |
| V33 | 目录不存在时显示 0 字节 / 0 文件，不报错；对账无「未认领余量」 |
| V34 | 手写一个 40 KiB 的 `ext-demo.json` 后，页面字节数立即包含它；`.tmp` 残留也被计入（与对账同口径） |
| V35 | 应用启动日志中无任何扩展配置的读取 / 目录遍历（INV12） |

---

## 16. 未决

| 编号 | 问题 | 现状 |
|---|---|---|
| OQ1 | 是否给目录加**运行期硬上限**（文件数 / 总字节）？ | 暂不加：任何判据都要写前扫描，会让 `set` 从 O(1) 退化为 O(N)，直接违反 INV15。当前靠「工具数 × 64 KiB」的结构上界（§4.5） |
| OQ2 | 是否做 **per-ext 锁**（不同扩展并行写）？ | 已关闭：`lock_named` 键须 `'static`，动态 id 需 `Box::leak`（无界泄漏）；目录级锁争用可忽略 |
| OQ3 | 是否给 `E20` 加 `count` 之外的指标（平均大小 / 最大文件）？ | 暂不加：存储页只需要字节 + 文件数；多指标没有消费方 |
| OQ4 | `ext_id` 是否要与工具注册表做**后端校验**（只允许已注册的 id）？ | 暂不做：后端不认识前端注册表，做校验就要引第二份白名单（漂移风险）；当前靠字符集 + 单文件限额兜底（D10 / §4.5） |
| OQ5 | 首个接入方选谁（`serial_debug` 拆键迁移 vs 新建工具直接接入）？ | 待定，归 R4；不影响本规格的机制与验收 |

---

## 17. 实施任务清单

任务清单独立成文：见 [I27-ext-data-store-tasklist](./I27-ext-data-store-tasklist.md)。本文只保留批次划分（§14）与验收编号（§15）。

---

## 18. 修订记录

| 日期 | 修订 | 原因 |
|---|---|---|
| 2026-12-02 | §4.2 `get` 流程改写：`recover_temp` 只读出并删除 `.tmp`、**不写回**，写回由 `get` 在 `Some(bytes)` 分支持 `lock_named` 后 `atomic_write` 完成；`.tmp` 内容非法 → `Corrupt` 且不写回 | 原流程把 `recover_temp` 当作「接管并写回」，与 `atomic_write.rs` 的真实实现不符，会导致「只有 `.tmp`、无主文件」时读成空（V13 必失败）；同时与「`get` 完全只读」自相矛盾 |
| 2026-12-02 | §4.2 / §4.6 / INV10：`get` 的表述由「完全只读」改为「空态不落盘；唯一写盘点是接管残留 `.tmp`」，该路径持锁 | 与上一条同步；`load_conf` 的「缺失落默认值并写回」仍不复用 |
| 2026-12-02 | §4.5 / §4.7：`set` 预检必须用 `to_string_pretty`（与 `save_json_config_with_limit` 内部口径一致）；明确读侧一律 `Corrupt`、`ValueTooLarge` 只属于 `set` 入参 | 原文档未定口径，紧凑预检会放过落盘后超限的值，并被内部以字符串错误拒绝，导致前缀分类错位 |
| 2026-12-02 | §5.4 / §8：`decl.rs` 中 `ExtConf` **单独一支**（不并入 `Config \| OrbConfig \| MascotConfig` 的 or-pattern），`note` 用扩展专属文案 | or-pattern 共享全部字段（含 `note`），会把扩展配置说成「用户设置」，与 §8 的表现表冲突 |
| 2026-12-02 | §6.2：`ExtConfValueDto.value` 改为非 `Option`，空态由命令返回 `Option<ExtConfValueDto>`（外层 `null`）表达 | 原 §6.1 / §6.2 / §7.1 对「null 在哪一层」三种说法不一致 |
| 2026-12-02 | §7.1：服务层改走 `tauriInvoke`，类型取 `contract:gen` 生成物 | 项目服务层统一经 `src/services/system/tauriInvoke.ts`，直接用 `invoke` 会绕过既有日志与错误归一 |
| 2026-12-02 | §7.2：`defineExtConfig` 约束改为 `T extends JsonObject`，合并改用 `Object.assign` | 原 `as Partial<T>` 在 `JsonValue` 上需要两次断言，违反「禁止 `as unknown as`」 |
| 2026-12-02 | 实施任务清单独立成文，见 [I27-ext-data-store-tasklist](./I27-ext-data-store-tasklist.md)；§17 只留指针 | 清单是执行台账，不复述规格；同一内容两处并存会在规格改动后漂移（`tasklist-writing-spec` §2） |
| 2026-12-02 | §6.2 重写：DTO 落点改为 `assistant-protocol/src/ext_conf.rs`，只保留 `ExtConfValueDto`；删除 `ExtConfKeyDto` / `ExtConfSetDto`（命令入参扁平，与 `patch_conf` 同形）；`value` 用 `#[ts(type = "unknown")]` | 原写法把 DTO 放 cmd 层并隐含新契约文件 / 新生成测试——cmd 层无契约先例，DTO 唯一真源是 `assistant-protocol`，`protocol_bindings.rs` 已有双向差集门禁；`@/types/extConf.contract` 与 `@/types/serde_json/JsonValue` 均不存在 |
| 2026-12-02 | §7.1 / §7.2：import 改为 `@/types/protocol.contract`，`JsonValue` 改为 `unknown`（服务层）与 `Record<string, unknown>`（工具侧） | 同上；`JsonValue` 只生成在 vault 域（`src/vault/core/contract/serde_json/`），core 引用会破坏分层边界，且 `protocol_bindings` 不产出依赖 import |
| 2026-12-02 | §14 / V2：R1 补入 `lexicon.ts` 词表键与中 / 英 i18n（已落地）；R2 去掉输入 DTO；A8 的 `*_conf.rs` `GROUP` 检查改为先判 `impl ConfGroup for` | 与 §5.4、`assembly_contract.rs` 的实际改动对齐：`ext_conf.rs` 是非配置组存储（D15），按文件名后缀一律要求 `GROUP` 会误判 |
| 2026-12-02 | §7.1 / §7.2 代码块改为对象导出的 `extConfService`（与 `settingService` / `storageService` / `providerService` / `mcpService` 同款），`defineExtConfig` 显式声明 `ExtConfig<T>` 返回类型 | 服务层既有形态一律是 `export const xxxService = { … }`，具名函数导出是仓库里没有的第二形态；显式返回类型让 `save` / `reset` 的 wire 形状（`null` / `boolean`）落在类型上而不是靠推断 |
| 2026-12-03 | §4.2 / INV10：`get` 的锁从「写回前」前移到 `recover_temp` **之前**，只对「存在 `.tmp`」的慢路径加锁，无 `.tmp` 的常规读路径仍无锁 | `recover_temp` 会删 `.tmp`，而 `set` 的 `atomic_write` 正在同一文件上 `create → rename`；锁只包写回时，并发 `get` 会锁外读到半截字节（误判 `Corrupt`）并删掉 `set` 的临时文件，把一次成功写入变成 `ENOENT` |
| 2026-12-03 | §4.1 / §4.6 / §13.2：`EXT_LOCK_KEY` 由 `pub` 改为模块私有；新增 `ExtStore::for_default_dir()`（目录只走 `json_config::get_conf_dir()`）；明确持锁期间不得调 `available_root()` / `target_root()` | 锁键导出 + 「`get` 慢路径会取写锁」的反直觉契约，让调用方把「写 + 读回」包一层同键锁即重入（`lock_named` 不可重入）；目录来源若换成 `LocalModelConf::get_conf_dir()` 会回指 `available_root()`，重入 `OnceLock` 死锁（I93e §1 约束 2 / INV31），把构造器收进 `assistant-config` 可在依赖图上封死 |

---

## 附：与 v6 的差异摘要

| 维度 | v6（单文件） | v7（A′ 一条目一文件） |
|---|---|---|
| 文件形态 | `config/extensions.json` 一个文件装全部 | `config/extensions/ext-<id>.json` 一扩展一文件 |
| 登记 | 一条 `SingleFile` 条目 | 一条 `SelfFilesOnly` **目录**条目（自动可开目录） |
| 损坏半径 | 全部扩展 | 一个扩展 |
| 点写成本 | 重写整份（≤512 KiB） | 只写一个文件（≤64 KiB） |
| 上界 | 文件 512 KiB（`ConfGroup::MAX_BYTES`） | 每文件 64 KiB（`ExtStore` 自检） |
| 组机制 | 需要 `MAX_BYTES` + `lock_group` + `update_group` | 不需要（覆盖写，无读改写窗口）；只需 `lock_named` |
| 契约 | `impl ConfGroup` + A8 applier 注册 | 不 `impl ConfGroup`，A8 不点名 |
| 空态 | 读即落 `{}` | 读不落盘；`get` 返回 `null` |
| 文件名安全 | 键只做结构校验（不参与路径） | 键参与路径 → 用 `ext-` 前缀使危险形态结构不可达 |
| 命名规则 | `[a-z0-9-]{1,32}` | 同上（未变），**不引入任何平台判据** |