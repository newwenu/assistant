# I93a — 应用目录纳入受管基根

| 项 | 值 |
|---|---|
| 状态 | 设计规格（待实施；OQ1–OQ4 未闭） |
| 日期 | 2026-12-01 |
| 类型 | 目录模型变更（第四基根 + 第三 scope 观测面） |
| 依据 | [I93-local-model-embedded-spec](./I93-local-model-embedded-spec.md)（本文件是其前置，消费方准入策略见其 §5.4）、I91-config-subdir-spec（已归档，`layer` 词表与登记表 `segments` 的范式）、[doc-naming-spec](./doc-naming-spec.md)、[CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |
| 关联 | I84-managed-root-config-base-spec（已归档，三基根模型与 `RootScope` 的来历）、I61 / I67 / I79 / I81（存储条目、对账、采样档、可开目录，均已归档）、I85-storage-entry-manage-dialog-spec（已归档）、[I93b-disk-free-space-pre-spec](./I93b-disk-free-space-pre-spec.md)（同阶段前置，消费方是同一批落点） |
| 一句话 | 把「应用自身所在目录」提升为第四个受管基根 `RootScope::Portable`，根固定为 `<exe 目录>/data`，让大件用户产物（模型权重）落在应用旁边而不是系统盘。本文只定「这个基根在哪、怎么观测」；**要不要往里写**属消费方策略，不在本文判定。 |

**文档性质**：设计规格。本文只定契约、判据与不变量，不记进度。实施顺序见 §8，验收见 §9。

**职责边界**：本文是**目录模型**文件。它回答三件事——路径是什么（§3.1）、`RootScope` 怎么扩展（§3.2）、盘点怎么看见（§3.3）。它**不回答**「本机该不该用便携根」：标记文件、平台约束、进程级缓存全部属于消费方策略（I93d §1），本文不引入任何准入判定。可写性既不预判也不探测——真实写入成败即结论。

**编号约定**：`T1–T4` 术语、`J1–J11` 判定、`N1–N8` 现状基线、`C` 代码改动清单、`V1–V11` 验收判据、`INV1–INV7` 不变量、`X1–X7` 不做、`OQ1–OQ4` 待决、`K1–K5` 风险、`R1–R3` 批次。跨文档引用一律带文档前缀（`I93d §2`、`I91 J5`），裸写 `§` 指本文。

本文中的「必须 / 禁止」为可验收约束；「应当」为默认做法。

---

## 0 术语

| 编号 | 术语 | 含义 | 禁止 |
|---|---|---|---|
| T1 | **便携根（portable root）** | `<exe 目录>/data`，`RootScope::Portable` 条目的基根；**无条件存在**（不依赖标记、平台、可写性） | 不叫「安装目录」——安装目录含程序文件，不是数据基根 |
| T2 | **exe 目录** | `std::env::current_exe()?.parent()`；不是 `dirs::` 系列解析结果，也不是 Tauri 的 `resource_dir()` | 不用「应用目录」泛指——本文只指这一层 |
| T3 | **观测面（observation surface）** | 存储页的条目行、盘点节点、`scope` 合计三处呈现 | 不叫「管理面」——本文件不新增任何回收入口 |
| T4 | **消费方策略（consumer policy）** | 「本机要不要往便携根写」的判定：标记、平台、进程级缓存，全部由消费方持有；可写性不预判，写入成败即结论 | 不在本文出现——本文只给位置，不给准入 |

---

## 1 现状与问题

### 1.1 大件产物只有两个可落基根，都在系统盘

`AppDirs::resolve()` 只解析三个基根（`src-tauri/src/app_dirs/roots.rs`）：`dirs::data_dir()`、`dirs::data_local_dir()`、`dirs::config_dir()`，各加 `APP_IDENTIFIER`。`RootScope` 是封闭三值枚举 `Data` / `Local` / `Config`（`src-tauri/src/app_dirs/registry.rs`），`join_segments()` 按 scope 选基根，三臂穷尽。

| 基根 | Windows 落点 | 是否在系统盘 |
|---|---|---|
| `Data` | `%APPDATA%\<identifier>`（Roaming） | 是 |
| `Local` | `%LOCALAPPDATA%\<identifier>` | 是 |
| `Config` | `%APPDATA%\<identifier>` | 是 |

后果：任何「单个文件以 GiB 计」的产物（I93 的 GGUF 权重，上限 8 GiB）只能落在系统盘。`Local` 只解决了「不进漫游」，不解决「不占系统盘」——这是两个独立问题，前者由基根选择解决，后者由**基根位置**解决，而位置在当前模型里没有表达方式。

### 1.2 三处硬约束把「外部路径」挡在门外

| # | 约束 | 位置 |
|---|---|---|
| 1 | `RootScope` 封闭三值，没有「外部路径」这一档 | `src-tauri/src/app_dirs/registry.rs` |
| 2 | 分区条目首段必须命中 `OPTIONAL_SEGMENTS`，否则 `SectionRegistry::register` 返回 `Err` | `src-tauri/src/cmd/storage/section.rs` |
| 3 | 盘点只遍历 `data()` 与 `local()` 两棵首层树，`RootScope::Config` 直接 `continue` | `src-tauri/src/cmd/storage/inventory/walk.rs` |

因此「让用户挑一个盘上的目录」不可行：既不能声明为受管条目，也不能被盘点扫到，存储页会永久看不见这块体积——而看不见的大文件恰恰最需要被看见。

### 1.3 已有先例说明「大件可重建产物不进漫游」

`logs()` / `crashes()` / `webview_profile()` 三条 core 条目已登记为 `RootScope::Local`，注释写明「不进漫游、不进持久引用」（`src-tauri/src/app_dirs/roots.rs`）。也就是说仓库**已经承认**「大件、可重建、不该漫游」这一类存在，只是目前没有「不该占系统盘」这一类。

### 1.4 基线

| 编号 | 事实 | 位置 |
|---|---|---|
| N1 | `AppDirs { data, local, config }` 三字段；`resolve()` 三基根逐项 `ok_or`，失败即 `DirError` | `src-tauri/src/app_dirs/roots.rs` |
| N2 | `main.rs` 在 `AppDirs::resolve()` 失败时直接 `exit(1)`：基根解析是启动硬前置 | `src-tauri/src/main.rs` |
| N3 | `resolve()` 有无副作用、幂等两条断言；`startup_contract` 另有「解析只发生一次」的断言 | `src-tauri/src/app_dirs/roots.rs`（`resolve_is_idempotent`）、`src-tauri/tests/startup_contract.rs`（`g3_app_dirs_resolved_once`） |
| N4 | 测试注入用 `with_bases(data, local)` / `with_bases_and_config(data, local, config)` 两个三参构造器，调用点 15 处 | `src-tauri/src/app_dirs/roots.rs`、`src-tauri/tests/*` |
| N5 | `RootScope → StorageLayerDto` 的唯一映射点是 `impl From<RootScope> for StorageLayerDto` | `src-tauri/src/cmd/storage/mod.rs` |
| N6 | `StorageInventoryTotalsDto` 只有 `data` / `local` 两个 scope 合计字段 | `src-tauri/crates/assistant-protocol/src/storage.rs` |
| N7 | 前端 `layer` 词表是 `Record<string, I18nPath>` 三项；未知值原样回显 | `src/settings/pages/storage/lexicon.ts`、两份 `settings.json` 的 `entries.layer` |
| N8 | `MANAGED_ROOTS` 13 条，`EXPECTED_ENTRY_COUNT = 13`，`CoreEntry` 封闭枚举 | `src-tauri/src/app_dirs/registry.rs` |

---

## 2 判定

| # | 判定 | 理由 |
|---|---|---|
| J1 | 便携根**无条件纳入**为第四基根：路径恒为 `<exe 目录>/data`，不判标记、不判平台、不判可写性 | 「安装目录是否纳入管理」是目录模型问题，「要不要往里写」是消费方策略问题（T4）；把两者压成一个布尔会让目录模型承担它不该承担的准入职责 |
| J2 | 根固定为 `<exe 目录>/data`，**不是** exe 目录本身 | 程序文件与用户数据必须在目录树上分开：卸载 / 升级 / 校验工具会扫 exe 目录，混在一层会让它们碰到用户数据 |
| J3 | `RootScope` 增第四值 `Portable`，不新增平行字段 | 与 I84 D4 同一判据：同一个「落点基根」只允许一份事实，穷尽匹配必须点名 |
| J4 | `AppDirs` 增 `portable: Option<PathBuf>`（**仅** `current_exe()` 失败时为 `None`）；`resolve()` 只解析路径：不建目录、不读标记、**不写标记**、不探测、不写盘、不 panic、不新增 `DirError` 变体 | N2 决定了「便携根缺失绝不能让应用起不来」；N3 决定了「resolve 必须无副作用且幂等」；标记是消费方的声明（T4），由消费方写，本文不碰 |
| J5 | 可写性判定、平台约束、进程级缓存**不在本文件**：由消费方在注册分区前自行判定并缓存。消费方也**不做探针**——标记写成功即「当时可写」，写失败即拒绝（I93d §1 约束 5） | 写探针文件再删是副作用，放进 `resolve()` 就违反 J4；「该不该写」是策略不是路径；可写性无需预判，写标记这一次写盘本身就是判据 |
| J6 | 平台差异**不改变纳入**：macOS 同样纳入观测（`<exe 目录>/data` 只读可观测）；平台只影响消费方是否**采纳**（macOS 恒不采纳），不改变基根存在性 | 签名完整性约束的是**写**，不是**观测**；把平台差异写在基根层会让「看不见」与「不能写」两件事混为一谈 |
| J7 | 观测面同步到 `scope` 合计与 `layer` 词表 | 不加就是「看不见的 GiB」，与 I93 §3.2「盘点是只读观测」的承诺冲突 |
| J8 | 分区静态 `scope` 不得按运行期变：消费方声明**三套静态条目集**（`Portable` 套 / `Local` 套 / `Custom` 套，I93d §7.3）并按自身策略选一；本文件只保证 `Portable` scope 存在且路径可解析（`Custom` scope 由 I93e 提供） | `SectionEntry.scope` 是 `&'static`，`entries()` 返回 `&'static [SectionEntry]`；`Box::leak` 现造表会引入第二真源 |
| J9 | `OPTIONAL_SEGMENTS` 与 `EXPECTED_ENTRY_COUNT` 本文件都不改 | 便携根承载的是**可选分区**，不是 core 条目；本文件不引入任何特性首段（`local-models` 由 I93 加） |
| J10 | 切换根不迁移：旧根里已有的文件不搬，作为**未认领余量**被盘点看见 | 与 I93 D6「目录即真源」同构；搬家的中断恢复是另一块工作量（X3） |
| J11 | 第三棵树**只在清单里存在 `RootScope::Portable` 条目时**扫描：无此类条目时盘点节点与合计逐字节不变 | 「exe 目录恰好有个 `data` 目录」不等于「有人在里面声明了受管分区」；无条目即无人主张，不产生任何节点 |

---

## 3 设计

### 3.1 便携根解析（`app_dirs/portable.rs`）

```rust
pub const ROOT_DIR: &str = "data";

/// 纯函数：只做路径拼接，不建目录、不读标记、不写标记、不探测、不写盘、不 panic。
pub fn portable_root(exe_dir: &Path) -> PathBuf;
```

| 输入 | 结果 |
|---|---|
| `current_exe()` 可解析 | `<exe 目录>/data`（目录可能尚不存在，按需由消费方创建） |
| `current_exe()` 失败 | 上游 `parent()` 为 `None`，`AppDirs::portable` 落 `None`（不报错，不新增 `DirError`，J4） |

`AppDirs::resolve()` 的改动只有一处：

```rust
portable: std::env::current_exe()
    .ok()
    .and_then(|exe| exe.parent().map(super::portable::portable_root)),
```

`exe` 路径由 `std::env::current_exe()` 取得，展示形态用 `strip_verbatim_prefix`（`src-tauri/src/app_dirs/form.rs`），IO 侧仍用 `PathBuf`。

**本文件只回答「位置在哪」。** 「本机能不能用这个位置」——标记文件、平台约束、进程级缓存——全部是消费方策略（T4 / J5），落在 I93d §1 的 `assistant-local-model/src/root_policy.rs`，不在此处。消费方也不做可写性探针：写标记这一次写盘成功即可写，失败即拒绝。

**本文不参与标记**：既不读也不写 `<exe 目录>/data/local-models/models/assistant.maker`——标记的存在、创建、删除都是消费方的事（且只有 `portable` 档写这一个标记，`local` / `custom` 不写，I93d §1）。本文只提供「位置在哪」这一事实（`AppDirs::portable()` 即 `<exe 目录>/data`，其父目录就是 exe 目录）；消费方真正需要写标记时，凭这一点即可定位。`resolve()` 前后盘上零变化（J4 / V2）。

### 3.2 `RootScope` 四值

```rust
pub enum RootScope {
    Data,
    Local,
    Config,
    /// 便携根：`<exe 目录>/data`，无条件存在；是否使用由消费方策略决定（J1 / J3）。
    Portable,
}
```

`join_segments()` 加第四臂：`Portable => self.portable.as_ref()`。它返回 `PathBuf` 不是 `Option`，因此第四臂写作：

```rust
RootScope::Portable => self.portable.as_ref()
    .unwrap_or_else(|| panic!("portable root unresolved: current_exe() failed")),
```

这条 panic **不可达**：`join_segments` 只服务 `managed_path_of` / `path_for` 两条 core 条目路径，而 core 条目永不使用 `Portable` scope（J9）。可选分区的路径不经过这里——盘点按 `scope` 选基根树（§3.3），条目本身只携带 `segments`。

### 3.3 观测面

| 落点 | 改动 |
|---|---|
| `walk.rs` | 增加第三棵树：清单里**存在** `RootScope::Portable` 条目时扫 `<portable>/` 首层；不存在时完全跳过（J11，与既有 `RootScope::Config => continue` 同构，不产生任何节点） |
| `ScanTotals` / `StorageInventoryTotalsDto` | 增 `portable`（`StorageInventoryScopeTotalsDto`，键恒在，值可为全 `null`） |
| `StorageLayerDto` | 增 `Portable`；`impl From<RootScope>` 加一臂（N5 的唯一映射点） |
| `cache.rs` | `scope_totals_dto(nodes, StorageLayerDto::Portable, &totals.portable, views)` 一行 |
| `lexicon.ts` | `LAYER_KEYS` 增 `portable` |
| 两份 `settings.json` | `settings.storage.entries.layer.portable` 双语 |
| `residualView.ts` | 「不可命名」聚合从 `data`/`local` 两处扩到三处 |
| `fixtures.ts` | 盘点快照样本增 `portable` 合计 |

`StorageLayerDto` 是**封闭枚举**且进 wire：新增值必须同步前端词表，否则 `layerText("portable")` 会原样回显英文（N7 的兜底行为）。

`list_root` 对不存在的目录返回空清单（`NotFound → empty`），因此便携根目录不存在时第三棵树贡献 0 字节 0 条目，无需特判。

### 3.4 平台矩阵

| 场景 | exe 目录 | 本文件的结果 |
|---|---|---|
| Windows 安装版（NSIS / MSI） | `Program Files` 内 | 纳入观测；可写与否不预判，由真实写入成败暴露 |
| Windows 绿色版（用户自选目录） | 常在非系统盘 | 纳入观测 |
| macOS `.app` | `Contents/MacOS` | **纳入观测**（只读不写，不影响签名完整性，J6） |
| Linux AppImage | 只读 squashfs 挂载点 | 纳入观测 |
| Linux 解包 / 源码运行 | 可写目录 | 纳入观测 |

本文件**不区分**这些场景——它们只在消费方的准入判定里产生差别（I93d §1）。

---

## 4 代码改动清单

| # | 文件 | 改动 | 性质 |
|---|---|---|---|
| C1 | `src-tauri/src/app_dirs/portable.rs` | **新增**：`ROOT_DIR` / `portable_root()`（纯路径拼接） | 新模块 |
| C2 | `src-tauri/src/app_dirs/mod.rs` | `pub mod portable;` | 导出 |
| C3 | `src-tauri/src/app_dirs/registry.rs` | `RootScope` 增 `Portable` | 封闭枚举 |
| C4 | `src-tauri/src/app_dirs/roots.rs` | `AppDirs` 增 `portable: Option<PathBuf>`；`resolve()` 用 `current_exe()` 取 exe 目录后调 `portable_root()`；`join_segments` 加一臂；新增 `portable()` getter | 基根 |
| C5 | 同上 | `with_bases` / `with_bases_and_config` **保持三参签名**，内部置 `portable: None`；新增 `with_portable(self, Option<PathBuf>) -> Self` 链式注入 | 构造器（N4 的 15 处调用点零改动） |
| C6 | `src-tauri/src/cmd/storage/mod.rs` | `From<RootScope>` 加 `Portable` 臂 | 唯一映射点 |
| C7 | `src-tauri/src/cmd/storage/inventory/walk.rs` | 第三棵树 + `ScanTotals.portable` | 观测 |
| C8 | `src-tauri/src/cmd/storage/inventory/cache.rs` | 第三处 `scope_totals_dto` | 观测 |
| C9 | `src-tauri/crates/assistant-protocol/src/storage.rs` | `StorageLayerDto::Portable`；`StorageInventoryTotalsDto` 增 `portable` | wire |
| C10 | `src/types/protocol.contract.ts` | 生成物，跑 `npm run contract:gen` | 生成 |
| C11 | `src/settings/pages/storage/lexicon.ts` | `LAYER_KEYS` 增 `portable` | 词表 |
| C12 | `src/i18n/locales/{zh-CN,en-US}/settings.json` | `entries.layer.portable` | 文案 |
| C13 | `src/settings/pages/storage/residualView.ts` | 不可命名聚合三处 | 展示 |
| C14 | `src/settings/pages/storage/__tests__/fixtures.ts` | 快照样本增 `portable` 合计 | 样本 |
| C15 | `src-tauri/tests/storage_inventory.rs` / `src-tauri/tests/support/fake_section.rs` | 断言与构造适配 | 测试 |

**不得**改动：`src-tauri/src/boot/build/tools.rs`（沙箱候选路径按 core 条目逐条枚举 `managed_path_of`，便携根没有 core 条目，自然不参与）、`src-tauri/tauri.conf.json` 的 `assetProtocol.scope`（模型不经 asset 协议暴露）、`src-tauri/src/main.rs`（J4：解析失败面不变）。

---

## 5 装配与门禁

本文件**不是特性**：没有 `features.json` 条目、没有 `#[cfg]`、不进 `FEATURE_CFG_LIMIT`。门禁只有既有四条：

| 门禁 | 覆盖内容 |
|---|---|
| `storage_inventory`（后端测试） | 第三棵树只在清单含 `Portable` 条目时出现；`totals.portable` 恒存在 |
| `storage_breakdown` / `storage_entry_bindings` | 13 条 core 条目与 `key` 集合不变（N8） |
| `contract:gen` + `contract:check` | `StorageLayerDto::Portable` 与 `totals.portable` 进 `protocol.contract.ts` |
| i18n 五道 | `settings.storage.entries.layer.portable` 双语对齐、无孤儿键 |

---

## 6 不做（`X`）

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 把 exe 目录本身当根 | 程序文件与用户数据混层（J2） |
| X2 | **无声明通道**的用户自选任意绝对路径作为受管基根 | 受管条目要求「固定基根 + 声明式首段」；无声明位时外部路径既不能声明也不能盘点（§1.2）。有固定落点的声明通道（I27 `ExtStore` 单条目）后由 [I93e](./I93e-custom-root-spec.md) 采纳为第五基根 `RootScope::Custom`，本文件不参与该判定 |
| X3 | 根迁移 / 搬运已有文件 | 跨卷中断恢复的边界成本远超收益（J10） |
| X4 | 便携根参与 asset 协议 | 模型与配置不经 webview 读取，开作用域只会扩大暴露面 |
| X5 | 为便携根新增 core 条目 | 承载的是可选分区（J9） |
| X6 | 「自动探测非系统盘」的启发式 | 猜盘会把用户数据写到意料之外的位置（§1.2 / X2） |
| X7 | 在本文件判定「本机要不要用便携根」 | 标记、平台、缓存都是消费方策略（T4 / J5），写进基根层会让 `resolve()` 有副作用（J4）；可写性也不预判 |

---

## 7 待决（`OQ`）

| 编号 | 待决 | 影响 | 关闭方式 |
|---|---|---|---|
| OQ1 | 消费方的准入判定放在 crate 还是 app 层 | `ConfGroup::get_conf_dir()` 是静态函数、拿不到 `AppDirs`；放在 crate 才能让配置落点与模型落点共用同一结论 | **已闭**：I93d §1 定为 crate 内的 `root_policy.rs`；本文只要求「`AppDirs::portable()` 是无条件位置事实」 |
| OQ2 | 是否允许用户改 `<exe 目录>/data` 的子目录名 | 影响 `ROOT_DIR` 常量是否成为配置项 | v1 固定 `data`；要做则另开议题 |
| OQ3 | 卸载 / 升级工具是否会清理 `<exe 目录>/data` | 决定便携部署下的数据存活承诺 | 分发侧确认；若会清理，需在设置页写明「卸载会带走模型」 |
| OQ4 | 安装版 + 可写时是否要拦截写入 | 管理员运行下 `Program Files` 也可写，数据会落进安装目录并可能被卸载清理 | 属消费方策略（I93d §1）；本文不判定 |

---

## 8 实施批次

| 批次 | 范围 | 完成判据 |
|---|---|---|
| `R1` | C1–C5（`portable.rs` + `RootScope` + `AppDirs` + 构造器） | `cargo test -p assistant-app --lib app_dirs` 通过；`resolve()` 幂等断言不变（N3） |
| `R2` | C6–C9 + C15（映射、观测面、wire） | `storage_inventory` 三棵树断言通过；`totals.portable` 键恒在 |
| `R3` | C10–C14（生成物、词表、文案、样本） | `npm run check` 全绿；`layerText("portable")` 返回中文而非原样英文 |

批次依赖：`R1 → R2 → R3`。`R2` 的 wire 改动必须先于 `R3`（前端按生成契约编译）。

---

## 9 验收

| 编号 | 判据 |
|---|---|
| V1 | 清单无 `Portable` 条目时，盘点节点与合计与改动前逐字节相同（J11） |
| V2 | `current_exe()` 可解析时 `portable_root()` 返回 `<exe 目录>/data`；`resolve()` 前后盘上无任何新文件（J4 / N3） |
| V3 | `current_exe()` 失败时 `AppDirs::portable()` 为 `None`，`resolve()` 仍 `Ok`、不 panic、不新增 `DirError` |
| V4 | 本文件不存在任何标记读写、目录创建、探针写入、平台拒绝代码（代码审查 + `portable.rs` 只有路径拼接） |
| V5 | `join_segments` 四臂穷尽（编译期）；`Portable` 臂在 `None` 时 panic 且不可达（core 条目无 `Portable` scope，J9） |
| V6 | 盘点：清单含 `Portable` 条目 → 多一棵首层树；不含 → 节点数不变；目录不存在时该树 0 字节 0 条目 |
| V7 | `StorageInventoryTotalsDto.portable` 键恒在；`status = neverRun` 时内部全 `null` |
| V8 | `layerText("portable")` 返回双语词表值，不回显原样英文 |
| V9 | `contract:gen` 后 `git diff` 只含 `protocol.contract.ts` 的 `StorageLayerDto` 与 `totals` 变化 |
| V10 | 13 条 core 条目、`EXPECTED_ENTRY_COUNT`、`OPTIONAL_SEGMENTS` 全部不变（N8 / J9） |
| V11 | `AppDirs::portable()` 与「能不能写」无关：只读 exe 目录下仍返回 `Some`（位置事实与准入判定分离） |

---

## 10 不变量

| 编号 | 不变量 | 检查方式 |
|---|---|---|
| INV1 | 便携根缺失不是错误：不新增 `DirError` 变体、不 panic、不影响启动 | `main.rs` 未改 + `resolve()` 单测 |
| INV2 | 本文件零写入：不写 exe 目录、不写 `<exe 目录>/data`、不写标记；用户数据只能由消费方落在 `<exe 目录>/data/` 之下 | 代码审查（唯一拼串点 `portable_root()`） |
| INV3 | 本文件不引入任何准入判定、不写任何文件：无标记读写、无探针、无平台拒绝、无 `OnceLock`、无目录创建 | 代码审查（`portable.rs` 只有纯函数） |
| INV4 | 分区 `scope` 静态：不存在运行期现造条目表 | 代码审查（禁 `Box::leak`） |
| INV5 | `resolve()` 无副作用、幂等、不 panic | N3 的两条既有断言 |
| INV6 | wire 的 `portable` 键恒在，`Option` 不加 `skip_serializing_if` | `protocol.contract.ts` + DTO 单测 |
| INV7 | 位置事实（`AppDirs::portable()`，无条件）与准入结论（消费方策略，I93d §1）分离；本文件只提供前者 | 代码审查 + I93 的注册单测 |

---

## 11 风险与缓解

| 编号 | 风险 | 缓解 |
|---|---|---|
| K1 | `<exe 目录>/data` 被其它工具创建，导致盘点多出一棵树 | 第三棵树只在清单含 `Portable` 条目时扫描（J11）；无条目即不扫 |
| K2 | 便携根在外接盘 / 网络盘，拔出后 IO 失败 | 分区采样降级 `unavailable`（既有封闭词表），不 panic；列表操作返回 `ioError` |
| K3 | 安装版 exe 目录不可写 | 不影响本文件（只观测）；消费方不预判可写性，写入失败以 `ioError` 暴露（I93d §1 约束 5） |
| K4 | 绿色版仍放在系统盘 | 无收益但无错误：基根合法，只是没达到用户目的；由设置页文案提示「建议放在非系统盘」 |
| K5 | 前端漏改 `totals.portable` | `contract:check` + `tsc`（`protocol.contract.ts` 是必填字段） |

---

## 12 交叉引用

| 主题 | 文档 |
|---|---|
| 消费方（模型落点、分区条目、设置页） | [I93-local-model-embedded-spec](./I93-local-model-embedded-spec.md) |
| 磁盘余量事实（同阶段前置） | [I93b-disk-free-space-pre-spec](./I93b-disk-free-space-pre-spec.md) |
| 配置子目录与 `layer` 词表 | I91-config-subdir-spec（已归档） |
| 三基根模型（本文在其上增第四根） | I84-managed-root-config-base-spec（已归档） |
| 存储盘点与对账口径 | I61 / I67 / I79 / I81（已归档） |
| 文档命名与编号 | [doc-naming-spec](./doc-naming-spec.md) |
| 拆分原则 | [CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |