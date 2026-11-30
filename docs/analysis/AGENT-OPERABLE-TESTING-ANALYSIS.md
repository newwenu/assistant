# Agent 可操控应用测试：内部支持能力合理性分析

> 日期：2026-11-12｜2026-11-20（命题核对化、事实改时点快照、门禁改判据）｜**2026-11-29（按当前代码复核：事实重测、结论修订、承接关系标注）**；同日二轮补：装配失败语义分档（§2.1）、可判定性成本分级（§2.4）、像素回归边界切分（§6）；同日三轮补：**装配侧投影范式（§2.4，`get_capability_states` + `startup:capability-changed`）、`EventSink` 抽象已存在的实测（§2.5）、取证落点寄生在 `AppDirs` 缝上的实测（§2.6）**；同日四轮补：**参考项目对照（§2.1 装配集合的声明形态、§2.4 前置判定轴与变更判定档、§2.6 run 分层先例、§5.2 / §5.3 外部实证、§8 形状 4 口径补注）**
> 性质：**预先分析**（只核对 agent 代劳能否成立、成立需要哪些内部支持、哪些部分注定不可自动化；**不含实施步骤、排期与取舍决议**）
> 判据来源：`docs/principle/CODE-REVIEW-PRINCIPLE.md`、`docs/principle/CODE-SPLIT-PRINCIPLE.md`
> 事实快照：截至 2026-11-29 的仓库代码（**已复核**，取代 2026-11-20 的原始快照）。承接文档：I83-consistency-gate-elimination-design.md（命令单一来源，R2 已落地）、test-lifecycle-spec.md（§7 单一来源判据）、dom-identifier-spec.md（渲染面 `data-*` 标识约定）；I35 截屏提问规格（已归档，已实现）。
> 外部对照：browser-use（Python 裸 CDP 驱动浏览器，开放动作空间）、playwright（MCP 工具层，ARIA 快照与 ref 解析），两者已稀疏检出到参考项目分组。**外部项目只作形态参照，不作本仓库事实**——凡引自它们的结论均标注「外部实证」，§2 的事实快照仍只收本仓库代码。
> 范围界定：**本文的主体是「App 侧的可操控面」——可构造、可枚举、可注入、可判定、可观测、可取证、可隔离七项。** 消费者口径为 **agent 在开发期自测**（§1.5），不是「在 release 中向 agent 开放操控」。agent 侧工具能力、UI 观感、系统弹窗、真实网络属边界（§6）。
> 时效与终止：本文是**一次性决策输入**，但 2026-11-29 复核后处于「部分承接、活跃引用」状态：**R2 已被 I83 落地**，§7 判据被 test-lifecycle-spec 承接；**R1 / R3 / R4 / R5 仍未承接**。剩余部分被规格承接后整体归档冻结；本次复核记录保留，作为 11-20 快照失效点的对照。
> 引用已归档规格时只写「文档名 +（已归档）」，不给路径。

---

## 0 命题核对

| # | 命题 | 核对 | 依据 |
|---|---|---|---|
| 1 | 「agent 代劳手工验收」的瓶颈在 App 侧可操控性，不在 agent 智能 | **成立** | agent 现有工具全是文件系统工具，碰不到运行中的进程（§1.4） |
| 2 | 「agent 可操控测试」是一件事 | **不成立** | 一个词装着四个面，成本与不可达边界各不相同（§1.1） |
| 3 | 库层已具备注入缝 | **成立，且比原判更广** | `AppDirs::with_bases`、`Clock` trait、`ApprovalPrompter` trait 三处缝均在；2026-11-29 复核另有网络（`base_url` + `ScriptedAdapter`）、工具执行（`ToolExecutionPort`）、事件（`RecordingSink`）、存储（`InMemoryStore`）、截图（`CaptureBackend`）五类缝（§2.3） |
| 4 | 装配层可注入 | **部分成立**（入口已参数化、能力槽已接线） | `run(clock, dirs)` 已参数化、`boot/Registry` 注入、启动路径 G3 单点 resolve；但 `cmd/` 层仍有 **11 处**生产 `AppDirs::resolve()`（§2.1） |
| 5 | 可构造性的硬缺口是 `tauri` 未开 `test` feature | **成立**（缺口已收窄且已分档） | 仍未开 `test` feature、无 `mock_builder`；但入口参数化与表驱动装配已落地，缺口从「入口无参数」收窄为「缺 mock 驱动 + Fatal 5 项装配（其余 12 项按 severity 可降级，`tray` 因 `.unwrap()` 是唯一 panic 点）」（§2.1） |
| 6 | 命令表在运行期可枚举 | **不成立**（但已有生成物） | `generate_handler!` 仍是宏展开，运行期不可列；编译期清单由 `command_source.rs` 派生为 `commands.contract.ts`（§2.2） |
| 7 | 命令枚举缺的是手段 | **不成立**（单一来源已落地） | 原多套解析已收敛：`command_source.rs` 是枚举唯一实现，`rustCommands.ts` 已删、改生成物；`command_gate.rs` / `assembly_contract.rs` / `command_contract.rs` 按维度保留、读同一真源（§2.2） |
| 8 | 静默信号可零成本获得 | **部分成立**（成本按三侧分级，不是零成本） | 审批侧 `len()` 已有、只缺投影；turn/会话侧容器无枚举接口，需先补 `len()` / 迭代；同步侧 `SyncEngine` 无 in-flight 字段，需新增状态位。问题侧 `list_pending_questions` 已投影（§2.4） |
| 9 | `sleep` 可作为静默信号的替代 | **不成立** | 多集成测试 target 的构建负载下必然 flaky（§5.2） |
| 10 | 事件外流可零改动复用 | **部分成立**（抽象已有、缺 tee） | turn 域已有 `EventSink` trait + `TauriEventSink` 生产实现 + `RecordingSink` 测试实现；全局事件走 2 个自由函数（签名 `impl Serialize + Clone`，38 处调用点零改动）；仍缺 tee 组合与进程外消费者，快照侧无 `seq`、缺跨面 `correlationId`（§2.5） |
| 11 | 「重置后无脏文件」可由文件系统断言覆盖 | **成立，但需残留清单投影** | 断言需要「本该消失却还在」的集合，纯文件遍历无法区分（§3） |
| 12 | 种子 / 重置 / 快照命令可以进 release | **不成立** | 安全事件，不可谈判；vault 明文面使其后果放大（§5.3） |
| 13 | 进程内 harness 与进程外 driver 是替代关系 | **不成立** | 两者是分层关系：语义面 vs 渲染面（§1.1、§6） |
| 14 | UI 渲染面可自动化 | **成立**，但投入最大、收益最窄 | 需 selector 稳定性 + 图像对比基础设施；`dom-identifier-spec.md` 已定 `data-<域>-id` 约定，存量标识未收口（spec 自列 N1–N7 违规），`data-testid` 检索 0 处（§3、§5.1） |
| 15 | 系统弹窗可自动化 | **不成立** | 生物识别 / 钥匙串授权 / UAC / OAuth 均在信任边界之外（§6） |
| 16 | 「可代劳」等于「可替代人」 | **不成立** | 观感类验收仍属人工（§6） |
| 17 | 七项支持中唯一的地基是「可构造」 | **成立** | 其余六项都以「能起一个 App」为前提（§4） |
| 18 | 口径取「向 agent 开放操控」还是「agent 在开发期自测」 | **前者不成立**，本文主体取后者；后者不等于 `debug_assertions` | 前者是产品能力，与测试面方向相反（§1.5 三条方向性冲突）；后者由 `dev-hooks` feature 承载 |

一句话：**「可代劳」的可达形态是「语义面机器判定 + 渲染面有限自动化 + 观感面人工」，不是「全流程无人」；当前硬缺口已从「装配层未参数化」收窄为「进程内 mock 驱动缺位（Fatal 5 项装配 + `tray` 的 panic 点 + 无按集合裁剪入口）+ 隔离单位未建立」，而路径所有权仍分散在 `cmd/` 层 11 个调用点。** 11-29 三轮复核又削掉两块原先记为缺口的东西：**装配侧的状态投影已经齐备（命令 + 事件 + 三态 + 失败原因，§2.4），可观测侧的抽象与测试实现都已存在（`EventSink` + `TauriEventSink` + `RecordingSink`，§2.5）**——于是七项支持里真正「从零建」的只剩可构造与可隔离，其余五项都退化为「套用已有范式 / 组合已有零件」。

---

## 1 口径

### 1.1 为什么「agent 可操控测试」不能作为一个词判定

它同时指向四个面。四者的驱动方式、覆盖范围、对内部支持的要求完全不同，混在一起计只能得出「做不了」或「全都能做」两种伪结论：

| 面 | 覆盖什么 | 需要什么内部支持 | 当前是否成立 |
|---|---|---|---|
| **语义面** | 命令语义、状态机、事务、加解密、同步、错误映射 | 进程内可构造的 App + 可枚举的命令 + 可判定的静默信号 | **否**（无 `tauri` test feature；入口已参数化，缺 mock 驱动） |
| **装配面** | 插件挂载、feature 开关、ACL、产物隔离 | 可注入的依赖 + 产物探针 | **部分**（探针 32 条已有、`boot::Registry` 注入已落地；`dev-hooks` 未建立） |
| **渲染面** | 布局、DPI、交互反馈、动画 | 进程外驱动 + selector 约定 + 截图对比 | **否**（无进程外驱动；截图能力已有，selector 约定已立、存量未收口） |
| **观测面** | 判定「做对了没有」 | 事件外流 + 状态快照 + 日志 + 取证 | **部分**（日志与截图已有，事件外流仍只到 webview） |

关键核对：**语义面与渲染面不是同一套基础设施的两档强度，而是两套不同的驱动方式**。语义面要的是「App 作为对象」，渲染面要的是「App 作为像素」。把渲染面当作语义面用，会得到「点得动但断言不了」的测试；把语义面当作渲染面用，会得到「断言得准但看不见用户所见」的测试。

### 1.2 三个成本项

沿用可选特性分析的分项口径（FEATURE-ZERO-COST-MOUNT-ANALYSIS.md（已归档）§1.2），把「为 agent 提供支持」的改动分成三项：

| 记号 | 定义 | 是否可归零 |
|---|---|---|
| **D 声明成本** | 让系统知道「存在这个测试面」：feature 开关、DTO 契约、事件名 | 不可归零，但可固定（每项 1~2 行） |
| **M 装配成本** | 让测试面在运行期生效：依赖注入、命令注册、挂载 | **调用型部分可归零**：`feature_mounts.rs` 已证明「core 只遍历、不调名」可行 |
| **B 本体成本** | harness 自身的代码：用例、夹具、断言、取证 | 不设上限，计入测试自身 |

核对：**「给 agent 提供支持」不等于「在 core 里到处加 debug 分支」**。M 的调用型部分在本仓库已有现成范式可复用（`feature_mounts.rs` 的 `mounts()` 表 + `plugins.rs` / `lifecycle.rs` / `boot/build/state.rs` 三处遍历），因此这部分成本已被前序工作预支。

### 1.3 七项支持的定义

| 支持项 | 一句话定义 | 缺了会怎样 |
|---|---|---|
| **可构造** | 能在进程内起一个功能完整的 App，且不依赖真实用户目录与真实桌面会话 | agent 只能点真机，无法并行、无法重复、无法隔离 |
| **可枚举** | 能拿到命令清单与事件清单，而不是靠读源码猜 | agent 只能覆盖它恰好知道的命令，新增命令永远测不到 |
| **可注入** | 路径、时间、随机、网络、系统能力（生物识别 / 快捷键 / 托盘）都可替换 | 同一用例两次运行结论不同，断言写不出来 |
| **可判定** | 能回答「当前有没有进行中的工作」，而不是靠等 | 等待靠 sleep，失败率与用例时长正相关 |
| **可观测** | 事件能外流、状态能快照、时序有身份 | 只能断言终态，无法断言顺序与因果 |
| **可取证** | 失败时自动落盘日志、事件 trace、快照、截图 | agent 无法自我修正，只会重试 |
| **可隔离** | 测试面在 release 产物中零残留，且有探针证明 | 安全事件；vault 明文面使其后果放大 |

### 1.4 为什么「加一个 AI 入口」不是答案

本仓库的 agent 工具链（`src-tauri/src/tool_setup.rs`）是**产品功能**：它服务于用户，走审批网关、权限授予、审计链路。测试可操控性服务于开发者，需要**绕过**审批与 UI。两者方向相反：

- 产品入口经由 `ToolGateway` / `ToolPipeline` / `ApprovalPrompter`，因此它无法用来驱动「审批弹窗本身」的测试；
- 测试面需要直接进入命令层，因此它天然是后门，与 release 的隔离是前置条件。

把两者混谈，会得出「做一个 chat 命令让 agent 自己点」的伪结论——那条路径既测不了审批（它就是审批的执行者），也测不了启动流程（它运行在启动完成之后）。

### 1.5 两个口径：开发期自测，还是向 agent 开放操控

「agent 可操控测试」有两种读法。两种读法的成本口径互不通用，因此本文主体取第一种，并在文首口径里写明，否则后文所有「成本」都会被按错的口径计价：

| 口径 | 形态 | 消费者 | 产物归属 | 本文核对 |
|---|---|---|---|---|
| **A 开发期自测** | agent 在开发环境跑 harness 用例、读失败产物自我修正；操控面由 `dev-hooks` feature 承载 | 开发者与 agent（开发期） | 不进 release，且需被探针证明不存在 | **本文主体口径** |
| **B 向 agent 开放操控** | 运行期把命令与事件开放给 agent，agent 驱动真实 App | 用户场景中的 agent | 进入 release，成为产品能力 | **不成立**（§1.4、§5.3） |

口径 B 不成立的三条理由都是方向性冲突，不是「以后再说」：

1. **方向相反**：产品入口经由 `ToolGateway` / `ApprovalPrompter`，测试面要绕过它；同一个面无法同时服务两种方向（§1.4）。
2. **信任边界**：release 中的操控面即后门，ACL 一旦授权，窗口内任意前端代码可调用（§5.3）；vault 明文面使后果不可撤回。
3. **B 会取消判据**：口径 B 的操控面本就在 release 里，「零残留」无对象可断言，于是「可隔离」从「可验证」退化为「承诺」——而承诺恰好是本文拒绝的证明形态。

一处需要澄清的相邻误读：**口径 A 不等于 `debug_assertions` 口径。**debug 构建同样可能被分发（内测包、崩溃复现包），因此「测试面只存在于 debug 构建」既不能保证安全，也不能证明 release 干净。这正是 §8 形状 5 把隔离单位取为 feature 而非 `debug_assertions` 的原因：feature 让 release 构建也能生成、也能被探针断言。

由此，口径的一句话是：**操控面是开发期资产，agent 是它的消费者而不是它的产品化承载者；它成立的证据不是「debug 里有」，而是「release 里被证明没有」。**

---

## 2 代码事实快照（2026-11-29 复核）

> 本节记录 2026-11-29 的复核结果，取代 2026-11-20 的原始快照。**不跟踪修复进度**；代码演进后以当时代码为准。11-20 的原始数值仅在与 11-29 形成对照时保留。

### 2.1 可构造性

| 事实 | 证据 | 数值 |
|---|---|---|
| 构造入口已参数化 | `src-tauri/src/lib.rs` 的 `run(clock: boot::BootClock, dirs: app_dirs::AppDirs)` | **1 条 / 2 参数**（11-20 为无参 `run()`） |
| 装配改为表驱动 | `src-tauri/src/boot/resources.rs` 的 `RESOURCES` 表 + `src-tauri/src/boot/runner.rs` 遍历装配 | **17 项** |
| 能力注入走注册表 | `src-tauri/src/boot/registry.rs` 的 `Registry::inject`；读取侧 `src-tauri/src/boot/access.rs` 的类型化访问器 | 1 个注入点 / 1 组访问器 |
| managed state 装配点已拆分 | `.manage()` 分布：`boot/build/state.rs` 6、`cmd/vault/mod.rs` 7、`lib.rs` 3、`plugins.rs` / `boot/build/attachments.rs` / `boot/build/storage.rs` / `feature_plugins/serial_debug_plugin.rs` / `feature_plugins/timekeeper_plugin.rs` 各 1 | **21 处 / 8 文件**（11-20 为 17 处 / 3 文件，原集中在 `setup.rs`） |
| 路径解析仍有分散残留 | `cmd/` 层生产 `AppDirs::resolve()` | **11 处**（11-20 为 10 处） |
| 库层注入缝已存在 | `AppDirs::with_bases(data, local)`，注释写明「测试注入」 | 1 处 |
| `tauri` 未开 test feature | workspace 依赖 `features = ["tray-icon", "macos-private-api", "protocol-asset"]`，无 `test` | **0 处 test** |
| dev-dependencies 无测试装配件 | 未见 `mock_builder` 等测试装配依赖 | 未新增 |

核对：**可构造性从「入口无参数」收窄为「缺 mock 驱动 + `cmd/` 层残留 11 处 `resolve()` + 21 处 managed state 的构造副作用需降级」。**两处结构变化值得注意：其一，装配从 `setup.rs` 单文件拆到 `boot/build/*` 与各特性插件，于是「哪些 state 需要假实现」变成一张可读清单（`RESOURCES` 17 项），而不是靠翻 `setup.rs` 逐个找；其二，`Registry::inject` + `boot::access::*` 让「谁能取到什么能力」在类型层面显式，这同时是 `g5_command_layer_uses_accessors` 门禁的对象（§2.7）。

补充事实：11-20 记录的「`log_plugin()` 在 Tauri 初始化之前自行解析目录」已失效——`plugins::attach(builder, &dirs)` 把 `AppDirs` 传进 `log_plugin(dirs)`，日志落点与数据落点现在同源注入，因此 harness 注入数据根时不会再把日志写进真实用户目录。剩余的分散解析集中在 `cmd/` 层 11 处（`vault` 4、`storage` 5、`attachment` 1、`mascot_asset` 1），`main.rs` 的 1 处是唯一合法入口。

**装配失败语义已分档（11-29 新增核对）**。`boot/resources.rs` 的 `severity()` 由集合成员派生，`boot/runner.rs` 按档分派，因此 17 项能力在 mock 环境下的阻力不是均匀的，可以逐项归类：

| 档位 | 资源 id | 数量 | `runner.rs` 的行为 | mock 环境下的实际阻力 |
|---|---|---|---|---|
| **Fatal** | `dirs`、`i18n`、`storage`、`runtime_state`、`orb_shell` | 5 | `stage(...)?` 传播错误 → `run_boot` 中止 | `dirs` 注入 `AppDirs` 即可过；`storage`/`runtime_state` 需真实 DB 或内存实现；**`orb_shell` 走 `create_window` + `show_window`，是唯一必须真实建窗的 Fatal 项** |
| **Degraded** | `boot_conf`、`feature_on_setup`、`attachment_store`、`orchestration_ledger`、`orchestration`、`tool_runtime`、`tray`、`window_main`、`storage_maintenance` | 9 | `stage_ignored` 吞错误，启动继续 | 多数返回 `Result`，失败可降级；**但 `tray` 例外，见下** |
| **Ignore** | `screen_inspection`、`shortcuts`、`mcp_start` | 3 | `stage_best_effort` 只 warn | `register_global_shortcuts` 内部失败仅 `log::warn`；两项 `spawn` 线程不阻塞启动 |

据此修正 §3 与 11-20 的一处粗判：**「托盘 / 快捷键 / 窗口 / 巡检 / 工具注册表需全部降级，否则一启动就 panic」并不准确。** 真实形态是三种，而非一种：

1. **会 panic 的只有 `tray`。** `tray.rs` 的 `create_tray` 对每个 `MenuItem::with_id` 都用 `.expect(...)`，并在 `TrayIconBuilder` 上 `.icon(app.default_window_icon().unwrap().clone())`；该值取自构建配置的 `bundle.icon`，mock 上下文不提供图标时 `default_window_icon()` 返回 `None`，`unwrap()` 即 panic。这是**唯一**一处「`severity` 声明为 Degraded、实现却在降级前 panic」的不一致——降级语义在 mock 环境下被绕过，必须先把它改成 `Result` 或按 cfg 排除。
2. **会优雅失败的是 `orb_shell`。** `create_window` / `show_window` 返回 `Result`，经 `CapErr::build` 归入 Fatal，`run_boot` 以 `?` 中止而非 panic——但它是启动唯一入口（`PRIMARY_ENTRY`），中止即等于「App 没起来」，所以它才是 R1 的硬骨头。
3. **天然可降级的是其余 15 项**：`shortcuts` / `screen_inspection` / `mcp_start` 只 warn，其余 Degraded 项返回 `Result`。其中 `storage_maintenance` 虽可降级，却会 `std::thread::spawn` 真实巡检线程，若 `dirs` 未注入干净根，它会写进真实用户目录——这是「降级 ≠ 无副作用」的一例。

由此 R1 的最小可行装配被收窄为一条可计算的清单：**Fatal 5 项必须成功（其中 4 项靠注入、1 项靠「不建真窗」），其余 12 项允许失败**。但 `run_boot` 这条全表路径无条件遍历全部 Boot 泳道项、没有「按集合裁剪」的参数，因此沿此路径「允许失败」只能靠各项自身返回 `Err`，不能靠 harness 跳过——这是 mock 驱动缺位的具体含义之一，比「17 项都要假实现」精确得多。另一条路径见下段。

**分档不只写在代码里，也在运行期可读（11-29 三轮新增）**。`Registry::build` 在每次真实迁移处发 `STARTUP_CAPABILITY_CHANGED`（载荷 `CapabilityStateDto`，`Pending / Ready / Failed` 三态 + `Failed` 带 `message`），`Registry::snapshot()` 又经 `get_capability_states` 命令全表返回。因此上表三档在运行期可被读回：

| 档位 | 走 `run_boot`（全表） | 走 `ensure(id)`（单项，`boot::registry` 导出） | 对 harness 的意义 |
|---|---|---|---|
| Fatal | 失败 → `?` 中止，进程到不了可查询状态 | 失败 → 槽位 `Failed` + `message`，**进程仍在** | 全表路径下失败只能靠退出码 / 日志判定；**单项路径下反而可读回** |
| Degraded | 失败 → 槽位 `Failed`，启动继续 | 同上 | 可直接断言「预期降级项确实为 `Failed` 且原因符合预期」 |
| Ignore | 同上，但语义上「不关心」 | 同上 | 可断言「不因它中止」，不必断言状态值 |

这里有一处需要更正「无按集合裁剪入口」的表述：**全表入口（`run_boot`）确实没有裁剪参数，但单项入口 `ensure(id)` 已经存在并且是导出的**（`boot/mod.rs` 的 `pub use registry::{ensure, run_idle, Registry}`）。因此 harness 可以绕开 `run_boot`，按需逐项 `ensure`，从而同时获得「集合可裁剪」与「Fatal 项失败可读回」。真正缺的不是裁剪能力，而是**「哪些项该被装配」这份清单的声明位置**——它现在硬编码在 `RESOURCES` 与泳道里，harness 侧没有可传入的集合。

`boot/access.rs` 的访问器是纯读（`slot()` 取不到即 `NotReady`，注释「不 panic、不隐式装配、不回落默认实例」），因此「读了就装配」不会发生；这也解释了为什么 `cmd/` 层能在不触发装配的情况下返回错误——装配时机由 `run_boot` / `ensure` / `run_idle` 三条路径决定，访问器不在其中。

由此，R1 的最小可行装配不再只是「Fatal 5 项必须成功」这一条清单，而是**两条可选路径**：走 `run_boot` 则必须让 Fatal 5 项全部成功（否则进程中止且不可读）；走 `ensure` 逐项则任何一项失败都可读回，代价是 harness 要自己承担「装配顺序」这份知识。前者的知识在代码里（泳道），后者的知识在 harness 里——**这正是「按集合裁剪入口」缺位的实质：不是缺机制，而是缺一处双方都认的清单**。

**「清单」的可参照形态（11-29 四轮新增，外部实证）**。参考项目的 MCP 工具层把同一件事拆成三个互不耦合的组成，说明清单不必是一份独立文件：

| 组成 | 参考项目的形态 | 对应本仓库的落点 |
|---|---|---|
| 每项自声明所属组 | 工具定义上带 `capability` 字段，共 12 组（含 `core-navigation` / `core-tabs` / `core-input` / `core-install`）；另有独立的 `type` 轴（`input` / `assertion` / `action` / `readOnly`） | `RESOURCES` 每项加一个 `group` 字段。`severity()` 已经是「实现侧自述」（失败了要不要中止），`group` 是「消费侧选择」（harness 要装哪几组），两轴正交 |
| 过滤由「恒开组 + 传入集合」派生 | `filteredTools` 的实现是：`capability` 以 `core` 开头恒保留，其余看传入的 `capabilities` 是否包含 | 构造入口的 deps 结构体加 `groups` 参数；`dirs` / `i18n` / `storage` / `runtime_state` / `orb_shell` 归入恒开的 core 组 |
| 声明与分发同源 | 同一份工具定义既生成对外 schema，又是分派依据，无第二份副本 | 与 §8 形状 3 的「常量表即真源」一致；`commands.contract.ts` 只作为第四个消费方，不另立清单 |

因此上段那句「缺一处双方都认的清单」可以收成一条可执行的形态：**清单 = 每项一个 `group` 字段 + 构造入口一个 `groups` 参数 + 一条「恒开组优先」的过滤规则**。这样不必新增文件，也不必让 harness 自己维护装配顺序（顺序仍由泳道给出，`ensure(id)` 逐项路径保留），清单与机制是同一处声明。

一处限定必须写明：**「表即真源」成立的前提是动作集合封闭。**参考项目另有一个开放动作空间的实现（browser-use 1.0）**主动删掉了动作注册表**，改为让模型在常驻 REPL 里直接写 Python，理由是「模型自己驱动浏览器」。本仓库的命令层是封闭集合，因此「表即真源」的结论成立；但若将来出现开放集合的命令面，这条前提即失效，不能照搬。

### 2.2 可枚举性

| 事实 | 证据 | 数值 / 形态 |
|---|---|---|
| 命令真源唯一实现 | `src-tauri/tests/support/command_source.rs`，注释写明「命令真源解析的唯一实现」，供 `command_contract.rs` 与 `assembly_contract.rs` 共用 | **1 处**（11-20 为 3 处独立解析） |
| 命令清单生成物 | `src-tauri/tests/command_contract.rs` 的 `export_commands_contract` 派生 `src/types/commands.contract.ts` | 生成物，非手写 |
| 前端旧解析已删 | `src/test-utils/rustCommands.ts` 已不存在，前端改读生成物 | **0 处**手写解析 |
| 运行期可枚举 | `generate_handler!` 仍是宏展开，产物中无运行期命令清单表 | **仍不可** |
| 分维度门禁保留 | `crates/assistant-vault/tests/command_gate.rs`（前置条件）、`tests/assembly_contract.rs`（注册分区 / ACL 对账）、`tests/command_contract.rs`（声明 ↔ 注册对账） | 3 组，均读同一真源 |

核对：**可枚举性的缺口已从「缺单一来源」转为「缺运行期可读表」。**11-20 判定的「三份独立解析同一真源」已收敛：`command_source.rs` 是唯一实现，`commands.contract.ts` 是唯一生成物，前端不再自己解析源码。三组门禁保留是合理的——它们守的是不同维度（前置条件 / 注册分区 / 声明对账），形态从「各自解析」变成「读同一份解析结果后断言」。

由此本文不再手数命令条数：**条数由 `commands.contract.ts` 生成物给出**（11-20 的 157 条仅供对照），避免快照数值随代码漂移而失效。剩余缺口是：`generate_handler!` 展开后运行期没有可遍历的命令表，agent 只能读生成物，不能在进程内枚举。

### 2.3 可注入性

| 依赖 | 现状 | 形态 |
|---|---|---|
| 时间 | `Clock` trait；`ClockRuntime` 方法签名收 `now_ms` 参数；测试替身 `FixedClock` / `StepClock`（`crates/assistant-agent/src/kernel/ports/test_doubles.rs`） | **已有缝** |
| 路径 | 库层 `AppDirs::with_bases` 有缝；装配入口 `run(clock, dirs)` 已传参；`cmd/` 层 11 处 `resolve()` 仍绕过 | **缝已接线到入口，未接线到命令层** |
| 审批 | `ApprovalPrompter` trait；`DenyAllApprovalPrompter` 生产兜底；`SlowApproval` 测试替身（`tests/approval_timing.rs`） | **已有缝** |
| 网络 | provider `base_url` 是配置字段（`ProviderKind::Custom { base_url }`、`client::url::resolve_api_base` 归一）；测试侧 `ScriptedAdapter` + `ScriptedResponse`（`base_url: "scripted://local"`） | **已有缝（配置级 + 替身级）** |
| 工具执行 | `ToolExecutionPort` trait + `ScriptedToolExec` 替身 | **已有缝** |
| 事件外流 | `EventSink` trait（`kernel/ports`）+ `TauriEventSink` 生产实现（`adapters/event_sink.rs`）+ `RecordingSink` 替身（同一 `test_doubles.rs`） | **已有缝（trait + 生产 + 替身三者齐备）** |
| 存储 | `InMemoryStore` 替身 | **已有缝** |
| 截图 | `screenshot/capture` 的 `CaptureBackend` trait + `XcapBackend` 生产实现；`ScreenshotState::with_backend` 注入 | **新增缝** |
| 随机 | 未见注入点；ID / 盐 / nonce 由各领域自行生成 | **无** |
| 系统能力 | 生物识别 / 全局快捷键 / 托盘仍在装配期直接注册 | **无 stub** |

核对：**可注入性在领域层已相当完整**——时间、路径（到入口）、审批、网络、工具执行、事件、存储、截图八类都有 trait 缝或替身。11-20 判为「网络无 base-url 覆盖入口」的结论已失效：`base_url` 既是配置字段，测试侧还有 `scripted://local` 假适配器。

缺口集中在两处：(1) 路径缝已到入口但未到 `cmd/` 层（11 处）；(2) 系统能力（生物识别 / 快捷键 / 托盘）无 stub——后者正是 §6 的不可自动化边界项，不是遗漏。

### 2.4 可判定性

| 事实 | 证据 | 含义 |
|---|---|---|
| 会话状态容器已存在 | `SessionStates` 仍为 managed state（`.manage()` 21 处 / 8 文件，分布见 §2.1） | 空闲与否可由它推导 |
| 轮次任务容器已存在 | `TurnTasks` 同上；`is_busy(conversation_id)` 已实现「存在当前代际且令牌未取消」的互斥判定 | 忙碌与否可按会话判定，但**无总数** |
| 两者均无对外投影 | 无对应命令、无对应事件；且容器**无枚举接口**——`SessionStates` 仅 `get` / `can_start_new_turn`，`TurnTasks` 仅 `is_busy` / `current`，均按 `conversation_id` 单点查询 | agent 既拿不到、也无法列出「有哪些会话在跑」 |
| 问题侧已投影 | `list_pending_questions` 命令（`cmd/agent/mod.rs`，按 `conversation_id` 取快照） | 挂起提问可查（11-20 判「无投影」已失效） |
| **装配侧已完整投影** | `Registry::snapshot()` → `get_capability_states` 命令（`cmd/startup.rs`）+ `STARTUP_CAPABILITY_CHANGED` 事件（`registry.rs` 的 `emit`，只在真实迁移处发）；三态 `Pending / Ready / Failed` 且 `Failed` 带 `message`（失败原因） | **命令 + 事件 + 三态 + 原因，四件齐备**（11-20 完全未记录） |
| 审批侧未投影 | `PendingApprovalRegistry` 有 `len()`（`adapters/approval.rs`），但无命令 / 事件 | 挂起审批数不可查 |
| 同步在途无计数 | `SyncEngine`（`assistant-vault/src/sync_engine/mod.rs`）字段只有 `git_sync` / `vault_file` / `config` / `pending_removals`，无任何 in-flight 标记 | 同步完成不可判定；**不是「读取已有字段」，而是要新增字段** |

核对（11-29 修正）：11-20 把可判定性整体判为「成本最低、缺的只是一个聚合读入口」，这条需要按容器接口拆分，因为三侧的起点并不相同：

| 侧 | 现状 | 缺什么 | 成本 |
|---|---|---|---|
| **审批** | `PendingApprovalRegistry::len()` 与 `ApprovalWaitRegistry::len()` 均已有（`adapters/approval.rs`） | 只差一个投影命令 / 事件 | **最低**——与 `list_pending_questions` 同型，纯投影 |
| **turn / 会话** | `TurnTasks::is_busy(id)`、`SessionStates::can_start_new_turn(id)` 已可按会话判定 | 容器无 `len()` / 迭代接口，只能按 `conversation_id` 单点问 | **中**——需先给两个容器加枚举接口，再投影 |
| **同步** | `SyncEngine` 无 in-flight 字段 | 需新增计数或状态位，并在 sync 入口置位 / 清零 | **最高**——不是读取，是新增状态机 |

由此得到两条 11-20 没有的结论：

**其一，「无进行中工作」不必是全局聚合，按会话查询已经成立。**`TurnTasks::is_busy` 与 `SessionStates::can_start_new_turn` 都接受 `conversation_id`，而测试场景通常知道自己在操作哪个会话，因此最小形态是 `debug_wait_idle(conversation_id)` 而非全局 `app-idle`；全局聚合只在「测试不持有会话 id」时才需要，届时才要补容器枚举。

**其二，本仓库已有两种投影范式，R3 缺的不是范式而是覆盖面。**问题侧是「命令 only」（`list_pending_questions`），装配侧是「命令 + 事件 + 三态 + 失败原因」（`get_capability_states` + `startup:capability-changed`），后者更完整且已证明「迁移处发事件」这一形态可行。因此 R3 的剩余工作是**把同一范式套到 turn / 审批 / 同步三个容器**，而不是设计新形态——形态风险为零，剩下的是字段补齐与容器枚举接口这类机械工作。

**其三，可判定性有两条轴，上文三侧成本表只覆盖了一条（11-29 四轮新增，外部实证）**。上表回答的是**终态判定**——「全局还有没有在途工作」；参考项目还提供了一条更便宜的**前置判定**——「目标此刻可操作吗」。两者合起来才是完整口径：

| 轴 | 问什么 | 本仓库现状 | 参考项目的对应物 |
|---|---|---|---|
| **终态判定** | 还有没有进行中的工作 | 三侧成本不同（上表） | 无直接对应（浏览器侧没有「应用级在途」这一概念） |
| **前置判定** | 这条命令此刻能否执行 | **vault 命令已有**：`PRECONDITIONS` 三档 `None` / `AnyState` / `Unlocked`，且由 `command_gate.rs` 守（`Unlocked` 命令必须有一次 gate 调用、`AnyState` 必须触碰 state） | 动作内建的可操作性谓词（可见 / 稳定 / 可接收事件 / 启用 / 可编辑），等待写在动作内部而非用例里 |

由此得到一处此前未记录的缺口：**前置判定轴只覆盖 vault 命令，宿主侧命令没有对应探针。**这与 §7「前置条件覆盖」一行是同一件事的两面——那一行记的是「判据缺探针」，这里记的是「口径缺一轴」。补齐形态不需要新设计：把三档前置条件从 vault 侧推广到宿主命令表（`command_source.rs` 已能读命令声明），harness 便可在发动作前先问「此刻能否执行」，而不是等它失败后重试。

**其四，静默信号还有一档更便宜的形态：命令边界的事件差（11-29 四轮新增）**。参考项目的每个动作都自带一行判定（`navigated to <url>` / `page changed` / `no change`），实现是动作前后对页面状态计数求差——它必须注入 DOM 探针，因为浏览器没有内部状态可读。**本仓库相反**：`RecordingSink` 是 `Mutex<Vec<TurnEvent>>` 的有序内存缓冲，事件本身即结构化对象，因此同一判定可以零探针实现：

```
命令边界铸 stepId → 事件经 tee 记入缓冲 → 本次命令产生的事件集合非空 ? changed : no change
```

这两档是分层而非替代：**事件差回答「这一条命令生效了没有」，全局空闲回答「整个用例可以断言终态了没有」。**多数用例的第一断言可以先用事件差，于是 R3 的最小可用形态从「给 `SessionStates` / `TurnTasks` 补枚举 + 给 `SyncEngine` 加状态位」降为「tee + 命令边界铸一个 `stepId`」；三个容器的补齐只对「需要全局聚合的用例」才有必要。附带一条：这与 §2.5 的 tee 是同一件改造——**tee 不只是取证，它同时是变更判定的数据源**，因此这档的成本接近零。

