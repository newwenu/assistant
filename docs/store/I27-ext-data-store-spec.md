# I27 — 扩展配置（工具配置的配置化管理）

| 项 | 值 |
|---|---|
| 状态 | 设计规格（v6，相对 v5 增加 §13 的配置层机制增强；v5 取代 v4 的独立目录方案） |
| 日期 | 2026-12-02 |
| 类型 | 配置组 + 目录登记 + IPC + 前端接入 + 验收 |
| 依据 | CODE-REVIEW-PRINCIPLE（D1 单一职责、D2 无镜像、D4 边界、D6 契约、D11 原子性）；CODE-SPLIT-PRINCIPLE |
| 关联 | I84（配置基根与受管登记表，`RootScope::Config`）、I91（配置子目录 `CONF_SUBDIR`）、I75（启动期配置读盘）、I79（`stats_mode` 分档）、I81（可开目录判据）、I85（存储条目管理弹窗）、I77（`E19` 临时区范式）、I61 / I73（已归档） |
| 一句话 | 工具（扩展）的少量配置**不新开目录**，作为 `assistant-config` 的一个配置组 `ExtConf` 落成 `<config>/com.assistant/config/extensions.json`，复用配置层既有的原子写、加载策略、单文件登记与存储观测；**工具的业务数据仍由工具自己实现**（§3.4） |

**定位声明**：本文不为任何具体工具设计。文中 `serial-debug` / `timekeeper` 只作示例，不进入验收判据；任何工具——核心工具或可选特性工具——都以同一套接口接入，接入与否由工具自身决定（D11）。

---

## 1. 判定

| 编号 | 判定 |
|---|---|
| D1 | 不新增受管目录。扩展配置是**配置组**，落点由 `assistant-config` 的配置基根决定：`<config>/com.assistant/config/extensions.json`（配置基根下的 `config/` 子目录，见 I91） |
| D2 | 一个文件承载全部扩展配置：顶层键 = 扩展 id，值 = 该扩展的**不透明 JSON 对象**；应用不定义、不解析、不校验字段语义 |
| D3 | 应用只提供「配置组 + 三个窄命令 + 结构限额」，不镜像任何工具的配置结构，不为任何工具新增字段 |
| D4 | 明文 UTF-8 JSON，不加密、不混淆、不压缩 |
| D5 | 不建统一数据库、不建 KV 表：复用 `ConfGroup` 的整文件读写 |
| D6 | 登记为 `E20`：`scope: Config`、`coverage: SingleFile`、`stats_mode: Inline`、`risk: Forbidden`、`inventory: true`（§5） |
| D7 | 存储管理器不提供清空：`action: None` / `eligibility: NotEligible` / `reason: BusinessData`；重置入口在工具自身（§7.4） |
| D8 | 键校验是**结构**校验：`ext_id ∈ [a-z0-9-]{1,32}`，值必须是 JSON object，单值 ≤ 64 KiB，整文件 ≤ 512 KiB；超限硬拒绝，不截断 |
| D9 | 写入一律**原子替换**：复用 `assistant_config::atomic_write`（临时文件 + `rename`），读不加锁 |
| D10 | `ext_id` 取前端工具 id：核心工具在 `src/tools/<id>/meta.ts` 的 `id`（由 `src/tools/framework/registry.ts` glob `../*/meta.ts` 聚合），特性工具在 `src/features/<feature>/tool/meta.ts`（经 `src/features/aggregate.ts` 注入 `setFeatureTools`）；LLM 工具与 MCP 工具不属本单元（N9） |
| D11 | 接入是**工具自身的选择**：本规格不规定任何工具必须接入，也不承担任何工具既有存储的迁移（§7.3） |
| D12 | **数据存储不在本设施内**：记录 / 历史 / 索引 / 日志 / 大文件 / 二进制归工具自己的特性 crate（§3.4、N20） |
| D13 | 配置组**不进启动快照**：`BootConf` 不加载 `ExtConf`，只在工具读写时按需加载（§4.3） |
| D14 | 不复用 `patch_conf` 命令、不复用 `amend`、不注册 `conf_side_effects`：扩展键命名归工具，不能过前端 `patchToSnakeCase`；写入口是 `ExtConfStore`（§6.4） |

---

## 2. 现状（事实基线）

| 事实 | 位置 |
|---|---|
| 配置组契约：`ConfGroup`（`GROUP` / `LOG_TAG` / `FILE_NAME` / `LOAD_POLICY` + `load` / `save` / `amend` / `validate` / `adopt_legacy` / `migrate`） | `src-tauri/crates/assistant-config/src/conf_group.rs` |
| 配置组**无**整文件字节上界：4 个组的 `validate()` 全是字段语义（`opacity_percent` 范围、`renderer` 枚举、颜色格式、`language` 非空、`vault_*` 上界），没有一条是大小 | `app_conf.rs`、`orb_conf.rs`、`mascot_conf.rs`、`assistant-vault/src/conf.rs` |
| 写锁在**命令层**：`CONF_LOCK` 由 `patch_conf` / `update_app_conf` 持有；`apply_patch` 自身不加锁，正确性依赖「只有一个写入口」的约定（R0a 补组级 `lock_group` + `update_group`，§13.2） | `src-tauri/src/cmd/config.rs`、`conf_group.rs` |
| 装配契约 A8：每个 `impl ConfGroup` 必须有 `register_conf_applier::<T>` 注册（扫 `cmd/mod.rs` 与 `*_plugin.rs`），缺一即测试失败 | `src-tauri/tests/assembly_contract.rs` |
| 装配契约 A8 的另一半：`assistant-config/src/*_conf.rs` 的 `GROUP` 字面量必须与模块名逐字相等（`ext_conf` → `"ext"`） | `src-tauri/tests/assembly_contract.rs` |
| 配置基根：`dirs::config_dir()/com.assistant`，由 `json_config::get_conf_dir()` 独立解析（`AppDirs.config` 同值）；配置文件落在其下的 `config/` 子目录（`CONF_SUBDIR`，I91） | `json_config.rs`、`app_dirs/roots.rs`、`assistant_config/src/constant.rs` |
| 已有三个配置组：`AppConf`（`config.json`，`LenientWithMigrate`）、`OrbConf`（`orb-config.json`）、`MascotConf`（`mascot-config.json`），全部 `scope: Config` / `SingleFile` / `Inline` / `Forbidden` | `app_conf.rs`、`orb_conf.rs`、`mascot_conf.rs`、`app_dirs/registry.rs` |
| 特性自有配置组范式：`VaultConf` 在自己的 crate 里实现 `ConfGroup`，DTO 在该特性契约域；其配置条目 `E16` 由该 crate 在可选分区自述里登记（`storage_section.rs`），core 侧不持有其知识 | `assistant-vault/src/conf.rs`、`assistant-vault/src/storage_section.rs`、`app_dirs/registry.rs` |
| 配置基根的单文件采样已有现成函数 `sample_config_file(path)`（`fs_stats::file_stats` → `from_io`） | `cmd/storage/sample/rows.rs` |
| 采样分派把 `E15`/`E17`/`E18` 合并成一支（路径由 `managed_path_of` 拼出） | `cmd/storage/sample/collect.rs` |
| 原子写：`atomic_write` 用 `path.with_extension("tmp")` + `rename`；`load_conf` 首步 `recover_temp` 接管残留临时文件 | `atomic_write.rs`、`json_config.rs` |
| `sandbox_host_paths` 把除 `ToolScratch` 外的全部受管条目加入沙箱读拒绝列表 | `boot/build/tools.rs` |
| `MANAGED_ROOTS` 13 条、`EXPECTED_ENTRY_COUNT = 13`、`OWNER_DECLARED_SEGMENTS` 只放行 `CONF_SUBDIR`（`E15`/`E17`/`E18` 三条配置条目共享该首段） | `app_dirs/registry.rs` |
| `patch_conf` 的前端服务对 patch 键做 `patchToSnakeCase` | `src/services/settingService.ts` |
| 工具若需持久状态，现有唯一先例是 `window.localStorage`（键 `serial_debug.prefs`，且该键里同时混着配置与 `history` 发送记录）；localStorage 物理上落在 `E14`（WebView2 profile）内，而 `E14` 的资格判定（`webview_eligibility` + 静态 `RebuildCache` / `DerivedCache`）把整个 profile 判为可重建缓存 | `src/features/serial_debug/tool/localPrefs.ts`、`entries/decl.rs`、`entries/eligibility.rs` |
| 全仓无 `ext_conf` / `extensions.json` 代码（草案未实施） | — |

