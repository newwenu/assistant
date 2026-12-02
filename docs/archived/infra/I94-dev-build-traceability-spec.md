# I94 — 开发分支构建版本标记规格

| 项 | 值 |
|---|---|
| 日期 | 2026-12-01 |
| 类型 | 设计规格（编译期版本标记、契约、门禁） |
| 关联 | [doc-naming-spec](../../store/doc-naming-spec.md)、[tasklist-writing-spec](../../store/tasklist-writing-spec.md)、[I92-frontend-layer-boundary-spec](../../store/I92-frontend-layer-boundary-spec.md)（前端只渲染不推算的既有取向） |
| 一句话 | 开发分支没有发布流程、工作区常态 dirty，`0.1.0` 跨几十个 commit 不变，无法区分「这次跑的是哪个构建」；本规格给展示版本加一个由 `cfg!(debug_assertions)` 派生的 `-dev` 前缀，并附上构建日期，经单次命令交给前端；版本号单一真源为 `Cargo.toml`、由 Cargo 原生注入，不采集 git、不做运行期探测、不设一致性门禁、不读 JSON |

编号前缀约定：`N` 现状取证、`J` 判定、`D` 数据模型、`C` 采集、`G` 门禁、`I` 不变式、`A` 验收、`X` 不做、`R` 风险、`P` 阶段。前缀互不重叠。`P` 序号仅用于本文档内部排序，不等同于全库实施阶段编号。

---

## 0 判定

本规格要拍板的内容。未列入此表的取舍由实施者按仓库既有约定自行定档。

| 编号 | 判定 | 依据 |
|---|---|---|
| J1 | 开发分支追溯只回答「**这个二进制是什么版本、哪天构建**」，不回答「工作区是否与产物一致」 | `dev` 上版本号长期不变，缺的是「这是不是新构建」这一位信息；`tauri dev` 的 watcher 已保证 `src-tauri` 改动必然重编，一致性不需要额外机制（N2 / N3） |
| J2 | `-dev` 前缀只出现在 **DTO 的展示字段**，**不进包版本** | MSI `ProductVersion` 要求纯 SemVer，`bundle.targets = "all"`、Windows 主平台；前缀若进入 `Cargo.toml`，`tauri build` 会直接失败（N12） |
| J3 | 前缀由 `cfg!(debug_assertions)` 在 **Rust 侧**派生，前端不判断构建类型 | 与 [I92](../../store/I92-frontend-layer-boundary-spec.md) 的「视图只消费封装结果」一致；两处判断必然漂移（J10） |
| J4 | 构建日期唯一来源为 `build.rs` 注入的 `BUILD_TIME`，删除 `__BUILD_DATE__` | `__BUILD_DATE__` 是 Vite 启动日期，与 Rust 编译时刻可差数小时，两个时间戳并存必然互相矛盾（N8） |
| J5 | **不采集 git**：不注入 sha / branch / dirty，不监听 `.git`，命令内不调用 `git` | 追溯目标只需版本与构建日期（J1）；采集 git 需 `.git` 监听、子进程调用、Windows 闪窗处理与降级分支，成本远超收益（X5） |
| J6 | 版本号**单一真源**为 `src-tauri/Cargo.toml` 的 `[package] version`；Rust 用 Cargo 原生注入的 `CARGO_PKG_VERSION`，安装包删除 `tauri.conf.json` 的 `version` 走 Tauri 原生回退 | Cargo 本就把 `Cargo.toml` 的版本编译进 crate，这是零代码路径；`build.rs` 读 `package.json` 需在 `[build-dependencies]` 引入 JSON 解析，与 J9 冲突，且参考项目无一如此（N13 / N15） |
| J7 | 契约落 `assistant-protocol`（新增 `build_info` 模块），DTO 必须登记 `protocol_bindings.rs` 的 `declarations` 数组，命令必须注册 `ipc.rs` | 契约唯一来源在 protocol crate；`protocol_bindings` 会校验「所有 `#[derive(TS)]` 的 `pub struct` / `pub enum` 均已登记」，`command_contract.rs` 会校验「声明命令均已注册」（N5 / N6） |
| J8 | 版本取值必须在 `assistant-app` 侧完成，`assistant-protocol` 只定义字段形状 | 各 crate 的 `CARGO_PKG_VERSION` 是**各自 crate的**版本；protocol 用 `version.workspace = true` 继承，取值语义错位（N14） |
| J9 | 不新增第三方依赖 | 仓库门禁与体积约束；本议题所需能力全部由 `std` 与既有依赖覆盖（N10） |
| J10 | 前端**只渲染、不推算**：不拼前缀、不取版本、不读 git | 与 [I92](../../store/I92-frontend-layer-boundary-spec.md) 一致；展示字段全部来自单次命令返回 |

---

## 1 定位与范围

### 1.1 本规格管什么

- **编译期 `BUILD_TIME` 注入**及其重跑条件（§5.1）。
- **单一 DTO 与聚合命令**：一次调用返回版本与构建日期（§3 / §5.2）。
- **版本前缀派生纯函数**与表驱动单测（§4）。
- **呈现收口**：About 页消费单次命令，删除 `__BUILD_DATE__` 双时间源（§5.3）。
- **启动日志一行**版本与构建日期，便于用户反馈与现场排查（§5.3）。

### 1.2 本规格不管什么

- 不新增业务功能，不改任何既有交互行为。
- 不设计发布分支、tag 规则、版本 bump 时机、CI 出包流程（X1）。
- 不改 `bundle` 配置（目标格式、图标、签名、`bundle.targets`），仅删除 `version` 字段走原生回退（J6 / X1）。
- 不改 `package.json` 的 `version` 字段；它不参与追溯（J6）。
- 不引入 updater、更新清单、签名产物（X1）。
- 不采集 git、不做运行期探测、不做状态判定（J5 / X5）。
- 不改 wire 上既有任何字段；新增仅限 §3 定义的 DTO。

### 1.3 与既有文档的关系

- [I92-frontend-layer-boundary-spec](../../store/I92-frontend-layer-boundary-spec.md)：前端「只渲染不推算」（J3 / J10）沿用其分层取向。
- 文档形态与清单分工一律回指 [doc-naming-spec](../../store/doc-naming-spec.md) 与 [tasklist-writing-spec](../../store/tasklist-writing-spec.md)，本文不复述。

---

## 2 现状取证

本节是**落地前快照**：行号与计数为 2026-12-01 实测值，仅供定位；落地后不回填，行号漂移以「文件 + 符号名」为准。

| 编号 | 事实 | 实测值 |
|---|---|---|
| N1 | 版本号手写四处，无同步、无断言 | `package.json:4`、`src-tauri/Cargo.toml:3`（`[package]`）、`src-tauri/Cargo.toml:32`（`[workspace.package]`）、`src-tauri/tauri.conf.json:4` |
| N2 | 工作区常态存在未提交改动 | `dev` 分支日常开发状态，`git describe` 带 `-dirty` 后缀 |
| N3 | `build.rs` 无任何编译期注入 | `src-tauri/build.rs:12` 仅输出 `cargo:rerun-if-changed=src/feature_plugins`；全文无 `rustc-env`、无 `rerun-if-env-changed` |
| N4 | About 页三个数据源互相独立 | 版本 `get_app_version`（`src-tauri/src/cmd/app.rs:36`）；工具链 `get_rustc_version`（同文件 `:41`）；构建日期 `__BUILD_DATE__`（`vite.config.ts:33` 定义、`src/vite-env.d.ts:2` 声明、`src/settings/pages/AboutSettings.tsx:56` 使用、`src/settings/core/field/fieldDefinitions.ts:306` 使用） |
| N5 | 命令注册与契约校验 | 命令注册集中在 `src-tauri/src/ipc.rs` 的 `generate_handler!`；`src-tauri/tests/command_contract.rs:124` 的 `core_declared_commands_are_registered` 校验「声明与注册一致」 |
| N6 | DTO 契约导出机制 | `src-tauri/crates/assistant-protocol/tests/protocol_bindings.rs` 的 `declarations` 数组逐项 `Dto::decl(&cfg)`；同文件 `ts_derived_dto_names` 会扫描全部 `#[derive(TS)]` 的 `pub struct` / `pub enum`，未登记即失败；导出目标 `src/types/protocol.contract.ts` |
| N7 | 启动日志锚点 | `src-tauri/src/boot/runner.rs:23` `log::info!("Assistant started")` |
| N8 | Vite 编译期常量仅两项来源 | `vite.config.ts:33` 的 `__BUILD_DATE__` 与 `featureDefines(featureEntries)`；无 dev 专用常量 |
| N9 | 现有门禁 10 步，无版本一致性检查 | `scripts/check.mjs` 的 `PHASE1`（`format` / `style` / `types` / `lint` / `swallow` / `cmd-thin` / `registry` / `settings-registry` / `i18n`）与 `PHASE2`（`contract`） |
| N10 | `rustc_version_runtime` 已在依赖 | `src-tauri/Cargo.toml:55`，`get_rustc_version` 已在用（N4），无需新增依赖 |
| N11 | 仓库已有「`rerun-if-changed` → `rustc-env` 注入」的成熟范式 | `src-tauri/crates/assistant-i18n/build.rs`：读 `locales/*.json`、逐文件输出 `rerun-if-changed`、算 FNV 指纹后 `println!("cargo:rustc-env=ASSISTANT_I18N_CATALOG_REVISION=…")`。本规格的 `BUILD_TIME` 注入沿用同一输出形式（§5.1） |
| N12 | Tauri 配置的 `version` 可缺省，缺省即回退 `Cargo.toml` | `@tauri-apps/cli` 的 `config.schema.json` 中 `version` 描述：「If removed the version number from `Cargo.toml` is used」。同段还允许取值为「指向含 `version` 的 `package.json` 的路径」，本规格**不采用**该分支（J6） |
| N13 | 参考项目的版本来源一律是 Cargo 原生或 git，无一在 `build.rs` 读 JSON | vaultwarden `build.rs`：`VW_VERSION` 环境变量 → `git describe` → 注入 `VW_VERSION`；helix `helix-loader/build.rs`：`env!("CARGO_PKG_VERSION_MAJOR/MINOR/PATCH")`；ripgrep `build.rs` 仅注入 `RIPGREP_BUILD_GIT_HASH`，版本仍由 Cargo 提供（J6） |
| N14 | 各 crate 的 `CARGO_PKG_VERSION` 是各自 crate 的版本 | 17 个子 crate 的 `Cargo.toml` 均为 `version.workspace = true`，继承 `[workspace.package].version`；`assistant-app` 的 `[package] version` 为独立字面量。故 `assistant-protocol` 内取 `CARGO_PKG_VERSION` 得到的是协议 crate 版本，不是应用版本（J8） |
| N15 | 本仓库 `build.rs` 的既有范式只处理 Cargo 拿不到的东西 | `assistant-i18n/build.rs` 读 `locales/*.json`（词条资源，Rust 无原生通道）；`src-tauri/build.rs` 只输出 `rerun-if-changed`。版本属于 Cargo 原生能力，不属此列（J6） |

---

## 3 数据模型

### 3.1 D1 `BuildInfoDto`

聚合根，一次调用返回全部追溯信息。落 `assistant-protocol` 的 `build_info` 模块。

| 字段 | 类型 | 含义 |
|---|---|---|
| `version` | `String` | 展示版本。debug 构建为 `<CARGO_PKG_VERSION>-dev`，release 为 `<CARGO_PKG_VERSION>`；拼接规则见 §4 |
| `built_at` | `String` | 构建起点时刻（`build.rs` 执行时），UTC ISO8601，来自 `BUILD_TIME`（§5.1）；恒有值。展示层按本地时区只取日期（§5.3） |

只有这两个字段。不提供 `sha` / `branch` / `dirty` / `status` / `profile` / `features` / `target`（J5 / X5）。

字段命名按仓库 wire 约定 `rename_all = "camelCase"`，前端读取 `version` 与 `builtAt`。

---

## 4 版本前缀派生

### 4.1 纯函数

```
fn display_version(pkg_version: &str, is_debug: bool) -> String
```

规则：`is_debug` 为真时返回 `<pkg_version>-dev`，否则原样返回。调用点传入 `env!("CARGO_PKG_VERSION")` 与 `cfg!(debug_assertions)`（J3 / J8）。

纯函数，不读环境、不读文件，便于表驱动单测（G1）。

---

## 5 采集与呈现