一条必须同时写下的限制（来自参考项目的实测记录）：安静期类启发式不可靠——它在任何带 Web Worker 或跨进程 iframe 的页面上都会跑满时限。本仓库的对应风险是「等一段时间没有新事件」同样会被后台任务打断（`storage_maintenance` 的巡检线程、同步轮询都会在「看似空闲」时继续发事件），因此**事件差只能用于「本命令引起的变化」，不能推广成「安静即完成」**。

顺带得到一条跨节结论：**装配面的可判定性已经成立，因此 mock 环境下的降级可被断言。**harness 起 App 后读 `get_capability_states`，即可断言「预期降级的项确实是 `Failed` 且带原因」，无需 grep 日志（§2.1 的 severity 分档因此不只是文档分类，而是可在运行期读出的状态）。这是 R1 与 R4 的交汇点：装配失败既不会静默，也不需要读文件。

反过来说：**在没有聚合入口的情况下，agent 只能等。**而「等多久」在任何有构建负载的机器上都是不可判定的（§5.2）。

### 2.5 可观测性

| 事实 | 证据 | 含义 |
|---|---|---|
| **turn 事件已有抽象出口** | `assistant-agent/src/kernel/ports/mod.rs` 的 `pub trait EventSink { fn emit(&self, event: TurnEvent); }`，同步、无返回值，注释写明「发射失败只记日志，不得让 turn 失败」 | **trait 已存在**（11-20 判「无抽象出口」已失效） |
| turn 事件的生产实现 | `adapters/event_sink.rs` 的 `TauriEventSink`；`emit_wire` 是唯一分派点（`EventRoute::Orb` → `emit_orb_only`，`Broadcast` → `emit_broadcast`） | 1 个实现 / 1 处分派 |
| turn 事件的测试实现已存在 | `kernel/ports/test_doubles.rs` 的 `RecordingSink`：`events()` 取回列表，`failing_after(n)` 模拟发射失败，`dropped_count()` 断言丢弃数（注释「失败必须可断言，不得静默」） | **录制式 sink 已有现成实现**（供 kernel 单测） |
| 全局事件走自由函数 | `protocol/events.rs` 的 `emit_broadcast(app, event, payload)` / `emit_orb_only`，签名均为 `impl Serialize + Clone` | 2 个定义 / **38 处调用点 / 25 个文件** |
| 出口仍只到 webview | 两者都走 `app.emit` / `win.emit`，无进程外消费者 | 进程外无消费 |
| 事件名常量 | `protocol/events.rs` **27 个** + 序列化调试 **2 个**（`serial_debug:rx` / `serial_debug:status`） | **29 个**（11-20 为 20） |
| 载荷序号已部分具备 | 流片段带 `seq`：`ChatDeltaPayloadDto.seq`、`AgentNodeEventDto.seq`、`SerialRxBatchDto.seq`；状态快照显式不带（`SessionStateChangedPayloadDto` 注释「不带 `seq`，它不是流片段」） | **流片段有、快照无** |
| 因果标识 | `attemptId` / `turnId` / `conversationId` 已在载荷中 | 可做粗粒度关联 |

核对（11-29 修正）：**可观测性的缺口从「缺一层抽象」变成了「缺组合与覆盖」。**11-20 判「无抽象出口、载荷无序号」，两条现在都部分失效：

1. **抽象已有，且已有测试实现。**`EventSink` trait 在生产侧由 `TauriEventSink` 实现，在测试侧由 `RecordingSink` 实现——这正是「旁路」需要的两半。因此目标形态里的 `EventSink` 旁路**不是新建抽象，而是加一个 tee 实现**（同时转发 `TauriEventSink` 与 `RecordingSink`）。这是组合成本，不是设计成本。
2. **但抽象只覆盖 turn 域。**`EventSink::emit` 的载荷是 `TurnEvent`，因此它覆盖 chat / agent / 压缩链路；`startup:capability-changed`、`storage:inventory-updated`、`vault:*`、`serial_debug:*` 等全局事件走 `emit_broadcast` 自由函数，不经过 trait。于是旁路入口实际有 **3 处**（`TauriEventSink::emit_wire` + 2 个自由函数），而非 11-20 记的 2 处。
3. **自由函数的签名让改造不必碰调用点。**`impl Serialize + Clone` 意味着可以在函数体内先 `serde_json::to_value(&payload)` 再分发给第二个消费者，38 处调用点 / 25 个文件**零改动**。这修正了「改造面 = 调用点数」的直觉——签名泛化的出口，改造面是函数体数。

剩余缺口有三处：快照侧无序号；跨面缺少统一 `correlationId`（`attemptId` 只覆盖 chat 链路，`turnId` 只覆盖 turn 链路）；全局事件没有 trait 化，因此 tee 要在两层各做一次。

一处需要注意的不对称：`RecordingSink` 是 `Mutex<Vec<TurnEvent>>` 的内存缓冲，`TauriEventSink` 是无缓冲直发。若 tee 直接组合两者，测试侧拿到的是**同一进程内的事件序列**，天然带全序；而 webview 侧的实际到达顺序不受保证。因此「事件顺序可断言」只在 tee 侧成立——这恰好是测试需要的口径，但也意味着**断言顺序的测试不能拿前端收到的顺序做基准**。

### 2.6 可取证性

| 事实 | 证据 | 含义 |
|---|---|---|
| 文件日志已接 | `plugins.rs` 的 `log_plugin(dirs)`：落 `dirs.logs()`（`local` 根），按 `debug_assertions` 分档（dev `Debug` + stdout target，release `Info`），`KeepSome(3)` + 10 MB 轮转 + `FileOpenStrategy::Rotate` + `clear_targets()` | 可读，但**是单文件轮转、无按 run 分目录** |
| 日志落点已挂在注入缝上 | `dirs.logs()` 来自 `AppDirs`，`main.rs` 已把 `resolve()` 收在唯一入口并作为参数传给 `run(clock, dirs)` | harness 注入 `AppDirs` 即改落点，**无需新增缝** |
| dev 档另有 stdout | `if is_dev { builder.target(Target::new(TargetKind::Stdout)) }` | **可直接抓子进程 stdout，无需读文件** |
| 崩溃转储已接 | `main.rs` 的 `assistant_crash::install(Some(dirs.crashes()))`；`crashes()` 与 `logs()` 同根（注释「诊断数据集中在一处」） | 有，且**落点同样挂在 `AppDirs` 缝上** |
| 截图能力已实现 | `screenshot/capture` 的 `CaptureBackend` trait + `XcapBackend`；`ScreenshotState::with_backend` 可注入；I35 截屏提问规格（已归档，已实现） | **有**（11-20 判「无」，已失效） |
| 图像处理依赖 | workspace `image = { features = ["png","jpeg","bmp","tiff"] }`，实际只用到编解码 + `imageops`（`resize_exact` / `crop_imm`） | 已有，**但无逐像素比较 / 感知哈希能力** |

核对（11-29 修正）：**取证链的三段（日志、崩溃转储、截图）现已齐备，且三段的落点全部挂在已有的两个注入缝上**——日志与崩溃走 `AppDirs`（§2.1 的路径缝），截图走 `CaptureBackend`（§2.3 的注入缝）。因此 R4 缺的确实只是「组装」，不是新缝：

| 段 | 落点来源 | 注入缝 | 按 run 归档的阻力 |
|---|---|---|---|
| 日志 | `dirs.logs()` | `AppDirs` | **单文件轮转**（`KeepSome(3)` / 10 MB / `Rotate`），没有 run 分目录；只能靠文件名带 run-id 或 teardown 复制日志尾 |
| 崩溃转储 | `dirs.crashes()` | `AppDirs` | 同上，文件名由 `assistant-crash` 决定，不在本仓库可控范围 |
| 截图 | `CaptureBackend` | trait 注入 | 无落盘归档，产物需测试侧自己写 |

由此得到一条 11-20 没有的结论：**「按 run 归档」在本仓库不是一个新机制，而是「让 `logs()` / `crashes()` 的基根指到 run 目录」。**由于 `AppDirs::with_bases(data, local)` 允许测试直接给出基根，把 `local` 指到 `<run-dir>` 就能让日志与崩溃自动落进 run 目录——路径缝已经把这件事的成本压到了「测试侧构造一个 `AppDirs`」，而不是「改造日志插件」。

但有一处必须显式处理：`log_plugin` 的 `file_name` 固定为 `assistant` / `assistant-dev`，轮转策略 `KeepSome(3)` 会删旧文件。因此**同一次 run 内多进程 / 多次重启会互相覆盖**，需要在 run 目录下再分一层进程或启动序号；这是测试侧的组织问题，不是产品侧缺陷。

**这一层用什么标识分层，已有先例（11-29 四轮新增，外部实证）**。参考项目把每步产物写成 `<工作区>/.browser-use/cells/<四位数>.txt`，并在后续 run 启动时**扫描已有编号取最大值续编**，注释写明「后续 run 的新 REPL 不得覆盖先前 cell 的文件」。可照搬的形态因此是：**run 目录内用零填充的单调编号分文件，编号由「扫描已有文件取最大 + 1」得出**，而不是由时间戳或进程号决定——时间戳在并发下会撞、进程号在重启后不可读、单调编号天然全序且可续编。这与 §2.5 的 `seq` 是同一类设计（序号必须可比较、可续），区别只是编号的持久化位置在文件系统而非内存。