两条关键推论：

1. 工具配置既不是应用设置（应用不认识字段），也不该另立目录：它需要的「原子写 + 结构限额 + 观测 + 损坏不静默覆盖」这四件事，配置层已经全部具备，再开一条独立目录等于把同一套机制复制一遍（D2 / §3.2）。
2. 工具配置放 `localStorage` 会被判为「派生缓存、可回收」，用户清理 WebView 缓存即丢（§3.5）——这与具体是哪个工具无关。

---

## 3. 边界

### 3.1 与既有配置组的分工

| 配置组 | 文件 | 内容 | 谁读 | 写入口 |
|---|---|---|---|---|
| `AppConf`（`E15`） | `config.json` | 应用级设置（主题、语言、快捷键…） | 应用 | `patch_conf`（`group = "app"`） |
| `OrbConf`（`E17`） | `orb-config.json` | 悬浮球设置 | 应用 | `patch_conf`（`group = "orb"`） |
| `MascotConf`（`E18`） | `mascot-config.json` | 吉祥物设置 | 应用 | `patch_conf`（`group = "mascot"`） |
| `ExtConf`（`E20`，本文） | `extensions.json` | **扩展（工具）自有的少量配置**，应用不认识 | 各工具 | `get_ext_conf` / `set_ext_conf` / `delete_ext_conf` |
| 工具业务数据（**不在本单元**） | 工具自定 | 记录 / 历史 / 索引 / 日志 / 大文件 | 工具 | 工具自身的特性 crate（§3.4） |

分工判据是**谁认识字段**：应用认识 → 应用配置组；只有工具认识 → `ExtConf` 里的一个不透明子对象；是数据而非配置 → 工具自建。

### 3.2 文件形态

```text
<config>/com.assistant/          # 配置基根（RootScope::Config）
  config/                        # CONF_SUBDIR（I91）
    config.json                  # E15 AppConf
    orb-config.json              # E17 OrbConf
    mascot-config.json           # E18 MascotConf
    extensions.json              # E20 ExtConf（本文）
```

```json
{
  "serial-debug": {
    "baudRate": 115200,
    "autoConnect": true,
    "lineEnding": "LF"
  },
  "timekeeper": {
    "defaultDurationMinutes": 25,
    "soundOn": false
  }
}
```

- 顶层是**一个对象**，键是扩展 id，值是扩展自有的任意 JSON 对象；应用不规定键名、不规定层级、不规定版本。
- 顶层键集合由扩展 id 决定，不由文件名决定：**没有路径拼接，因此不存在路径穿越**（这是相对「一扩展一文件」方案最直接的安全收益，§3.3）。
- 空态即 `{}`：一个扩展都没接入时，文件内容就是空对象。

### 3.3 为什么是「一个文件」而不是「一扩展一文件」

| 方案 | 问题 |
|---|---|
| 一扩展一文件（`ext-<id>.json`） | ① 文件名由 id 拼出，必须重做路径校验（保留设备名、分隔符、`..`、大小写）；② `ConfGroup::FILE_NAME` 是 `&'static str` 常量，动态文件名只能绕开 `ConfGroup`，等于自建第二套 load/save；③ 每个文件都要一条登记条目，`MANAGED_ROOTS` 随工具数增长；④ 存储页会出现 N 行「某工具配置」 |
| 一个文件 + 顶层键 | ① 零路径拼接，键只做结构校验；② 一个 `ConfGroup`、一条登记、一行存储页；③ 复用全部既有机制；④ 代价是「写一个扩展会重写整文件」——见下 |

写放大评估：整文件上界 512 KiB、写入时机是「用户点保存」，写一次的成本是「序列化 ≤512 KiB + 一次 `rename`」，量级与 `patch_conf` 写 `config.json` 同阶。**不做 per-ext 文件分割**正是为了避免为这个可忽略的成本引入路径与登记的全部复杂度（N17）。

### 3.4 为什么不做「数据存储」（本规格的核心收窄）

1. **形态不同**。配置是「小、整体读改写、需要时全量载入」；数据是「大、追加、按时间或键检索、分页、去重、建索引」。用整文件读写承载数据，工具要么整份重写（写放大），要么在键名里自己编码分片——两者都是坏设计。
2. **语义归属不同**。配置语义是「用户偏好」，应用可以不理解；数据语义含**保留期、孤儿判定、排序键、去重键、迁移规则**，只有工具知道。应用一旦承载，就必须提供 TTL / 索引 / 分页 / 迁移，等价于镜像 schema（违反 D3）。
3. **限额形态不同**。配置可以硬限额（64 KiB / 512 KiB）且不伤真实用例；数据不能限额——一旦限额，工具只能切碎或另存，「限额」就变成产品约束。
4. **自建方式明确**。需要数据存储的工具在**自己的特性 crate** 内定义配置组、目录与命令，可选登记为受管条目并由该 crate 自述 owner 段——`assistant-vault` 就是现成先例（`VaultConf` + 自述的 `E16` 配置条目）。保留策略、索引形态、清理时机全部归工具；本规格不提供、不登记、不代为清理（N20）。
5. **兜底**。若工具仍把记录塞进 `extensions.json`，那是滥用而非本规格的用法：单值 64 KiB + 整文件 512 KiB 的限额会让它很快撞墙（D8 硬拒绝），而不是被默许成「数据仓」。

### 3.5 为什么不用 `localStorage`

`E14`（WebView2 profile）的静态声明是 `RebuildCache` / `DerivedCache`，动态判据 `webview_eligibility` 也按「profile 由 WebView2 持有、可重建」定档；而 localStorage 就存放在该 profile 内（`EBWebView/Default/Local Storage`）。用户清理 WebView 缓存 = 连工具配置一起丢，且无法只保护工具配置（它与浏览器缓存同一条目）。数据分类错误只能靠「换落点」解决——落到配置基根后，`E20` 是 `Forbidden`，存储管理器不提供任何清理（D7）。

### 3.6 与配置子目录（I91）的关系

I91 把三条配置条目统一收进配置基根下的 `config/` 子目录，因此 `E20` 的落点也是 `config/extensions.json`，与它们同目录。要点：

- `config/` 是**单文件条目的共享首段**，不是「目录型 Config 条目」：`E20` 仍是 `coverage: SingleFile`，`openable` 仍派生为 `false`。首层扫描把整个 `config/` 归成一个 `declared` 节点，对账由三条（收拢后为四条）视图的声明值累加得到，不新增 `Config + 非 SingleFile` 组合（N16）。
- 首段名由 `assistant-config` 的 `CONF_SUBDIR` 持有，登记行写成 `segments: &[CONF_SUBDIR, <ExtConf as ConfGroup>::FILE_NAME]`，`OWNER_DECLARED_SEGMENTS` 无需为 `E20` 追加任何条目（`CONF_SUBDIR` 已在放行名单里）。