### 5.1 编译期注入（`build.rs`）

注入项（`cargo:rustc-env`）：`BUILD_TIME`，值为脚本执行时刻，UTC ISO8601。同名环境变量存在时以其为准（CI 显式注入），否则由脚本取当前时间。

**必须同时输出的重跑条件**（缺一即产生陈旧值）：

| 条件 | 目的 |
|---|---|
| `cargo:rerun-if-env-changed=BUILD_TIME` | 入口注入新值时重跑（R1） |
| `cargo:rerun-if-changed=src` | 本 crate 源改动即重跑，递归覆盖既有 `src/feature_plugins`（N3） |
| `cargo:rerun-if-changed=crates` | 子 crate 源改动同样重跑 |

不输出 `rerun-if-env-changed=CI`：脚本行为不依赖该变量，输出它不会触发任何有意义的重跑。

原理：`build.rs` 一旦输出任何 `rerun-if-*`，cargo 即不再默认监听整包；缺 `src` 监听时，改 Rust 代码只会让 crate 重编、脚本不重跑，`BUILD_TIME` 停在旧值（R1）。

**不采集 git**：不输出 `BUILD_GIT_SHA` / `BUILD_GIT_BRANCH` / `BUILD_GIT_DIRTY`，不监听 `.git`，不调用 `git`（J5）。

### 5.2 命令

`get_build_info() -> BuildInfoDto`：只做组装（`env!("CARGO_PKG_VERSION")` → §4.1 派生、`BUILD_TIME` 常量），不承载 git 调用与文件遍历（J5 / J7）。版本取值必须在 `assistant-app` 内完成，不得在 `assistant-protocol` 内取（J8）。

### 5.3 呈现

| 面 | 内容 | 约束 |
|---|---|---|
| About 页 | 版本（含 `-dev` 前缀）、构建日期（本地时区、只到日）；Rust 工具链继续消费既有 `get_rustc_version`（I6） | 不显示任何 git 信息；不显示 UTC 原值 |
| 启动日志 | `boot/runner.rs` 启动首行打印 `Assistant <version> built at <built_at>` | 保留 UTC 完整时间戳供排查；不打印绝对路径 |
| 删除 | `__BUILD_DATE__` 的定义、声明、两处使用 | 构建日期改由 `built_at` 提供（J4） |

**精度与时区**：wire 上 `built_at` 为 UTC 秒级 ISO8601，保留完整信息供复制与排查；展示层用 `toLocaleDateString()` 转本地时区、只到日（与仓库既有 `formatRelativeTime` 等一致）。纯日期串不能直接交给 `new Date()` 转时区（会按 UTC 午夜解析并跨日偏移），故 wire 保留完整时间戳。

**语义**：`BUILD_TIME` 是 `build.rs` 执行时刻，即本次构建的起点，不是二进制链接完成时刻。冷构建下二者可差数分钟；展示只到日，该差异不可见（J1 只要求「哪天构建」）。

---

## 6 不变式

| 编号 | 不变式 |
|---|---|
| I1 | 展示版本恒由 `[package] version` 派生：debug 追加 `-dev`，release 不加，无第二来源（J6 / J8） |
| I2 | 包版本恒为纯 SemVer，任何构建产物都不含 `-dev`（J2） |
| I3 | 命令不调用 `git`、不读磁盘（J5） |
| I4 | 前端不拼前缀、不取版本、不读 git；展示字段全部来自单次命令返回（J10） |
| I5 | 构建日期与本次编译同步：`src-tauri` 源改动必然触发重编且 `build.rs` 重跑（§5.1） |
| I6 | 本规格不改变任何既有 wire 字段与既有命令行为；`get_app_version` / `get_rustc_version` 保留 |

---

## 7 门禁

| 编号 | 门禁 | 落点 | 判据 |
|---|---|---|---|
| G1 | 版本派生纯函数表驱动单测 | `src-tauri/src/build_info.rs` 内联单测 | 覆盖 debug / release 两态与版本串原样透传（§4.1） |
| G2 | 契约生成一致 | `npm run contract:check`（生成用 `npm run contract:gen`，见 A3） | 生成物无差异；DTO 已登记、命令已注册（J7） |
| G3 | 命令注册契约 | `cargo test -p assistant-app --test command_contract` | 声明命令均已注册（N5） |

---

## 8 验收

| 编号 | 验收 | 判据 |
|---|---|---|
| A1 | 门禁全绿 | `npm run check` 通过 |
| A2 | Rust 单测通过 | `cargo test -p assistant-app --lib build_info`（cwd = `src-tauri`）通过 |
| A3 | 契约无漂移 | `npm run contract:gen` 后 `git status` 无契约文件改动 |
| A4 | 手工用例 | `dev` 下 About 页显示 `0.1.0-dev` 与构建日期（本地时区、只到日）；`tauri build` 产物版本为 `0.1.0`（无前缀） |
| A5 | 无残留双时间源 | 代码与活跃文档检索 `__BUILD_DATE__` 零命中（`docs/archived`、`docs/achievement` 仅作历史提及） |
| A6 | 版本单源生效 | About 页版本（去掉 `-dev` 后）与 `Cargo.toml` 的 `[package] version` 一致；`build.rs` 内无任何版本取值代码 |
| A7 | 安装包版本同源 | `tauri.conf.json` 无 `version` 字段；改 `Cargo.toml` 版本后打包产物版本随之变化（J6） |

---

## 9 不做

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 发布分支、tag 规则、版本 bump 时机、CI 出包、产物重命名、updater | 发布流程未设计；本规格刻意与发布解耦 |
| X2 | dirty 阻断构建 | 工作区常态 dirty（N2），阻断会卡死日常开发 |
| X3 | 把 sha 拼进版本号 | 版本号保持纯 SemVer，构建身份由 `-dev` 前缀承担（J2） |
| X4 | 前端脏文件的追溯显示 | 追溯不涉及工作区状态（J1 / J5） |
| X5 | git 快照（sha / branch / dirty）、运行期探测、状态判定、mtime 比较、TTL 缓存 | 追溯目标只需版本与构建日期（J1）；`tauri dev` 的 watcher 已保证 `src-tauri` 改动必重编，一致性判定无对应收益，却引入 `.git` 监听、子进程、闪窗处理与降级分支（J5） |
| X6 | 版本一致性门禁（脚本断言多处版本相等） | 单源后只剩 `Cargo.toml` 一处影响产物；其余同名值不参与追溯，断言它们相等只会制造无意义的维护负担（J6） |
| X7 | `build.rs` 读 `package.json` 注入版本 | 与 Cargo 原生能力重复，且需引入构建期 JSON 解析依赖（J6 / J9 / N13） |

---

## 10 风险

| 编号 | 风险 | 处置 |
|---|---|---|
| R1 | `build.rs` 重跑条件缺失导致 `BUILD_TIME` 陈旧，比没有该功能更危险（显示旧日期却看似可信） | §5.1 重跑条件清单为硬要求，其中 `src` / `crates` 监听保证与本次编译同步；A4 以「改源后重编，日期随之变化」实测 |
| R2 | `-dev` 前缀误入包版本，导致 `tauri build` 的 MSI 版本非法 | 前缀只在 DTO 组装时拼接（§4.1），`Cargo.toml` 与 `tauri.conf.json` 均不含；I2 / A4 兜底 |
| R3 | 版本单一真源是 `[package] version`，但 `[workspace.package].version` 与 `package.json` 同名同值，容易被误改错位置（改了不发货的那个，产物版本没变） | 三个位置职责互不重叠：`[package]` 决定产物、`[workspace.package]` 决定子 crate 身份、`package.json` 是 npm 元数据。A6 / A7 以「改 `[package]` 后产物版本变化」为验收口径 |
| R4 | `BUILD_TIME` 格式或时区不稳定，导致展示与比较困难 | 固定 UTC ISO8601，单一格式、单一来源（§5.1） |

---

## 11 阶段

| 阶段 | 内容 | 依赖 |
|---|---|---|
| P1 | 编译期 `BUILD_TIME` 注入（§5.1）+ 版本单源收口（删 `tauri.conf.json` 的 `version`，J6） | 无 |
| P2 | 契约、命令与派生纯函数单测（§3 / §4 / §5.2 / G1 / G2 / G3） | P1 |
| P3 | 前端呈现与启动日志（§5.3 / I4 / A5 / A6） | P2 |