另一处边界：`clear_targets()` 清掉了插件的默认 target（LogDir / Webview / Stdout），因此**不存在「日志同时写到别处」的隐式行为**——这是好事（落点唯一），但也意味着 release 档只有文件、没有 stdout，release 下的取证只能读文件。

11-20 把截图列为缺口，11-29 已不成立；但截图属于渲染面基础设施（§6），与语义面取证仍分开计——不能因为「有截图」就把渲染面记为可自动化。

### 2.7 可隔离性

| 事实 | 证据 | 数值 |
|---|---|---|
| `debug_assertions` 使用点 | `main.rs`（`windows_subsystem`）、`plugins.rs`（日志档位，2 处）、`window/create.rs`（1 处 `#[cfg(not(debug_assertions))]`） | **4 处 / 3 文件**，无一处是测试面（未新增） |
| 现有 dev-only 命令 | 无 `debug_` 前缀命令 | **0 条** |
| `dev-hooks` feature | workspace 与各 crate 的 `Cargo.toml` 均未见该 feature | **未建立** |
| 装配契约探针 | `src-tauri/tests/assembly_contract.rs`（A1–A3、A5–A8、B1–B12、G5–G6） | **22 条**（11-20 为 17 条；A4 缺位，B2 两个用例） |
| 启动路径门禁 | `src-tauri/tests/startup_contract.rs`（G1–G5，每项两用例） | **10 条**（11-20 未计） |
| 命令门禁 | `assistant-vault/tests/command_gate.rs` 的 `STATE_ACCESS` 4 项、`PRECONDITIONS` 3 项 | **2 组** |
| 访问器门禁 | `startup_contract.rs` 的 `g5_command_layer_uses_accessors`：`cmd/` 层出现 `Registry` 内部符号或直取已登记能力即失败 | **1 条** |
| 产物探针模式 | A1（注册文件无 cfg）、A2（特性 cfg 只在边界文件）、B1（挂载表无 cfg） | 已有范式 |

核对：**隔离能力的证据比 11-20 更强**：宿主 `tests/` 侧探针从 17 条增至 **32 条**（`assembly_contract.rs` 22 + `startup_contract.rs` 10），并新增 G1–G5 启动门禁与 `cmd/` 层访问器门禁；另有 vault 侧 `command_gate.rs` 3 条与 `command_contract.rs` 4 条（生成与对账）。访问器门禁尤其重要——它把「命令层只能经 `crate::boot::*` 取能力」变成了机器判据，而这正是 harness 需要的前提（命令层不再各自解析路径 / 各自取 state）。

缺口是 `dev-hooks` feature 尚未建立，因此「零残留」当前**无对象可断言**。A2（特性 `cfg` 只允许出现在 `cmd/mod.rs` 与 `<name>_plugin.rs`）与 B1（挂载表 0 处 cfg）仍是新增该 feature 时最直接的约束形态，不需要新判据。

---

## 3 逐点核对

| 支持项 | 目标形态 | 可达性 | 代价与风险 |
|---|---|---|---|
| **可构造** | 进程内 harness：`tauri::test::mock_builder()` + 注入 deps 的构造入口，不依赖真实桌面会话与真实用户目录 | **可**，且是唯一地基；入口参数化已落地，剩余是 mock 驱动与 state 降级 | 需开 `tauri` test feature 1 行、收口 `cmd/` 层 11 处 `resolve()`；`RESOURCES` 17 项已按 severity 分档（§2.1），全表路径需 Fatal 5 项成功、其余 12 项允许失败，且单项 `ensure(id)` 已导出，可逐项装配并读回失败（缺的是「装配集合」的声明位置，不是机制）。真正会 panic 的只有 `tray`（`default_window_icon().unwrap()`），`orb_shell` 是优雅失败但属唯一入口（`PRIMARY_ENTRY`），因此它是 R1 的硬骨头而非 `tray` |
| **可枚举** | 单一命令表 + 生成物，三组门禁读同一真源 | **已落地**（`command_source.rs` 唯一实现 + `commands.contract.ts` 生成物）；仍缺运行期可读表 | 剩余成本在「运行期枚举」：需把真源上提为产品侧常量表或加只读命令；现有真源位于 `tests/support`，属测试支撑资产，产品运行期不可见 |
| **可注入** | 路径 / 时间 / 随机 / 网络 / 系统能力五类可替换 | **大部分可**（时间、路径（到入口）、审批、网络、工具、事件、存储、截图八类已有缝） | 路径需从入口接到 `cmd/` 层（11 处）；随机与系统能力无现成缝，需新增；生物识别 stub 是硬需求（§6） |
| **可判定** | `debug_wait_idle(conversation_id)` 或 `app-idle` 事件，口径为「无进行中 turn + 无挂起审批 + 无在途同步」 | **可**，且已有两种投影范式可套用（§2.4）：装配侧「命令 + 事件 + 三态 + 原因」最完整，问题侧「命令 only」次之；成本三侧不同：审批最低、turn/会话中等、同步最高 | 口径按会话即可成立，不必先做全局聚合；口径不显式时，「无事件 N 秒」会退化成 sleep |
| **可观测** | tee 型 `EventSink`（生产 + 录制）+ 快照侧 `seq` + 跨面 `correlationId` | **大部分可**：`EventSink` trait 与 `RecordingSink` 均已存在（§2.5），缺 tee 组合与全局事件的 trait 化 | 旁路入口 3 处（`TauriEventSink::emit_wire` + 2 个自由函数）；自由函数签名为 `impl Serialize + Clone`，38 处调用点零改动；风险是 `seq` 进入 wire 会改 DTO 契约，需明确「仅测试面可见」还是「正式契约」——前者要求 cfg 隔离，后者要求 `contract:gen` |
| **可取证** | 失败时自动落 run 目录：日志尾 + 事件 trace + 状态快照（+ 渲染面截图） | **可**：三段齐备且落点全挂在 `AppDirs` / `CaptureBackend` 两个既有缝上（§2.6） | 「按 run 归档」= 把 `AppDirs` 的 `local` 基根指到 run 目录，非新机制；阻力是日志单文件轮转（需再分一层进程 / 启动序号）；快照受明文 egress 规则约束，不能含 vault 明文或密钥材料 |
| **可隔离** | `dev-hooks` feature + 产物探针证明 release 零残留 | **可**，且是唯一可验证形态 | 判据来源 D11 / D14；复用 A2 / B1 与 G1–G5 范式；无「先上线再删」路径（§5.3） |

核对：**七项里 4 项已落地或大部分落地（可枚举、可注入、可观测、可取证），2 项「已有零件、只缺投影或组装」（可判定、可取证中的组装），真正的硬缺口只剩 2 项：可构造（`tauri` test feature + 11 处 `resolve()` + Fatal 5 项装配）与可隔离（`dev-hooks` 未建立）。**与 11-20 的「5 项可成立、2 项受阻于同一根因」相比，结论从「受阻于装配层未参数化」变为「受阻于 mock 驱动缺位 + 隔离单位未建立」——装配层参数化这一根因已经消解。两处需要更正 11-20 的判断：**可判定不是「一个聚合读入口」那么轻**（审批最轻、turn/会话要补容器枚举、同步要新增状态字段，§2.4）；**可观测不是「缺一层抽象」**（`EventSink` trait 与 `RecordingSink` 都在，缺的是 tee 组合与全局事件的 trait 化，§2.5）。四轮补注一处：**可判定的最小可用形态可再降一档**——命令边界的事件差（§2.4「其四」），它复用 §2.5 的 tee、零探针；但终态判定仍需三计数聚合，两者是分层关系而非替代。

---

## 4 必要条件

以下五条构成一组彼此依赖的条件：任一条缺失，「agent 代劳」的形态即退化为「更快的盲目点击」。

| 判据 | 含义 | 违反后果 |
|---|---|---|
| **R1 进程内可构造** | 能在无真实桌面会话、无真实用户目录的条件下起一个完整 App | 只能驱动真机：不能并行、不能隔离、CI 上无法运行 |
| **R2 状态可枚举且单一来源** | 命令与事件的清单来自一张可读的表，而非多处源码解析 | 新增命令永远测不到；解析规则漂移后静默漏检 |
| **R3 存在可判定的静默信号** | 「无进行中工作」是一个可查询的状态，不是一段等待时间 | 等待退化为 `sleep`，失败率与用例时长正相关 |
| **R4 失败可自证** | 失败时自动产出可读的现场，无需人工复现 | agent 无法自我修正，只能重试；重试放大 flaky |
| **R5 隔离可验证** | release 产物零残留，且由探针证明而非承诺 | 安全事件；测试面即后门 |