---

## 4. 配置组 `ExtConf`

### 4.1 结构体与契约实现

新增 `src-tauri/crates/assistant-config/src/ext_conf.rs`，`lib.rs` 加 `pub mod ext_conf;`。

```rust
use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 扩展配置：顶层键 = 扩展 id，值 = 该扩展自有的不透明 JSON 对象。
///
/// `serde(transparent)` 让磁盘与 wire 形态都是「一个对象」，不额外包一层字段名；
/// `BTreeMap` 保证键序稳定，使 `save_json_config` 的 `to_string_pretty` 输出可 diff。
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(transparent)]
pub struct ExtConf(pub BTreeMap<String, Value>);

impl ConfGroup for ExtConf {
    const GROUP: &'static str = "ext";
    const LOG_TAG: &'static str = "ExtConf";
    const FILE_NAME: &'static str = "extensions.json";
    const LOAD_POLICY: LoadPolicy = LoadPolicy::Strict;

    /// 整文件序列化后的字节上界；由机制在加载与写回两处执行（§13.1）。
    const MAX_BYTES: Option<u64> = Some(512 * 1024);
}
```

- `get_conf_dir()` 不覆写：沿用 `ConfGroup` 默认的配置子目录（`dirs::config_dir()/com.assistant/config`，与 `AppConf` 同源，D1 / I91）。
- 不需要 `conf_group_shims!`：该宏只为「迁移前已有固有方法」的调用点保持零改动（`AppConf` 等），`ExtConf` 是新组，无历史调用点。
- `LOAD_POLICY = Strict`：文件损坏时**报错且不写回**（`load_json_config_strict` 的既有语义）。理由：这是一份「所有扩展共用」的文件，宽松回退会在一次解析失败时把全部工具的配置改写成 `{}`——静默抹掉用户数据比报错严重得多。
- `migrate()` 不实现（无版本、无字段改名）。
- `adopt_legacy()` 不实现（无旧位置）。
- `validate()` 不实现：本组没有字段语义可校验（键与值的合法性属于**写入契约**，§4.5）；整文件上界由 `MAX_BYTES` 交给机制执行（§13.1）。
- `amend()` 不用于本组：写入口是 `ExtConfStore`（§4.4），不经 `apply_patch`（理由见 §6.4 的函数层三条）。

### 4.2 为什么 `Strict` 而 `AppConf` 是 `LenientWithMigrate`

`AppConf` 是应用自己的配置，损坏时回落默认值可由用户在设置页重新调好；`ExtConf` 是 N 个工具共用的一份文件，应用**没有 UI 能重建**其中任何内容。因此策略取「失败可见、不覆盖」（D6 契约精神 / CODE-REVIEW D13 失败可见）。

### 4.3 不进启动快照

`boot/conf.rs` 的 `BootConf` 只加载 `app` 与 `orb`；`ExtConf` 不加入：

1. 启动期不需要任何扩展配置（没有任何工具在启动阶段读它）；
2. 把一份「工具数 × 配置大小」的解析放进启动路径，等于给启动时间加一个与用户实际使用无关的项；
3. 少一处启动失败面（`BootConf::load_all` 的失败会进降档清单）。

代价：每个工具的首次读会付一次 `load`（读 + 解析 ≤512 KiB），可忽略。

### 4.4 读写入口 `ExtConfStore`

同文件内提供唯一写入口；锁与 `load → 改 → validate → save` 这个复合动作由 `assistant-config` 的 `update_group`（§13.2）提供，不在本组重复实现：

```rust
pub struct ExtConfStore;

impl ExtConfStore {
    pub fn get(&self, ext_id: &str) -> Result<Option<Value>, ExtConfError>;
    pub fn set(&self, ext_id: &str, value: Value) -> Result<(), ExtConfError>;
    pub fn delete(&self, ext_id: &str) -> Result<bool, ExtConfError>;
}
```

固定流程（`set` / `delete` 相同）：

```text
校验 ext_id / value（§4.5）              # 不可信输入，先于任何读盘
-> update_group::<ExtConf, _>(|conf| {    # 内部：lock_group -> load(Strict) -> 闭包 -> validate -> save
     conf.0.insert(ext_id, value)         # 或 conf.0.remove(ext_id)
     Ok(((), true))                       # 第二个 bool = 是否写回
   })
```

- `load_conf` 在文件缺失时落空对象并返回（既有行为，与 `E15` 同款）；`Strict` 由 `ExtConf::LOAD_POLICY` 决定。
- 写回由 `update_group` 统一执行 `validate()` + `save()`；`save_to` 再执行 `MAX_BYTES` 检查（§13.1），所以即使有绕过 `update_group` 的直接 `save()` 也逃不掉上界。
- `get` 不加锁（`rename` 保证读不到半写文件）；`get` 不写盘（除 `load_conf` 的「文件缺失 → 落 `{}`」既有行为，与 `E15` 同款）。
- `delete` 对不存在的键返回 `false` 且**不写盘**：闭包返回 `(false, false)`，`update_group` 据此跳过 `save()`（避免无意义的重写）。
- 锁粒度是「一个文件一把锁」（`lock_group::<ExtConf>()`），不做 per-ext 锁：写入时机是用户点保存，争用可忽略（OQ2 已定）。
- 错误归类：`update_group` 把 `load` 的 `Box<dyn Error>` 按能否 `downcast_ref::<std::io::Error>()` 分成 `Io` 与 `Corrupt`（`load_json_config_strict` 的解析失败是 `String` 转来的错误，不是 `io::Error`），把闭包与 `validate()` 的拒绝归为 `Rejected`；`set` / `delete` 再映射到 §4.7 的六个变体（`ExtConf` 的 `Rejected` 只可能来自整文件上界，即 `TotalTooLarge`）。因此不需要为区分错误而绕开 `load_conf` 另写一套读盘逻辑。
- 不需要 `spawn_blocking` 之外的并发控制：命令层把 `set` / `delete` 放进 `tauri::async_runtime::spawn_blocking`（与其它读盘命令同款），锁在阻塞线程内获取。

### 4.5 校验分工

| 时机 | 校验内容 | 依据 |
|---|---|---|
| `set` / `delete` 入参 | `ext_id`：`1..=32` 字符、`[a-z0-9-]`、不以 `-` 开头或结尾；`value`：必须是 `Value::Object`；单值序列化后 ≤ 64 KiB | 键来自 webview，必须视为不可信输入（D8） |
| 机制层（`MAX_BYTES`，`load_conf` + `save_to`） | 整文件序列化后 ≤ 512 KiB | 同时覆盖「加载」与「写回」两个入口，防止手改出超大文件或工具累计越界（§13.1） |
| `ConfGroup::validate()` | 不实现 | `ExtConf` 无字段语义；总量检查放这里会被任何覆写 `validate()` 的组连带覆盖，故归机制层 |
| 加载期（`Strict`） | JSON 可解析 + 上述总量上界 | 不校验键的字符集：手改出一个非法键只影响该键的**后续写入**（写入口会拒绝），不该让整份文件加载失败而波及其它工具 |

总量上界刻意放在**机制层**而不是 `validate()`：一是 `validate()` 会被组覆写（现有 4 组都覆写），总量检查放进去就跟着被覆盖掉；二是它要同时覆盖「加载」与「写回」，机制层的两个执行点天然满足。键名合法性仍属「写入契约」，不进加载校验：把它塞进加载会让一个手改坏键拖垮全部扩展。写入口的拒绝是**硬拒绝**（INV7），不截断、不静默丢弃。

代价要说清：`Strict` 下加载期也执行上界检查，所以用户把一个 >512 KiB 的 `extensions.json` 手工塞进来，会让**所有**扩展的读都失败（与文件损坏同处理）。这是刻意的取舍——文件已经越界，此时「部分可用」只会掩盖问题；用户删掉或缩小该文件即恢复。

### 4.6 限额

| 限额 | 值 | 依据 |
|---|---|---|
| 单扩展对象 | 64 KiB（序列化后） | 配置是整体读入内存的声明式对象；更大的内容不是配置（§3.4） |
| 整文件 | 512 KiB | 8 个满额扩展 ≈ 全量上限；同时给出 `stats` 与写放大上界 |
| `ext_id` | 32 字符 | 命名空间键的稳定上界；现有工具 id 最长 23（`base64-string-converter`） |
| 顶层键数 | 不单独限制 | 由整文件上界覆盖；不引入第二份判据（N18） |

### 4.7 错误

```rust
pub enum ExtConfError {
    InvalidExtId(String),
    ValueNotObject,
    ValueTooLarge { limit: u64, actual: u64 },
    TotalTooLarge { limit: u64, actual: u64 },
    Corrupt(String),
    Io(String),
}
```

wire 映射：命令返回 `Result<T, String>`，字符串为 `"<code>: <detail>"`（如 `"value_not_object: ext config must be a JSON object"`）。前端只按前缀分流（`invalid_id` / `not_object` / `too_large` / `corrupt` / `io`），详情进日志，不解析。

---

## 5. 目录登记 `E20`

### 5.1 枚举与常量

`dir_name.rs` **不加常量**：子目录首段由 `assistant-config` 的 `CONF_SUBDIR` 持有，文件名由 owner crate 自述（`<ExtConf as ConfGroup>::FILE_NAME`），与 `E15`/`E17`/`E18` 同款（`OWNER_DECLARED_SEGMENTS`）。

```rust
// src-tauri/src/app_dirs/registry.rs
pub enum CoreEntry {
    // ...
    /// `E20`（扩展配置 `extensions.json`，本文 §4）
    ExtConf,
}
// ALL 末尾追加 Self::ExtConf
// id(): Self::ExtConf => "E20"
const EXPECTED_ENTRY_COUNT: usize = 14;
// 不变：只放行配置子目录首段，`E20` 与三条既有配置条目共享它
pub const OWNER_DECLARED_SEGMENTS: &[&str] = &[CONF_SUBDIR];
```

`roots.rs` **不改**：`managed_path_of(CoreEntry::ExtConf)` 已能按 `scope: Config` + `segments` 拼出路径。

### 5.2 登记行

```rust
ManagedRoot {
    entry: CoreEntry::ExtConf,
    key: "config/extensions.json",
    scope: RootScope::Config,
    segments: &[CONF_SUBDIR, <ExtConf as ConfGroup>::FILE_NAME],
    coverage: RootCoverage::SingleFile,
    owner: "ExtConf",
    stats_mode: StatsMode::Inline,
    risk: RiskTier::Forbidden,
    inventory: true,
}
```

### 5.3 字段取值理由

| 字段 | 取值 | 理由 |
|---|---|---|
| `scope` | `Config` | 与 `E15`/`E17`/`E18` 同基根；配置是用户产出，应随应用配置一起备份 / 迁移 |
| `coverage` | `SingleFile` | 一个文件；同时使 `openable` 派生为 `false`（I81 判据），存储页不出现「打开目录」——与三条既有配置条目一致 |
| `stats_mode` | `Inline` | 单文件 `metadata`，微秒级；与 `E15`/`E17`/`E18` 同构（`sample_config_file` 一个函数即可） |
| `risk` | `Forbidden` | 用户数据，存储管理器不得提供任何自动或手动回收（D7） |
| `inventory` | `true` | 路径唯一、登记与扫描同源；不计入对账会落入「未认领余量」 |
| `owner` | `"ExtConf"` | 与 `E15` 的 `"AppConf"` 同款展示标签，且本条目有同名真实所有者 |

### 5.4 穷尽 match 补齐清单（由编译器点名）

| 文件 | 改法 |
|---|---|
| `src-tauri/src/cmd/storage/entries/decl.rs` | `static_for` 把 `ExtConf` 并入配置组分支（`action: None` / `NotEligible` / `BusinessData` / 默认 policy / `auto_active: false` / `counts_self_logs: false`）；既有 `note`「配置文件承载用户设置，只展示占用，不提供清理入口」已覆盖本条目，不新增文案 |
| `src-tauri/src/cmd/storage/entries/eligibility.rs` | `eligibility_for` 的 `dynamic` 分支把 `ExtConf` 并入「其余 core 条目 → `None`」那组（无动态资格） |
| `src-tauri/src/cmd/storage/reclaim/execute.rs` | `executor_action` 返回 `None`（并入 `Config \| OrbConfig \| MascotConfig` 那支）；`execute` 的 match 并入「无执行器 → `NotEligible`」那支 |
| `src-tauri/src/cmd/storage/sample/collect.rs` | 现场采样分派的 `Some(core @ (CoreEntry::Config \| CoreEntry::OrbConfig \| CoreEntry::MascotConfig))` 分支追加 `\| CoreEntry::ExtConf`（同一支，路径由 `managed_path_of(core)` 拼出，复用 `sample_config_file`） |
| `src-tauri/src/cmd/storage/sample/cache.rs` | `sample_core` 的同一个 or-pattern 追加 `\| CoreEntry::ExtConf`（后台补算路径与现场采样必须同源，否则缓存值与现场值会分叉） |
| `src/settings/pages/storage/lexicon.ts` | `ENTRY_NAME_KEYS` 加 `"config/extensions.json": "settings.storage.entries.names.extensions_json"`（键即登记表 `key`，与 `config/config.json` / `config/orb-config.json` / `config/mascot-config.json` 同形） |
| `src/i18n/locales/zh-CN.json`、`en-US.json` | `names.extensions_json`（「扩展配置」/「Extension config」） |

**不需要改**：`open_dir.rs`（`SingleFile` 不可开，无 key 需要登记）、`boot/build/tools.rs`（`MANAGED_ROOTS` 循环自动纳入沙箱读拒绝）、`boot/resources.rs` / `boot/access.rs`（无全局资源句柄：采样只读文件元数据，与 `E15` 一致）。

### 5.5 自动获得、无需改代码的两个既有行为

- **沙箱读拒绝**：`sandbox_host_paths` 遍历 `MANAGED_ROOTS`（`ToolScratch` 除外）逐项枚举，`E20` 自动进入拒绝列表；且该函数「不存在的项不加入、禁止创建」，所以只在 `extensions.json` 已存在时生效。即 **LLM 工具读不到扩展配置**——这是预期（配置常含令牌、账号名），不要在该函数里特判（N14）。
- **对账与分类**：登记即进入余量对账；`extensions.json` 不再作为「未认领余量」出现。

---

## 6. IPC

### 6.1 命令表

| 命令 | 入参 | 出参 | 语义 |
|---|---|---|---|
| `get_ext_conf` | `extId` | `ExtConfEntryDto \| null` | 不存在 → `null`（不报错） |
| `set_ext_conf` | `entry: ExtConfEntryDto` | `null` | 整体替换该扩展对象，原子落盘 |
| `delete_ext_conf` | `extId` | `bool` | 不存在 → `false`；重置为默认时用 |