**2026-11-29 承接状态**：**R2 已落地**——`command_source.rs` 成为枚举的唯一实现，`commands.contract.ts` 成为唯一生成物，三组门禁读同一真源（I83-consistency-gate-elimination-design.md 为规格依据，test-lifecycle-spec.md §7 为判据承接）。**R1 / R3 / R4 / R5 仍未承接**；其中 R1 的剩余缺口已从「入口无参数」收窄为「`tauri` test feature + `cmd/` 层 11 处 `resolve()` + 装配集合的声明位置」（全表与单项两条装配路径都已存在，§2.1），R3 已有两条投影先例（`list_pending_questions` 的命令 only、`get_capability_states` + `startup:capability-changed` 的命令 + 事件 + 三态）且成本按三侧分级（§2.4），R4 的三段基础设施已齐备且落点都在既有注入缝上、缺的只是 run 分层与 trace 组装（§2.6），R5 仍无 `dev-hooks` 这个可断言对象。

**R1 是地基**：R2 到 R5 都以「能起一个 App」为前提。这也是 §0 命题 17 的依据。

**R2 与 R3 是「可判定」的两半**：R2 回答「能做什么」，R3 回答「做完了没有」。只有前者，agent 能发出动作但不知道何时断言；只有后者，agent 知道何时结束但不知道有哪些动作。

**R4 与 R5 互为约束**：取证要求尽可能多的现场，隔离要求尽可能少的残留。两者的调和点是「取证产物落在测试运行目录、不进入产品数据目录」，而不是「取证靠减少隔离」。

---

## 5 反例推演

### 5.1 直接上进程外 driver

若跳过 R1 直接引入 `tauri-driver`（Windows 走 Edge WebDriver）：

- 它需要真实桌面会话。CI 上的无头环境不可用，本地并行多个实例会争抢焦点与全局快捷键（装配期的 `register_global_shortcuts`）；
- 它能验证「点了有反应」，但无法验证「数据库里没有脏文件」「vault 锁状态已重置」「anchor 已清空」——这些恰恰是 vault 手工验收的主体；
- 它需要为每个控件建立稳定 selector。`dom-identifier-spec.md` 已给出 `data-<域>-id`（身份）/ 裸属性（标记）/ `data-<状态名>`（状态）三类约定，但存量标识未收口（spec 自列 N1–N7 违规），且 `data-testid` 检索为 0 处，因此投入仍会先花在改组件上，而不是在测行为上。

核对：**进程外 driver 是渲染面的正确工具，但它不覆盖语义面。**先做它，得到的是「能点但断言不了」的测试套件，覆盖率数字好看而缺陷捕获率低。11-29 的复核把这条的措辞从「没有约定」修正为「约定已立、存量未收口」——约定存在降低了新增元素的成本，但不改变「先做 driver 仍不覆盖语义面」的结论。

### 5.2 用 `sleep` 代替静默信号

若不做 R3，改为「动作后等 3 秒」：

- 本 workspace 的集成测试 target 数量多（`src-tauri/tests` 与各 crate 的 `tests/` 均为独立 target，`Cargo.toml` 的 `[profile.dev]` 注释即以「80+ 集成测试 target」为由降级调试信息），每个静态链接整条依赖图，构建与 IO 负载波动大；
- `sleep` 过短在慢盘上失败，过长在本地浪费；两者的边界随机器漂移，因此失败会被误判为产品缺陷；
- 一旦出现 flaky，团队的处理方式是「重跑」，这会掩盖真实缺陷——比没有测试更糟。

核对：**`sleep` 不是静默信号的降级方案，是它的伪替代。**R3 的成本是聚合一个读入口，远低于长期 flaky 的代价。

**外部实证（11-29 四轮新增）**。参考项目把这条踩成了明文规则：其提示词直接写「不要加盲等（`time.sleep` / `wait()`）：动作与读状态本身会等页面」，并把「安静期」实现降级为仅用于「表单提交 / SPA 路由切换」这类没有可见 DOM 变化的场景；该实现自述**在任何带 Web Worker 或跨进程 iframe 的页面上都会跑满 10 秒上限**。这印证了本文的判断：**「等一段时间没有新动静」不是静默信号的降级形态，而是它在存在后台活动时必然失效的近似**。本仓库的后台活动更明确——`storage_maintenance` 的巡检线程与同步轮询都会在「页面看似空闲」时继续发事件，因此「无事件 N 秒」在本仓库比在浏览器侧更容易误判。上一节（§2.4）之所以把「事件差」限定为「本命令引起的变化」，依据即在此。

### 5.3 测试命令不做隔离

若 `debug_seed` / `debug_snapshot` / `debug_reset` 无条件编译进 release：

- 它们能读写 vault 目录与安全库，等价于在产品中留一个明文入口；`I9-vault-plaintext-egress-spec.md`（已归档）的全部约束在此被绕过；
- 命令一旦进入 ACL 授权，该窗口内**任意前端代码**（含被注入的第三方脚本、开发者工具控制台）即可调用，权限边界从「命令名」退化为「窗口」；
- 「先上线再删」在实践中不成立——release 产物一旦分发即不可撤回。

核对：**R5 没有折中形态。**且它可被机器守住：A2 已规定特性 `cfg` 只允许出现在边界文件，B1 已规定挂载表 0 处 cfg，新增 `dev-hooks` 沿用同构约束即可，不需要新判据。

**外部实证：参考项目把承诺主动降级（11-29 四轮新增）**。参考项目没有采用「给命令加权限即安全」的思路，而是把承诺明确降级：其域名守卫的模块注释首句即「浏览器可以导航到哪里」，末句写明「这是给对齐模型的守卫，不是沙箱：子资源（fetch / 图片 / iframe）不过滤」；秘密数据以占位符注入、只在匹配的焦点帧内解析，并在文档里直言「不是沙箱：模型写的代码可以读到它们」。这与本文拒绝「承诺型证明」同构，并给出一条可挂到 R5 的子条件：

- **通道自身需要令牌与允许清单**，不是只有 feature 开关——本文上段说的「权限边界从命令名退化为窗口」，外部项目的应对是把边界下沉到「通道 + 作用域」，而不是假装窗口可信；
- **种子 / 快照类命令只接受占位符引用、不回传明文**，与 `I9-vault-plaintext-egress-spec.md`（已归档）的约束同向。

这两条不改变 R5 的本体（零残留仍需探针证明，不是承诺），但把「隔离」的语义从「不可达」修正为「可达但受作用域约束」——这与外部项目的措辞一致，也解释了为什么「加令牌」不能替代「release 零残留」：令牌约束的是调用者，探针证明的是产物。

### 5.4 把命令表写成 cfg 分支

若命令表按「开 / 关」两态各写一份：

- 违反 A2：特性 `cfg` 出现在边界文件之外，装配契约直接失败；
- 若为规避 A2 而把表放在 `<name>_plugin.rs` 内，则表与插件名绑定，宿主命令（条数以 `commands.contract.ts` 生成物为准）无处安放；
- 表的两种形态会让「表 ↔ `generate_handler!`」对账在两种构建下得出不同结论，判据失去意义。

核对：**命令表只能是 cfg-free，与 `feature_mounts.rs` 的 `MOUNTS` 同构。**这正是 `FEATURE-ZERO-COST-MOUNT-ANALYSIS.md` §4.2 已给出的硬约束：表要 cfg-free，就与开关无关，关闭态的差异只能落在特性边界文件内部。

---

## 6 不可自动化边界

以下四类**不是「以后能做」，而是「原则上不可自动化」或「需要专用基础设施」**。把它们计入「agent 代劳」的覆盖率，会得出虚高的数字。

| 类别 | 具体项 | 为什么不可自动化 | 处置 |
|---|---|---|---|
| **系统弹窗** | Windows Hello / 钥匙串授权 / UAC / 第三方 OAuth | 弹窗在应用信任边界之外，由操作系统或第三方渲染；自动化它等于绕过用户授权 | 以 stub 处理（`biometric` 注入假实现）；OAuth 用本地回调桩 |
| **观感** | 布局、DPI 缩放、动画帧、字体渲染、主题 | 判定标准是「人看着对不对」，无形式化判据 | 人工验收；像素回归只覆盖「截图管线」不覆盖「UI 外观」，见下 |
| **真实网络** | provider 流式响应、限流、断流、超时 | 结果不可重复，且涉及密钥与配额 | mock server 或录制回放；真实连通性另做冒烟 |
| **真实时序与系统事件** | 多窗口焦点、全屏切换、DPI 变更、睡眠唤醒、屏幕锁定 | 依赖真实桌面会话状态机 | 手动验收；或将事件注入为可编程源 |

核对：**「可代劳」的准确含义是「语义面与装配面可代劳」**，渲染面有限代劳（像素回归、selector 驱动），观感面与系统弹窗仍属人工。§0 命题 16 即此。

**「像素回归」的边界（11-29 新增核对）**：截图能力落地后容易被顺手记成「渲染面可回归」，但代码把这条链切成两段，可自动化性截然不同：

| 段落 | 入口 | 是否可像素回归 | 理由 |
|---|---|---|---|
| **截图管线**（抓帧 → 预览缩放 → JPEG 编码 → 裁剪） | `CaptureBackend` trait + `ScreenshotState::with_backend(Arc<dyn CaptureBackend>)` | **可** | 可注入合成帧，输入固定则输出字节固定，是确定性的纯函数级断言 |
| **UI 外观**（WebView 渲染后的真实画面） | 真实桌面会话 + 真实 WebView | **不可** | mock runtime 不渲染 WebView；判定标准仍是「人看着对不对」 |