### 6.2 DTO

`src-tauri/crates/assistant-protocol/src/ext_conf.rs`：

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExtConfEntryDto {
    pub ext_id: String,
    #[ts(type = "unknown")]
    pub value: serde_json::Value,
}
```

- `#[ts(type = "unknown")]` 与 `MessageToolCallDto::arguments` / `OsToolExecRequestDto::params` 同款：值是开放集合，前端不窄化，由工具自己的 `parse` 兜底（§7.2）。
- 输出 `Option` 不加 `skip_serializing_if`（键恒在、值 `null`）；输入 DTO 加 `deny_unknown_fields`。
- 无版本字段：格式归工具，应用不引入 schema（N4）。
- 放 `assistant-protocol` 自己的领域模块（同 `serial_debug.rs` / `orb.rs`），不在 core 里另开 DTO 域。
- 注册三处（缺一即编译或测试失败）：`assistant-protocol/src/lib.rs` 加 `pub mod ext_conf;` + `pub use ext_conf::*;`；`assistant-protocol/tests/protocol_bindings.rs` 的 `use` 列表加 `ExtConfEntryDto`，`declarations` 数组加 `ExtConfEntryDto::decl(&cfg)`——该测试会枚举 `src/` 下所有带 `#[derive(..., TS)]` 的结构体并与 `declarations` 做差集，漏注册直接 panic。
- 然后跑 `npm run contract:gen`（= `contract:gen:vault` + `contract:gen:rust` + `contract:gen:features`，Rust 侧 6 个契约测试由 `:rust` 一次跑完）。

### 6.3 注册

- `src-tauri/src/cmd/ext_conf.rs`：3 个 `#[command]`，内部调 `ExtConfStore`，`spawn_blocking` 包裹磁盘读写。
- `src-tauri/src/cmd/mod.rs`：`mod ext_conf; pub use ext_conf::*;`；并 `register_conf_applier::<ExtConf>(reject_ext_patch)` —— 装配契约 A8 要求每个 `impl ConfGroup` 都有 applier 注册，`ExtConf` 不能例外。该 applier **恒返回错误**（`"ext config must be written via set_ext_conf"`），使 `patch_conf(group = "ext")` 得到明确拒绝而不是「未知配置组」。这是结构对账的要求，**不是写入通道**（D14 / N21）。
- `src-tauri/src/ipc.rs`：`generate_handler!` 追加 3 行。
- 跑 `npm run contract:gen`：从 `ipc.rs` 重生成 `src/types/commands.contract.ts`（core 组）与 `protocol.contract.ts`。**不手改**生成物。
- 前端服务必须用**字面量**命令名调用（`tauriInvoke("set_ext_conf", …)`）：`src/services/__tests__/commandNames.test.ts` 对「前端 invoke 字面量 ↔ `commands.contract.ts`」做双向差集。

### 6.4 为什么不复用 `patch_conf` / `amend`

分两层，否决理由不同。**命令层**与**函数层**要分开说：前者是「应用设置入口」，后者是「合并实现」；把两者的缺点混在一起，会让「`amend` 其实可以用」这个误判成立。

**命令层 `patch_conf`（`cmd/config.rs`）——四条**

| 原因 | 说明 |
|---|---|
| 键命名归工具 | `settingService.patchConf` 对 patch 键做 `patchToSnakeCase`；扩展配置的键（如 `baudRate`）由工具定义，被转成 `baud_rate` 就是静默改语义 |
| 无删除语义 | `patch_conf` 只能覆盖，没有删除路径；而「重置为默认」必须能删键 |
| 与副作用语义混淆 | `patch_conf` 按 `group` 分派到 `conf_side_effects`（应用级副作用，如重注册快捷键）；扩展配置无任何应用级副作用，挂在同一张表里会诱导后续误加 |
| 无 per-ext 限额 | `patch_conf` 只走 `validate()`；扩展需要「单值 64 KiB」这一层，写入口必须能按值拒绝并报出实际大小 |

**函数层 `ConfGroup::amend`（`apply_patch` 的合并步）——三条**

| 原因 | 说明 |
|---|---|
| 粒度等价、却带「部分更新」的误用面 | `amend_json_config` 是**顶层浅合并**（`BTreeMap::extend`），嵌套对象整体替换。对 `ExtConf`（顶层键 = extId）而言，它的粒度恰好等于 `set` 的「整体替换该扩展」；工具若按「只发改动字段」的直觉只发 `{"baudRate": 9600}`，同对象里的其它字段会被静默抹掉。`set` 的契约名就叫整体替换，没有这个误用面 |
| 无删除语义 | `extend` 只能覆盖，删不掉顶层键；传 `null` 也不行（值是 object，`null` 违反 D8） |
| 无单值限额挂点 | `amend` 只调 `validate()`，且返回 `Result<Self, String>`，没有位置携带「实际字节数」；单值限额只能在命令层前置检查，于是校验与写入口分离 |

两条实现代价（不足以单独否决，但合起来说明没必要）：`amend_json_config` 是 `to_value → from_value → to_string_pretty → serde_ignored` 四趟，`set` 只有落盘那一趟；`serde_ignored` 的未知键检查对 `BTreeMap<String, Value>` 恒不触发（所有键都会被消费），在这里是纯负重。

**锁不再是 `amend` 的缺点**：§13.2 的 `update_group` 自带组级写锁，强行用 `amend` 包一层也不会丢更新。所以「`amend` 无锁」不构成本组的论证——真正的理由只有上面七条。

---

## 7. 前端接入

### 7.1 `src/services/desktop/extConfService.ts`

```ts
getExtConf(extId: string): Promise<ExtConfEntry | null>;
setExtConf(entry: ExtConfEntry): Promise<void>;
deleteExtConf(extId: string): Promise<boolean>;
```

- 内部用 `tauriInvoke`，**不做键名转换**（键归工具）。
- 错误按 §4.7 的前缀转成 `ExtConfError`（`invalidId` / `notObject` / `tooLarge` / `corrupt` / `io`），供工具展示。
- `ExtConfEntry = { extId: string; value: unknown }`，与生成的 `ExtConfEntryDto` 对齐；`value` 的类型收窄由工具负责。

### 7.2 `src/tools/framework/toolConfig.ts`

```ts
export interface ToolConfig<T> {
  load(): Promise<T>;
  save(value: T): Promise<void>;
  reset(): Promise<void>;
}

export function defineToolConfig<T>(
  extId: string,
  defaults: T,
  parse: (raw: unknown) => T,
): ToolConfig<T>;
```

- **便利层，不是契约**：需要非 JSON 形态的工具直接调 `extConfService`（值仍必须是 JSON 对象，D8）。
- `load`：`getExtConf` 为 `null` → 返回 `defaults`（不写盘）；`parse` 抛错 → 返回 `defaults` 并 `log.warn`，**不删除**已存值（留给用户与开发者排查，OQ3）。
- `save`：`setExtConf({ extId, value })`；非对象值在服务层前置拒绝并抛给工具（不静默包装）。
- `reset`：`deleteExtConf(extId)` + 本地回落到 `defaults`。因为「一个扩展 = 一个顶层键」，删这个键只影响本工具，**不会**波及其它工具。
- `parse` 必须做兜底（缺字段补默认、类型不符回落），因为文件可被用户手工编辑。
- **不提供「集合 / 列表 / 分页 / 查询」类 API**：工具要存记录时走自建存储（§3.4 / N20），而不是在本层堆一层伪数据库。

### 7.3 接入与旧存储迁移

- 接入与否、何时接入，由工具自身决定（D11）；本规格只提供设施，不排期任何工具的改造。
- 若工具已有旧存储（例如 `localStorage` 键），迁移归该工具：判据自定（推荐「`getExtConf` 为 `null` + 旧键存在」的幂等判据），迁移成功后删除旧键，**不留双写**；迁移失败保留旧键并照常使用。
- 迁移只搬**配置**；若旧存储混有业务数据，数据部分由工具迁到自建存储，不进 `extensions.json`（§3.4）。
- 应用不提供迁移命令、不登记迁移状态、不为任何工具保留旧键白名单（N10）。

### 7.4 清除入口

- 重置入口在工具自身页面（调 `reset()`）；文案与位置由工具决定。
- 不给存储管理器加按钮（D7）；不给「全局清空扩展配置」入口——一个工具的入口不该有删掉全部工具配置的破坏力（N7）。

---

## 8. 存储管理器表现

| 面 | 表现 |
|---|---|
| 观测 | 「扩展配置」行显示 `extensions.json` 的字节与时间（`Inline` 现场 `metadata`） |
| 回收 | `action: None` / `eligibility: NotEligible` / `reason: BusinessData`；弹窗只显示原因，无清理按钮 |
| 打开目录 | `canOpenDir: false`（`SingleFile` 派生，与 `E15`/`E17`/`E18` 一致） |
| 文件浏览 | 不做（N19）：只显示汇总占用，不列扩展、不编辑、不支持单键删除 |
| i18n | 名称键 `settings.storage.entries.names.extensions_json`；原因复用既有 `reason.businessData` |

---

## 9. 与可选特性构建

- `ExtConf` 结构体、`E20` 登记、三个命令**全部无条件编译**。
- 可选特性工具（如 `serial_debug`、`timekeeper`）由各自的 `#[cfg(feature = ...)]`（后端）与前端特性注册表门控。特性关闭时：其顶层键为空或不存在、`E20` 仍正常显示、三个命令仍存在但可能无消费者。
- 禁止把 `ext_conf` 命令放进任何特性的 `#[cfg]`：否则前端在关闭该特性的构建里调用会得到「命令不存在」，而注册表已在编译期剔除该工具——两侧本不需要耦合（D11）。

---

## 10. 不变量

| 编号 | 不变量 |
|---|---|
| INV1 | 落点唯一：`<config>/com.assistant/config/extensions.json`；无配置项、无重定位、无第二个活动根 |
| INV2 | 无路径拼接：键只做字符集校验，不参与路径构造，因此不存在穿越面 |
| INV3 | 工具自治：应用不解析、不校验、不迁移任何扩展配置的字段语义，也不为任何扩展保留字段 |
| INV4 | 明文：不加密、不混淆、不压缩 |
| INV5 | 不可回收：`E20` 的 `action` 恒为 `None`；存储管理器不得删除扩展配置；删除只由工具自身触发 |
| INV6 | 原子写：任何写入要么完整生效、要么完全不变（`atomic_write` + `rename`） |
| INV7 | 限额硬拒绝：超限返回错误，不截断、不静默丢弃 |
| INV8 | 登记一致：`CoreEntry::ALL` 含 `ExtConf`、`MANAGED_ROOTS` 含 `E20`（`key = "config/extensions.json"`、首段为 `CONF_SUBDIR`）、`EXPECTED_ENTRY_COUNT == 14`、`OWNER_DECLARED_SEGMENTS == &[CONF_SUBDIR]`（无需追加），V19 自检通过 |
| INV9 | 非目标封闭：§11 的 N1–N22 是**约定不做**的清单；任何一项要变成「做」必须同时改 §11 与本节 |
| INV10 | 写入串行：`set` / `delete` 经 `update_group::<ExtConf>` 取组级写锁（§13.2），与其它配置组互不阻塞；`get` 不加锁（读不到半写文件） |
| INV11 | 不静默覆盖：损坏的 `extensions.json` 不写回（`Strict`），错误可见 |
| INV12 | 启动无关：`BootConf` 不加载 `ExtConf`，启动耗时不随工具数增长 |
| INV13 | 配置专用：只承载可整体读写的小配置；单值 64 KiB + 整文件 512 KiB 是「不数据化」的结构兜底，任何放宽都要同时改 §3.4、§4.6 与 §11（N20） |
| INV14 | 限额在机制层执行：整文件上界由 `MAX_BYTES` 在 `load_conf` 与 `save_to` 两处统一检查，不依赖任何组的 `validate()` 覆写；新增组只声明常量 |

---

## 11. 不做（非目标清单）

本表是负向契约：下列能力被明确排除。新增任何一项都要同时改本节与 §10 的 INV9。

| 编号 | 不做 | 原因 | 强制方式 |
|---|---|---|---|
| N1 | 独立受管目录（`tool-config` / `tool-data` 之类） | §3.2（同一套机制不复制第二遍） | 无 `dir_name` 常量、无 `E` 目录条目；落点由配置基根决定 |
| N2 | 根目录可重定位 / 多活动根 | 观测与对账会失效（登记路径 ≠ 扫描路径） | 无 API、无配置字段；`ConfGroup::get_conf_dir` 不覆写 |
| N3 | 统一数据库 / KV 表 | schema 镜像 | 无依赖：`assistant-config` 不引入 SQLite |
| N4 | 加密 / 混淆 / 压缩 | 固定密钥是安全剧场，格式冻结成本高 | 明文 JSON，无 cipher / 压缩开关 |
| N5 | 内容 schema、版本字段、字段校验 | 格式归工具（D2/D3） | `Value` 透传；无校验器、无版本字段 |
| N6 | 保留策略（TTL / 自动清理 / 孤儿判定） | 配置生命周期归工具 | `action: None`、`risk: Forbidden`、无定时任务 |
| N7 | 存储管理器清空 / 全局清空 | 一个工具的入口不该有全库破坏力 | `executor_action` 返回 `None`；`eligibility: NotEligible` |
| N8 | 跨扩展读取 / 跨扩展写入校验 | 隔离是命名约定 | API 只有单个 `extId` 参数；**注意**：前端同进程内无法校验调用者身份，隔离不构成权限边界（见 N12） |
| N9 | MCP 工具 / LLM 工具命名空间 | LLM 工具输出归 `E3`（含保留期与重读语义） | 白名单只认工具注册表 `id`；MCP 工具名不满足 `[a-z0-9-]` 且无注册表条目 |
| N10 | 版本迁移 / 旧键白名单 / 迁移状态登记 | 迁移责任归工具（§7.3） | 无迁移命令、无迁移字段 |
| N11 | 前端直接文件系统访问 | 绕过校验等于没有校验 | 无「返回路径」命令；不加 fs 插件；不扩 `assetProtocol` 作用域 |
| N12 | 调用者身份鉴权（哪个工具写了哪个键） | 所有工具在同一 webview 进程，后端无从得知调用者 | 明确不做；键名隔离只是命名纪律，文档不得把它写成安全边界 |
| N13 | 可回收量（`reclaimable`） | 不可回收就不该有「可回收多少」 | 采样只给字节与时间，`reclaimable = None` |
| N14 | 放开沙箱读 | 配置常含令牌 / 账号名；LLM 工具不需要读 | 不特判 `sandbox_host_paths`，自动进入拒绝列表（§5.5） |
| N15 | 启动期预加载扩展配置 | INV12（启动耗时不随工具数增长） | `BootConf` 不含 `ExtConf` |
| N16 | 目录型 `Config` 条目（`Config + 非 SingleFile`） | §3.6（`config/` 只是单文件条目的共享首段，不是目录型条目） | `E20` 仍为 `SingleFile`；无 `Config + 非 SingleFile` 组合 |
| N17 | 一扩展一文件 / per-ext 文件分割 | §3.3（路径校验、动态 `FILE_NAME`、登记条目随工具数增长） | `FILE_NAME` 单常量；键在 JSON 内 |
| N18 | 顶层键数上限 / 单扩展累计字节 | 整文件上界已覆盖，第二份判据只会漂移 | 只有两个限额：单值 64 KiB、整文件 512 KiB |
| N19 | 存储页文件浏览 / 编辑 / 单键删除 | 本设施不是文件管理器；越界入口会绕开工具语义 | 弹窗只显示原因；无列键命令 |
| N20 | **数据存储**（记录 / 历史 / 索引 / 日志 / 大文件 / 二进制） | §3.4（语义与保留策略只有工具知道；限额形态不同） | 单值 64 KiB + 整文件 512 KiB；无索引 / 分页 / 追加 / 按键查询 API；工具需在自己的特性 crate 自建（D12） |
| N21 | 复用 `patch_conf` 或 `amend` 写入扩展配置 | §6.4（命令层：snake_case 改语义、无删除、副作用表混淆、无 per-ext 限额；函数层：浅合并误用面、无删除、无限额挂点） | 三个独立命令走 `update_group`；`conf_side_effects` 里的 `"ext"` 条目恒拒绝（A8 结构要求，不是写入通道） |
| N22 | 二进制经 IPC 传输 | 单次 JSON 往返承载字节成本高；配置可自行编码 | wire 只有 `value: unknown`（JSON）；无 base64 / 二进制命令 |