补充事实：本仓库当前**没有图像 diff 工具**——`image` 依赖只带编解码与 `imageops`（缩放 / 裁剪），没有逐像素比较或感知哈希；因此即便做管线级回归，金标准的比较器也要自建，而不是复用现成能力。这条边界解释了为什么「有截图」不能直接换算成「渲染面可代劳」：**截图给的是取证能力（§2.6），不是判定能力。**

---

## 7 判据（供规格验收）

判据来源：`CODE-REVIEW-PRINCIPLE.md` D13（测试策略）、D14（构建与质量门禁）、D11（安全与隐私）。

| 判据 | 内容 | 复用点 |
|---|---|---|
| **产物零残留** | release 产物中不得出现 `debug_` 前缀命令名与 `dev-hooks` 挂载条目 | A1 / A2 / B1 的既有范式（当前无对象可断言，`dev-hooks` 未建） |
| **表 ↔ 注册对账** | 命令表条目与 `generate_handler!` 双向求差；表条目带前置条件声明 | `command_contract.rs` 的 `core_declared_commands_are_registered` / `plugin_declared_commands_are_registered`；`assembly_contract.rs` 的 A6 / A7 |
| **前置条件覆盖** | 每条命令声明 `None` / `AnyState` / `Unlocked` 之一 | `assistant-vault/tests/command_gate.rs` 的 `PRECONDITIONS` + 3 条探针（当前仅覆盖 vault 命令，宿主侧无对应探针） |
| **harness 覆盖** | 每条命令至少被一个 harness 用例引用；未覆盖的进显式豁免清单 | 新增（当前无此约束） |
| **单一来源** | 命令与事件的清单只能有一处解析实现；解析规则落后于源码形态时失败而非跳过 | **已落地**：`tests/support/command_source.rs` 唯一实现；判据由 test-lifecycle-spec.md 承接 |
| **取证可用性** | 失败时产出 run 目录，且目录内含四类产物中的至少三类 | 新增（日志 / 崩溃转储 / 截图三段已存在，且日志与崩溃的落点就在注入的 `AppDirs` 上——run 目录靠「把 `local` 基根指到 run 目录」即成立，缺 run-id 分层与 trace 组装，§2.6） |

关键核对：**这些判据不需要新判据体系，只需要把既有探针的形态复制到新对象上。**11-29 的探针基数是宿主 `tests/` 32 条（`assembly_contract.rs` 22 + `startup_contract.rs` 10），另有 vault 侧 `command_gate.rs` 3 条与 `command_contract.rs` 4 条，比 11-20 记录的 17 条更厚；其中「单一来源」一行已从「新增判据」变为「已落地并有承接文档」，这是七项判据里唯一已经完成闭环的一条。本仓库的装配契约已经证明「结构约束可以被机器守住」——这是「agent 可代劳」在本项目能成立的前提之一：agent 的产出（新增命令、新增挂载）会被判据立刻检查，而不是靠人审。

---

## 8 形状核对

六项形状一旦写错，第二个消费者（可能是人，也可能是另一个 harness）必然要求重构。以下是形态核对，不含实施安排。

| # | 形状 | 成立形态 | 理由 | 11-29 状态 |
|---|---|---|---|---|
| 1 | 构造入口的参数化形态 | **deps 结构体**，而非环境变量 | 环境变量在 11 个 `resolve()` 调用点不可靠：任何一处未读环境变量就回到真实目录；结构体是编译期可见的单点 | **部分落地**：入口已改为 `run(clock, dirs)` 两参数，尚未收成单一 deps 结构体 |
| 2 | `AppDirs` 的持有形态 | **managed state** | 与 M7.10 的 `VaultRepo` 同型：唯一持有者 + 从 state 取用，消解分散解析 | **未落地**：`cmd/` 层仍有 11 处 `resolve()`，说明未从 state 取用 |
| 3 | 命令表的真源位置 | **Rust 常量表**，前端与判据从它派生 | 代码生成在 N=1 时负收益（`FEATURE-OPTIONAL-BINARY-ANALYSIS.md` 已述）；常量表可被 `include!` 与文本解析同时消费 | **部分落地**：真源已在 `tests/support/command_source.rs` 并派生 `commands.contract.ts`，但位置仍在测试支撑目录，运行期不可见 |
| 4 | 静默信号的口径 | **状态推导**（turn + 审批 + 同步三计数），而非「无事件 N 秒」 | 后者在任何有负载的机器上不可判定，等价于 sleep（§5.2） | **未落地**：审批计数已有、turn/会话可按会话判定但无枚举、同步计数缺失；缺聚合投影（§2.4） |
| 5 | 测试面的隔离单位 | **feature（`dev-hooks`）**，而非 `debug_assertions` | 需要在 release 构建上验证「零残留」，而 debug 构建本身也可能被分发；feature 让两种构建都可生成、都可断言 | **未落地**：feature 未建立 |
| 6 | 取证产物落点 | **`local/logs/<run-id>/`** | 与既有日志、崩溃转储同根（`AppDirs::logs()`），不污染数据根，不进入漫游 | **部分落地**：三段产物已有且落点都挂在 `AppDirs` / `CaptureBackend` 缝上，注入 `AppDirs` 即可把 `local` 基根指到 run 目录；缺 run-id 分层（日志单文件轮转会跨启动覆盖） |

相邻一项（非形状，属契约选择）：**`seq` / `correlationId` 是否进入正式 wire 契约。**11-29 的事实是流片段已带 `seq`（`ChatDelta` / `AgentNodeEvent` / `SerialRxBatch`），因此这一取舍已经部分发生；剩下的是快照侧与跨面 `correlationId`。进入正式契约则需 `contract:gen` 与前端类型同步，且成为长期契约；仅测试面可见则需 cfg 隔离。取舍属规格职责，本文只标注「已发生一半」这一事实。

核对：**六个形状中没有一个被推翻，两个部分落地（1、3），两个新升为部分落地（6 的落点已就位），两个仍未落地（2、5）。**形状 1、3、6 的部分落地说明方向被验证过（参数化入口、单一真源、注入式落点都真实可用），形状 2、4、5 的未落地说明剩余工作不是「重新选形态」，而是「把已选形态补齐」——这一点对判断「更新是否只是措辞变化」很关键：结论形态未变，证据强度变了。

形状 4 的口径补注（11-29 四轮新增）：§2.4「其四」引入的「命令边界事件差」**不是形状 4 所拒绝的「无事件 N 秒」**，两者判据不同——前者比较「本次命令前后的事件集合差」，后者比较「一段时间内事件是否静默」。因此形状 4 的判定不变（静默信号仍须是状态推导），变化的只是最小可用形态下移一档：多数用例的第一断言可用事件差，全局聚合只对需要终态判定的用例才必要。形状 4 的「三计数」目标形态因此可以保留，但不必作为 R3 的准入门槛。

---

## 9 依赖关系核对

以下只记录**依赖关系**，不含排期：

1. **R1（可构造）是其余各项的验证前提**：R2 / R3 / R4 的验证都发生在 harness 内部，没有 harness 就无从验证。11-29 状态：仍未承接，但入口参数化与表驱动装配已就位，前置条件比 11-20 更成熟。
2. **R2（可枚举）决定覆盖面的度量是否成立**：harness 的覆盖面由命令表决定；表不成立时，覆盖率这个数字本身不成立。11-29 状态：**已落地**，因此「覆盖率」这个度量从本轮起才真正成立。
3. **R3（静默信号）与 R2 之间无依赖**：两者互不引用，但用例一旦规模化，早期用例会把 `sleep` 习惯固化下来。11-29 状态：R2 已落地而 R3 未落地，这个时间差正是最容易固化坏习惯的窗口。
4. **R4（取证）与用例规模相关，且其落点依赖 R1 的路径注入**：flaky 从规模化开始出现，过早建设则产物格式未定型。11-29 状态：三段基础设施已齐备，且日志 / 崩溃的落点就是 `AppDirs`——因此 R4 的「run 目录」并不是独立机制，而是**复用 R1 的路径注入**（§2.6、形状 6）。这条依赖此前未被记录：R4 的归档能力在验证上不能先于 R1 独立成立，因为 run 目录要靠注入 `AppDirs` 才生效；但 R4 的组装（trace / 快照）与 R1 无关，可以并行准备。
5. **R5（隔离）是构造入口的属性**：feature 开关决定挂载表是否包含测试项，因此 R5 与 R1 共用同一个设计面，事后补会要求重构挂载表。11-29 状态：`dev-hooks` 未建，且挂载面已从一张表扩为两张（`feature_mounts.rs` 的 `mounts()` + `boot/resources.rs` 的 `RESOURCES`），前者有三处遍历点（`plugins.rs` / `lifecycle.rs` / `boot/build/state.rs`）——事后补的重构面比 11-20 更大。
6. **渲染面（进程外 driver + 截图）依赖 selector 约定**：selector 约定的成本主要落在组件改造上，与语义面无关，因此它与 R1–R5 不同源。11-29 状态：`dom-identifier-spec.md` 已定三类标识约定、存量未收口；截图能力已实现。

一句话：**R1 与 R5 同源（构造入口的形态）；R2 与 R3 共同构成「可判定」，但 R2 已落地而 R3 未落地，两者的时间差会放大 `sleep` 习惯；R4 的归档落点寄生在 R1 的路径注入上（组装可并行、验证不可先于 R1）；渲染面独立且收益最窄。**