---

## 12. 已否决的旧草案

| 编号 | 方案 | 拒绝理由 |
|---|---|---|
| X1 | v3 的 `tool-data` 通用数据存储目录（256 KiB / 256 文件 / 多段路径） | §3.4：数据语义与保留策略归工具，限额形态不同；整文件读写承载数据必然写放大 |
| X2 | v4 的 `tool-config` 独立配置目录（`E20` 目录型条目，单层文件，64 KiB / 16 文件） | §3.2：机制与配置层完全重合，等于复制第二套原子写 + 观测；且为「一工具多文件」引入了路径校验、目录型条目、per-tool 命名空间三份复杂度。**取代它的是本 v5 的配置组 `ExtConf`** |
| X3 | 一扩展一文件（`ext-<id>.json`） | §3.3 |
| X4 | 可重定位根目录 / SQLCipher 混淆 / 统一 KV 表（早期草案） | §3.4；见 N2 / N4 / N3 |
| X5 | 继续用 `localStorage` | 被 `E14` 判为派生缓存，清理即丢（§3.5） |
| X6 | 走 `patch_conf(group = "ext")` | §6.4 |
| X7 | 用 `apply_patch::<ExtConf>` 作为写入口（外层补锁与限额检查） | §6.4 函数层三条：删除语义要另写、单值限额只能在命令层前置、合并粒度与 `set` 等价却多一层误用面；`apply_patch` 返回的 `(prev, next)` 对无副作用的组是纯负重 |

---

## 13. 配置层机制增强（R0 前置）

`ExtConf` 需要两件 `assistant-config` 现在没有的东西：**整文件字节上界**（现有 4 个组的 `validate()` 全是字段语义，没有一条是大小）与**组级写锁**（现在 `CONF_LOCK` 在命令层，`apply_patch` 自身不加锁，正确性依赖「只有一个写入口」这个约定）。两者都是机制问题、不是 `ExtConf` 的特例，因此改在 `assistant-config`，改完由所有组共享。

### 13.1 整文件上界：`ConfGroup::MAX_BYTES`

```rust
pub trait ConfGroup: Sized + Serialize + DeserializeOwned {
    // 既有 const / fn 不变
    /// 整文件序列化后的字节上界；`None` = 不限额（既有组全部保持默认值）。
    const MAX_BYTES: Option<u64> = None;
}
```

执行点放在**机制**而非 `validate()`：

| 执行点 | 位置 | 作用 |
|---|---|---|
| 加载 | `json_config::load_conf` 解析成功后 | 手改出超大文件时读也失败，不静默接受 |
| 写回 | `ConfGroup::save_to` 调 `save_json_config` 之前 | 任何写入口（`update_group`、直接 `conf.save()`）都绕不过 |

不放进 `validate()` 的理由：`validate()` 是**组自定义**的字段语义检查，任何覆写它的组都会连带覆盖掉默认实现里的总量检查；而总量是**机制**不变量，必须对所有组、所有写路径成立。`ExtConf` 因此只声明 `const MAX_BYTES: Option<u64> = Some(512 * 1024);`、不实现 `validate()`。既有 4 组零改动（默认 `None` = 不检查，行为不变）。

### 13.2 组级写锁：`lock_group` + `update_group`

```rust
// assistant-config/src/conf_lock.rs
pub fn lock_group<C: ConfGroup>() -> MutexGuard<'static, ()>;

// assistant-config/src/conf_group.rs
pub enum UpdateError { Io(String), Corrupt(String), Rejected(String) }

pub fn update_group<C: ConfGroup, R>(
    mutate: impl FnOnce(&mut C) -> Result<(R, bool), String>,
) -> Result<R, UpdateError>;
```

- `lock_group` 以 `C::GROUP` 为键：`OnceLock<HashMap<&'static str, &'static Mutex<()>>>`，每组首次使用时 `Box::leak` 到 `'static`。
- `update_group` 的固定动作：`lock_group::<C>()` → `C::load()`（`io::Error` 归 `Io`，其余归 `Corrupt`）→ `mutate(&mut conf)`（错误归 `Rejected`）→ 需要写回时 `validate()` + `save()`（分别归 `Rejected` / `Io`）。
- `apply_patch::<C>` 改为 `update_group` 的薄封装（`prev = conf.clone()`，`*conf = prev.clone().amend(patch)?`，返回 `(prev, next)`），对外签名与返回形状不变，`patch_conf` 的副作用 diff 不受影响。
- `ExtConfStore::set` / `delete` 跑在 `update_group` 上，不再自己定义静态锁；`delete` 对不存在的键由闭包返回 `(false, false)` 实现「不写盘」。
- **`CONF_LOCK` 保留**：它现在保护的是 `patch_conf` 的「数据 + 副作用」整体顺序，与组级锁职责不同。不会死锁——获取顺序恒为 `CONF_LOCK → lock_group`，没有反向路径。若将来判定副作用无需串行，可单独删掉它（§16 OQ7）。
- 不做 per-ext 锁：粒度是「一个文件一把锁」，与写放大同阶（OQ2 关闭）。

### 13.3 为什么下沉到 `assistant-config` 而不是留在命令层

写入口现在有两条（`patch_conf`、`ExtConfStore`），各自写一遍「取锁 + load + 改 + validate + save」的话，锁纪律就成了**约定**而不是**结构**：漏写 `lock()` 是静默的 lost update（A 读到 `{a}`、B 读到 `{a}`、A 写 `{a,b}`、B 写 `{a,c}`，`b` 消失）。下沉后新组只声明常量与闭包，拿不到「忘记加锁」这个选项。

不做的事：不引入事务、不引入批量写、不引入通用 KV（N3）；也不重构 `load_conf` 的三分支策略——那是存储原语层，已被三组共用，动它没有对应收益。

---

## 14. 实施批次

| 批次 | 内容 | 门禁 |
|---|---|---|
| R0a 机制增强（§13） | `assistant-config/src/conf_lock.rs`（`lock_group`）；`conf_group.rs`（`MAX_BYTES` + `save_to` 检查 + `update_group` + `UpdateError`，`apply_patch` 改走 `update_group`）；`json_config.rs`（`load_conf` 检查）；`cmd/config.rs` 的 `CONF_LOCK` 保留不动 | `cargo test -p assistant-config`（含并发与限额回归） |
| R0 配置组 | `assistant-config/src/ext_conf.rs`（`ExtConf` + `ConfGroup` impl + `ExtConfStore` + 限额常量 + 单测）；`lib.rs` 加模块 | `cargo test -p assistant-config`（cwd = `src-tauri`） |
| R1 登记与观测 | `registry.rs` 的 `CoreEntry::ExtConf` / `ALL` / `id()` / `EXPECTED_ENTRY_COUNT` / `OWNER_DECLARED_SEGMENTS` / 登记行；§5.4 的 `decl` / `eligibility` / `execute` / `collect` / `cache` 五处补齐；`lexicon.ts` + 两份 locale | `cargo test`（V19 自检）、`npm run typecheck` |
| R2 协议与命令 | `assistant-protocol/src/ext_conf.rs` + `lib.rs` + `tests/protocol_bindings.rs`；`cmd/ext_conf.rs`、`cmd/mod.rs`、`ipc.rs` | `cargo fmt`、`cargo test`；`npm run contract:gen` 后 `typecheck` |
| R3 前端设施 | `src/services/desktop/extConfService.ts`；`src/tools/framework/toolConfig.ts` + 单测（mock 服务） | `npm run lint`、`npm run test` |
| R4 首个接入方（**可选**，非本规格义务） | 由某个工具自行决定何时接入：改其配置读写 + 自定迁移 + 重置入口 + 单测 | 该工具自身测试 |

R0a 必须先于 R0：`ExtConf` 只声明 `MAX_BYTES`、不自写锁与限额检查；R0a 未落地时 R0 会退化成手写一遍 §13 的内容。R0 必须先于 R1：登记行引用 `<ExtConf as ConfGroup>::FILE_NAME`，且 `EXPECTED_ENTRY_COUNT` 与穷尽 match 会在 `cargo check` 阶段点名全部漏改点。R4 不在本规格的完成判据内（D11）。

---

## 15. 验收

静态：

- [ ] V1 `npm run contract:gen` → `npm run typecheck` → `npm run lint` → `npm run test`；`cargo fmt` → `cargo test`（cwd = `src-tauri`）
- [ ] V2 V19 三条自检通过；`EXPECTED_ENTRY_COUNT == 14`；`OWNER_DECLARED_SEGMENTS == &[CONF_SUBDIR]`（无需为 `E20` 追加）

单元（Rust，`tempfile`；`assistant-config` 已有 dev 依赖，无新增依赖）：

- [ ] V3 校验：`ext_id` 非法（大写 / 空格 / `..` / 超长 / 空 / 以 `-` 收尾）返回 `InvalidExtId` 且**不写盘**；`value` 为数组 / 字符串 / `null` 返回 `ValueNotObject`
- [ ] V4 限额：单值 64 KiB + 1 字节 → `ValueTooLarge`；累计超过 512 KiB → `TotalTooLarge`；两者都不留半写文件
- [ ] V5 原子写：`set` 后 `get` 返回同一对象；覆盖已有键成功；写入期间残留 `.tmp` 由下次 `load` 的 `recover_temp` 接管（既有机制，加一条回归断言）
- [ ] V6 删除：`delete` 已有键 → `true` 且键消失；`delete` 不存在的键 → `false` 且**不重写文件**（mtime 不变）
- [ ] V7 隔离：`set("a", …)` 不改变 `b` 的值；`delete("a")` 后 `b` 仍在
- [ ] V8 损坏：写入非法 JSON 后 `get` 返回 `Corrupt` 错误，且**文件内容保持不变**
- [ ] V9 空态：文件不存在时 `get` → `None`（此时 `load_conf` 的既有行为会把 `{}` 落盘，与 `E15` 同款）；随后 `delete` → `false` 且不重写
- [ ] V10 观测：`E20` 的 `action == None` / `eligibility == NotEligible` / `reason == BusinessData`；采样走 `sample_config_file` 且与 `managed_path_of(CoreEntry::ExtConf)` 同源
- [ ] V11 沙箱：`sandbox_host_paths` 含 `<config>/com.assistant/config/extensions.json`（文件存在时）
- [ ] V12 启动：`BootConf::load_all()` 不读 `extensions.json`（可用「文件不存在时不产生该文件」断言）
- [ ] V13 前端设施：`defineToolConfig` 三条用例（`null` → 默认值且不写盘、`save` → `setExtConf`、`parse` 抛错 → 默认值且不删除）

机制（R0a，`assistant-config` 单测）：

- [ ] V20 上界：`MAX_BYTES` 生效——写回超 512 KiB 被拒且不留半写文件；手工塞入 >512 KiB 的合法 JSON → 加载失败且错误可见；`MAX_BYTES = None` 的既有组行为不变
- [ ] V21 组级锁：两个线程并发 `update_group::<ExtConf>` 各插一个不同键 → 两个键都在（无 lost update）
- [ ] V22 回归：`AppConf` / `OrbConf` / `VaultConf` 的既有 `patch_conf` 测试全绿（`apply_patch` 改走 `update_group` 后签名与行为不变）

手工：

- [ ] V14 存储页出现「扩展配置」行，大小与时间正确；管理弹窗无清理按钮、无「打开目录」
- [ ] V15 任一接入工具保存配置 → 关闭重开 → 配置保留
- [ ] V16 手工把 `extensions.json` 改成非法 JSON → 工具读配置报错并回落默认值，文件**未被覆盖**
- [ ] V17 清理 WebView 缓存（`E14`）→ 已接入工具的配置**仍在**（证明已脱离 localStorage）
- [ ] V18 文件设为只读 → 保存失败有提示，不崩溃、不产生半写文件

---

## 16. 未决

| 编号 | 问题 |
|---|---|
| OQ1 | 整文件 512 KiB 是否合适（当前按「8 个满额扩展」估；若真实总量超出，只改常量，不改结构） |
| OQ2 | ~~是否改 per-ext 写锁~~ **已关闭**：粒度定为「一个文件一把锁」（`lock_group::<ExtConf>()`，§13.2），与写放大同阶 |
| OQ3 | 配置 `parse` 失败时是否备份原值（当前保留原值 + 回落默认值） |
| OQ4 | 顶层键数是否需要单独上限（当前由整文件上界覆盖，N18） |
| OQ5 | 是否需要「扩展配置占用查询」命令（当前只能靠 `get_ext_conf` 逐键累加） |
| OQ6 | 是否把 `ExtConfStore` 提升为 `AppContext` 全局资源（当前命令层直接调用 `update_group`，锁与限额都在机制层，无自有状态） |
| OQ7 | `patch_conf` 的 `CONF_LOCK` 在 `apply_patch` 改走 `update_group` 后是否还有必要：它现在只保护「数据 + 副作用」的顺序（§13.2）；若判定副作用无需串行可删掉 |
| OQ8 | `MAX_BYTES` 默认 `None` 是否要改为「所有组都必须显式声明」（当前保持 `None` 以零改动既有 4 组，§13.1） |