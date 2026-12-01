# I92 — 前端分层与边界治理规格

| 项 | 值 |
|---|---|
| 日期 | 2026-12-01 |
| 类型 | 设计规格（分层模型、边界契约、门禁） |
| 关联 | [CODE-STRUCTURE](../CODE-STRUCTURE.md)（§3.2 前端职责与边界，现状口径）、[ARCHITECTURE](../ARCHITECTURE.md)、[CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md)（拆分唯一判据）、[crate-architecture](./crate-architecture.md)（后端角色口径，本规格与之同构）、[feature-gating-spec](./feature-gating-spec.md)（特性挂载点与关闭态）、[doc-naming-spec](./doc-naming-spec.md)、[tasklist-writing-spec](./tasklist-writing-spec.md) |
| 一句话 | 前端目前只有「`services` 是唯一传输层入口」这一条硬边界，其余全靠目录命名自律；本规格把目录命名为四类**角色**、给出可断言的允许边矩阵，拆掉 2 条真实文件级环与 3 条特性静态回边（连带 44 条混合环）、收敛 3 处上行依赖与 2 处视图直连传输层，并用「手写反向边扫描 + `dependency-cruiser` 环分级」把违反判红 |

编号前缀约定：`N` 现状取证、`J` 判定、`L` 分层模型、`M` 迁移契约、`G` 门禁、`I` 不变式、`A` 验收、`X` 不做、`R` 风险、`P` 阶段。前缀互不重叠，正文内引用不再歧义。`P` 序号仅用于本文档内部排序，不等同于全库实施阶段编号。

---

## 0 判定

本规格要拍板的内容。未列入此表的取舍由实施者按 [CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) §1 判据自行定档。

| 编号 | 判定 | 依据 |
|---|---|---|
| J1 | 分层的判据是**角色**（它提供什么），不是**目录名**（它叫什么）。同一目录下可以并存不同角色，判定以 L1 的角色表为准 | 现状里 `settings/shared` 是视图组件库、`features/*/settings` 是视图，但目录名都不含「view」；按名字判定必然误伤（N1 / N9） |
| J2 | 只判**上行禁止**，不追求全序：视图→领域→机制单向合法；机制→领域禁；领域→领域禁；视图→视图不判（同层无方向） | 全序分层会让 `settings` 与 `chat` 互判「谁在上面」，而实际二者是「机制 + 领域」并列，判定必然陷入循环（N2 / N9） |
| J3 | **文件级** `import` 环分级：**纯静态环**（环上无 `import()`）零容忍判 error；环上**含至少一条** `import()` 动态边的判 warn 并纳入预算（J14）。`import type` **不入图**（编译期擦除，不参与运行期初始化；对应 `tsPreCompilationDeps` 默认关闭）；**目录级**互指不作判据 | 初始化期求值只由静态边链决定：任一动态边都要到运行时才求值，不会形成加载期死锁；纯静态环则必然在模块加载期回环。`import type` 同理在编译期被擦除，不入图。目录级互指是角色划分的正常结果（`settings/core` 依赖 `stores`、`stores` 依赖 `services`）（N2 / N3 / N15） |
| J4 | **组合根**（composition root）显式豁免：只有 4 类文件可任意依赖——`src/main.tsx`、`src/App.tsx`、`src/settings/core/registry/initSettingSystem.ts`、`src/features/*/module.ts`。豁免的是**装配**（注册组件/挂载点），不豁免**取知识**（把别处内部实现当 API 用） | 装配点是唯一「所有层汇合」的地方，与后端 `assistant-app` 的 `main`/`lib` 同构；但 `features/vault/module.ts` 从设置页词表取 `registerEntryNames` 属取知识，不在豁免内（N6 / N8） |
| J5 | `stores` 归**机制层**，只持状态 + 纯 setter + 加载；IO、持久化、跨窗口广播归 `services`。store 不得调用任何会**回写自身**的模块 | 环的本质是 store 调 dispatcher、dispatcher 又 setState 回 store；store 一旦只做「被写」，环自动消失（N2 / N3） |
| J6 | 跨窗口广播（`SettingEvent`）只能由 `services` 发出；`src/settings/**` 与 `src/stores/**` 不得 import `@tauri-apps/api/**` | 传输层是机制层里唯一需要「窗口句柄」的能力，收口到 `services` 后其余层可整体替换为 mock（N4 / N10） |
| J7 | 视图层不得 import `@tauri-apps/api/(event\|core)`，订阅一律走 `services` 暴露的订阅函数 | 与观测层既有口径一致：页面只消费「事件 → 状态」的封装，不解析原始 payload（N5） |
| J8 | 特性（`src/features/**`）只可依赖 `settings/core` 与 `settings/shared`，禁止依赖 `settings/pages` | 挂载点 API 必须落在机制层；特性伸手进设置页内部，等于把设置页的实现细节变成对外契约（N6） |
| J9 | 机制层对领域知识的唯一允许形态是**注册表反转**：领域在模块加载时注册工厂，机制在调用时解析；禁止机制直接 import 领域符号 | 机制层持有「设置字段/页面」的定义，领域持有「能力元数据」；反转后依赖边方向正确，且谓词在渲染期求值（N7 / N13） |
| J10 | 门禁沿用既有范式：`scripts/*.mjs` 源码扫描 + `npm run check` 接入。**反向边扫描（G1）仍为手写脚本、零第三方依赖；环检测（G2）改用 `dependency-cruiser`（唯一新增 devDependency）** | 手写扫描只能做文本级 `import` 匹配，拿不到跨 tsconfig 别名、条件导出与动态边的完整图，也无法区分静态边与动态边；`dependency-cruiser` 的 `via` / `viaOnly` 能精确表达 J3 分级，且为纯 dev 工具（不进产物）。以「一个专职工具替代一条自研图算法」清偿工具债，取证见 N16 |
| J11 | 「跨域类型寄生」**不治理**：`chat → settings/provider/types` 是领域→机制合法边，类型别名不搬 | 方向合法即无耦合问题；搬去中立层只为「目录看起来更干净」，收益为零、改动面为 3 文件（N9 / X1） |
| J12 | 全部改动**行为等价**：主题与 Provider 的持久化、跨窗口广播、关闭态渲染结果逐项不变 | 本规格是结构治理，不引入功能变更；任何行为差异都按缺陷处理（§6 不变式） |
| J13 | `featureInvoke` 保持**对象**形态（入参 `FeatureIpc`），namespace 单源收敛到 `src/features/<id>/ipc.ts` 导出的 `<id>Ipc` 常量；**不接受裸字符串**，也不保留「无 `ipc` 时退回裸命令名」分支 | I24-feature-extension-spec（已归档）§3.2.1 定 `featureInvoke(module: Pick<FeatureModule, "ipc">)`，F4 明确「由 `ipc.ts` 导出 `probeIpc` 常量，其余引用它」；传字符串会让 `module.ts` 与 service 各持一份字面量，单源退化为两份（N17 / M25–M28） |
| J14 | 环警告**预算**：落地后 warn 环数量固定上限 6（W 清单逐条登记），超出即门禁红 | warn 不阻断构建，但必须有界；无上限的 warn 等于静默放任回归（R8 / N18） |

---

## 1 定位与范围

### 1.1 本规格管什么

- 一套**前端角色模型**（L1 角色表 / L2 允许边矩阵 / L3 豁免清单），把「目录命名自律」升级为「角色判定 + 可断言规则」。
- **两条真实文件级环**的消解：`themeStore ↔ settingsDispatcher`、`providerStore ↔ settingsDispatcher`。
- **传输层边界收口**：`settings/**`、`stores/**` 零 `@tauri-apps/api`；设置页与特性设置页零 `api/event`。
- **三处上行依赖**的归位：特性→设置页内部（`vault/module.ts` → `lexicon`）、机制→视图（`initSettingSystem`，走组合根豁免）、机制→领域（`fieldDefinitions` → `@/mascot`，走注册表反转）。
- 两个**门禁脚本**（反向边扫描、文件级环扫描）及其接入 `npm run check`。
- **环检测工具**落地：`dependency-cruiser` + 根级配置 + 包装脚本（含解析金丝雀与 warn 预算），接入 `npm run check`（J10 / J14 / N16）。
- **3 条特性反向边**的消解：`vault` / `timekeeper` / `serial_debug` 的 service 层静态回边，经 `src/features/<id>/ipc.ts` 契约叶子打断，44 条 warn 环归零（J13 / N17 / M25–M28）。

### 1.2 本规格不管什么

- 不新增业务功能；不以「顺手重构」扩大范围（X 表逐项列明）。
- 不重构设置系统本身的四层声明式结构（注册表 / 运行时 / 视图 / 扩展），只改**依赖方向**。
- 不改 wire 契约，不触发 `npm run contract:gen`。
- 不承接 I87 的后端 crate 边界冻结项（I87 已归档，其暂缓项维持冻结，承接关系见 §11）。
- 不治理 `orb` / `components` / `layouts` / 工具视图对窗口 API 的直连（它们本就是窗口级职责，X3 / X4）。

### 1.3 与既有文档的关系

[CODE-STRUCTURE](../CODE-STRUCTURE.md) §3.2 是前端职责的**现状快照**（逐目录写职责，但**没有**依赖方向口径），[ARCHITECTURE](../ARCHITECTURE.md) 是全局结构视图，两者是本规格的设计输入；本规格落地后前者需补「角色」列（A6 ①）。[crate-architecture](./crate-architecture.md) 的「机制层 / 领域层 / 装配胶水层」角色划分是本规格前端模型的**同构参照**，两端口径一致后，跨端重构的心智模型统一。拆分判据一律回指 [CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md)，不复述条款。门禁的**文档形态与脚本范式**（`scripts/*.mjs` 源码扫描 + 接入 `npm run check` + `--self-test` 必红）沿用 I87-crate-boundary-optimization-spec（已归档）§7 的写法，该文档主题为后端 crate 边界，与本规格分层内容无关，仅作范式参照；不引入运行时测试。其中「不新增 npm 依赖」一条本规格已修订：环检测改用 `dependency-cruiser`（J10 / N16），反向边扫描仍为零第三方依赖的手写脚本。I87 归档后，边界治理线由本规格承接其前端部分，承接边界见 §11。

---

## 2 现状取证

本节是**落地前快照**：所有行号 / 计数均为 2026-12-01 实测值，仅供定位与核对，落地后**不回填、不追改**（A6 ④）。行号漂移以「文件 + 符号名」为准。计数均已排除 `__tests__`。

| 编号 | 事实 | 实测值 |
|---|---|---|
| N1 | 前端规模快照 | `settings/core` 42 文件 / 2,209 行；`settings/pages` 30 / 4,136；`settings/shared` 26 / 3,571；`settings/provider` 8 / 1,190；`stores` 31 / 3,993；`services` 33 / 2,383；`chat` 92 / 10,811；`features` 78 / 12,087 |
| N2 | **环 1**：`themeStore ↔ settingsDispatcher` | `stores/system/themeStore.ts` 的 `setMode` 调 `dispatchConfPatch` + `dispatchThemeChanged`（:4–5、:42–48）；`settings/core/runtime/settingsDispatcher.ts` 的 `dispatchThemeChanged` 反调 `useThemeStore.setState({mode, resolved})`（:5、:46） |
| N3 | **环 2**：`providerStore ↔ settingsDispatcher` | `stores/providerStore.ts` 的 `saveProvider` / `deleteProvider`（:29–30、:59–65）调 `dispatchProviderSaved` / `dispatchProviderDeleted`；后者反调 `useProviderStore.getState().loadProviders()`（`settingsDispatcher.ts:20`、`:30`） |
| N4 | `settings/**` 直连传输层 1 处 | `settingsDispatcher.ts:1` `WebviewWindow`（`@tauri-apps/api/webviewWindow`）；`stores` 侧另有 `themeStore.ts:2–3`（`event` + `window`）、`startupStore.ts:2`（`event`） |
| N5 | 视图直连事件通道 2 处 | `settings/pages/storage/useStorageSnapshot.ts:2`（`listen`）；`features/vault/settings/BiometricSwitchRender.tsx:4`（`listen`） |
| N6 | 特性 → 设置页内部 1 处 | `features/vault/module.ts:3` 从 `@/settings/pages/storage/lexicon` 取 `registerEntryNames`（:110–133 的自注册表） |
| N7 | 机制 → 领域 1 处 | `settings/core/field/fieldDefinitions.ts:9` 从 `@/mascot` 取 `createMascotCapabilityVisible`（:151 使用） |
| N8 | 机制 → 视图 1 处 | `settings/core/registry/initSettingSystem.ts:5–6` 从 `settings/shared/renderers` 取 `AssetPickerField` / `KeybindingField`（装配行为，J4 豁免） |
| N9 | **合法跨角色边（不修）** | `chat → settings/provider/types`（领域→机制，`Provider` 别名）；`chat → settings/core/runtime/useConfGroup`（领域→机制）；`chat → settings/core/registry/builtinRegistry`（领域→机制，页面 id 常量，页面描述符内 `load: () => import(...)` 为懒加载，不构成静态上行边）；`settings/shared/renderers → @/mascot`（视图→领域，4 文件） |
| N10 | 传输层直连 31 文件 | `services` 内 6（`stream/transport`、`observationEvents` 等）；`services` 外 25：`orb` 5、`stores` 2、`settings` 2、`features` 5、`components`/`layouts`/`hooks`/`chat`/`mascot`/`vault`/`tools`/`screenshot`/`App`/`main` 各若干 |
| N11 | eslint 依赖方向现状 | `eslint.config.ts` 现有 4 组 `DEPENDENCY_DIRECTION_ZONES`（观测层 / 控制层 / 编排层 / 画布层），均为「目录→目录」手写正则；**无** `settings ↔ chat`、`stores ↔ settingsRuntime` 约束，**无**环判据 |
| N12 | 无环检测工具 | `package.json` 无 `dependency-cruiser` / `madge` / `eslint-plugin-import`；`scripts/check.mjs` 现有 10 步（`format` / `style` / `types` / `lint` 四个基础步 + 6 个源码扫描脚本：`check-error-swallow` / `check-cmd-thin` / `check-tool-registry` / `check-settings-registry` / `check-i18n` / `contract-check`），扫描脚本均为「断言某集合为空 / 某键必须存在」范式；后端门禁另有 `scripts/gate/` 独立目录（对外门面 `scripts/gate.mjs`）（→ 已由 J10 / N16 修订：本轮引入 `dependency-cruiser`） |
| N13 | `visible` 谓词在**渲染期**求值 | `settings/shared/sections/SettingsGroup.tsx:123`（`d.visible(conf)`）、`settings/overview/SettingsOverview.tsx:134`；`fieldRegistry.ts:69` 只存函数，不立即调用 → 注册表反转不引入加载顺序耦合 |
| N14 | Provider 保存/删除的唯一调用方 | 全仓 `saveProvider` / `deleteProvider` 的 UI 调用点仅 `settings/provider/ProviderManager.tsx:113、:265`（`services/providerService.ts` 与 dispatcher 各持一份实现，方向合法） |
| N15 | 环全量取证（二次取证） | `dependency-cruiser@18.9.0` 全量扫描（**含 `__tests__`**，与本节首行「排除 `__tests__`」的口径不同，此处按全量图计）：模块 1420 / 依赖 3313 / 动态边 67 / `unresolved` 0；`import type` 边不入图（`tsPreCompilationDeps` 默认关闭，J3）；违规 **52** = **2 error**（`settingsDispatcher ↔ themeStore`、`settingsDispatcher ↔ providerStore`，与 N2 / N3 一致）+ **50 warn**（vault 41 / serial_debug 2 / timekeeper 1 / settings 注册表 6）。原 N 表只登记 2 条，属取证漏项 |
| N16 | 环检测工具落地 | `devDependency` 新增 `dependency-cruiser@^18.9.0`；根级配置 `.dependency-cruiser.cjs`（规则 `no-circular` error，判据 `viaOnly: { dependencyTypesNot: ["dynamic-import"] }`；规则 `no-circular-lazy` warn，判据 `via: { dependencyTypes: ["dynamic-import"] }`）；`options.combinedDependencies: false` 保证同一对模块间的静态边与动态边不被合并（否则 `via` 判定失真）；`package.json` 新增 `lint:cycles`。实测：全量 ≈5.3s；**仅 warn 时退出码 0、含 error 时 2** |
| N17 | 50 条 warn 中 44 条同源 | 3 处 `featureInvoke(<module>)` 静态回边构成混合环（环上含 `load: () => import(...)` 动态边）：`vault/core/vault.service.ts:72` → `features/vault/module.ts`（vault 41 条）、`features/serial_debug/tool/serialDebug.service.ts:13` → `features/serial_debug/module.ts`（2 条）、`features/timekeeper/tool/clock.service.ts:5` → `features/timekeeper/module.ts`（1 条） |
| N18 | 余 6 条 warn 的公共形态 | `settings/core/registry` 的 `builtinRegistry` / `pageRegistry` / `fieldRegistry` 三者互指；环上的动态边来自页面描述符 `load: () => import(...)`（`settings/core/registry/pages/*.ts`）与 `SettingsOverview` 的懒加载。属既有懒加载架构，全部为混合环，无初始化期风险 |

---

## 3 分层模型

### 3.1 L1 角色表

| 角色 | 目录 / 文件 | 判定理由 |
|---|---|---|
| 机制层 | `src/services/**`、`src/stores/**`、`src/settings/core/**`、`src/settings/provider/types.ts`、`src/config/**`、`src/types/**`、`src/utils/**`、`src/i18n/**` | 提供与业务语义无关的能力：IO、状态容器、设置机制、常量、契约类型 |
| 领域层 | `src/chat/**`、`src/vault/**`、`src/orb/**`、`src/mascot/**`、`src/tools/**`、`src/history/**`、`src/screenshot/**`、`src/features/**`（不含其 `settings/` 子目录） | 提供某一业务域的能力与数据；不得横向依赖另一领域 |
| 视图层 | `src/components/**`、`src/layouts/**`、`src/settings/pages/**`、`src/settings/shared/**`、`src/settings/overview/**`、`src/features/*/settings/**`、`src/features/*/pages/**`、`src/hooks/**`（UI 钩子） | 组合领域与机制能力并呈现；只被组合根与路由消费 |
| 组合根 | `src/main.tsx`、`src/App.tsx`、`src/settings/core/registry/initSettingSystem.ts`、`src/features/*/module.ts` | 唯一允许「把所有层汇合」的装配点（J4） |

> `src/settings/provider/ProviderManager.tsx` 虽在 `settings/provider/` 下，但按角色归**视图层**（它是设置页的 Provider 管理面板）；同目录的 `types.ts` 归机制层。同一目录并存不同角色是 J1 的直接体现。

### 3.2 L2 允许边矩阵

| 源 \ 目标 | 机制层 | 领域层 | 视图层 | 组合根 |
|---|---|---|---|---|
| 机制层 | 允许（禁环，J3） | **禁**（唯一例外：注册表反转，J9） | **禁** | 禁（无人依赖组合根） |
| 领域层 | 允许 | **禁**（领域→领域） | **禁**（除 `features/*/settings` 这一视图角色） | 禁 |
| 视图层 | 允许 | 允许 | 不判（J2） | 禁 |
| 组合根 | 允许 | 允许 | 允许 | 允许 |

> 注 1：`src/features/<id>/**`（挂载与设置页）与 `src/<id>/**`（领域实现）是**同一业务域的两半**，二者之间的边（如 `vault/core/vault.service.ts → features/vault/ipc.ts`）属同域内部边，不适用「领域→领域禁」；跨域（`chat ↔ vault`）仍禁。
> 注 2：`src/features/<id>/ipc.ts` 是**无出边的契约叶子**（只依赖 `FeatureIpc` 类型），由 `module.ts` 与同域 service 共同消费，作为 `featureInvoke` 的唯一入参（J13）。

### 3.3 L3 豁免清单（组合根，J4）

| 文件 | 豁免的边 | 不豁免的部分 |
|---|---|---|
| `src/settings/core/registry/initSettingSystem.ts` | 从 `settings/shared/renderers` 装配渲染组件（N8） | 不得在此处 `import` 领域层的业务逻辑；`theme_change` sideEffect 必须改为调用 `services`（M8） |
| `src/features/*/module.ts` | 向 `settings/core` 注册本特性的设置条目、工具、页面 | 不得从 `settings/pages` 取内部实现（N6 即违反，M20 修） |
| `src/main.tsx` | 启动链编排 | 启动链只调 `services` / `stores` 的公开入口，不内联业务逻辑 |
| `src/App.tsx` | 顶层 Provider / 路由装配 | 同上 |

### 3.4 L4 与后端口径的同构关系

| 前端角色 | 后端对应 | 同构理由 |
|---|---|---|
| 机制层 | `assistant-config` + `assistant-*` 的 `conf.rs` / `dto` | 都是「无业务语义的能力与契约」 |
| 领域层 | 各域 crate（`assistant-vault` / `assistant-agent` / …） | 都是「一域一 crate，域间不横向依赖」 |
| 视图层 | `cmd/**`（命令层） | 都只做「参数整形 + 调用域能力 + 呈现」 |
| 组合根 | `assistant-app`（`main` / `lib` / 装配胶水点） | 都是唯一汇合点 |

### 3.5 L5 存量违规定级

| 现状项 | 违反判定 | 处置 |
|---|---|---|
| N2 环 1 | J3（文件级环）、J5（store 调回写方） | M1–M9（P1） |
| N3 环 2 | J3、J5 | M10–M13（P1） |
| N4 `settings` / `stores` 直连传输层 | J6 | M1–M9、M17（P1） |
| N5 视图直连事件 | J7 | M14–M16（P1） |
| N6 特性 → 设置页内部 | J8 | M18–M20（P2） |
| N7 机制 → 领域 | J9 | M21–M24（P3，可暂缓） |
| N8 机制 → 视图 | J4 豁免（装配） | 不修，仅收窄（M8） |
| N9 合法跨角色边 | 无违反 | 不修（X1 / X2） |
| N15 环（2 error） | J3 纯静态环零容忍 | M1–M13（P1） |
| N17 环（44 warn） | J3 含动态边降级、J13 namespace 单源 | M25–M28（P1） |
| N18 环（6 warn） | J14 预算内登记 | 不修（X9 / W 清单） |

---

## 4 迁移契约

每条给出**落点 / 动作 / 约束**。约束里写「不变」的项，是 I 表的可断言来源。

### 4.1 主题链路消环（P1）

| 编号 | 落点 | 动作 | 约束 |
|---|---|---|---|
| M1 | 新建 `src/services/system/confSyncService.ts` | 导出 `patchConfAndSync(group, patch)`：`settingService.patchConf` → `useSettingsStore.getState().loadConf(group)` → `emitSettingEventToPeers(SettingEvent.ConfPatched, {action: ConfPatched, value: {group, patch}})` | 与 `settingsDispatcher.dispatchConfPatch` 现有三步逐项对齐；失败原样抛出，由调用方 catch（I2） |
| M2 | `settingsDispatcher.dispatchConfPatch` | 改为委托 M1，保留函数名 / 签名 / `try-catch` + `log.error` | 12 处调用点零改动（I2） |
| M3 | 新建 `src/services/system/themeService.ts` | 导出 `resolveTheme(mode)`、`applyTheme(mode, {persist})`、`cycleTheme()`、`initTheme()`、`subscribeTheme()`；`applyTheme` = （persist 时先 `patchConfAndSync("app", {theme: mode})`）→ `resolveTheme` → `useThemeStore.setState({mode, resolved})` → `emitSettingEventToPeers(ThemeChanged, {action: ThemeChanged, value: resolved})` | `resolveTheme` 保留现有取系统主题的方式：`system` 时取 `WebviewWindow.getByLabel(WINDOW_MAIN)` 的 `theme()`，取不到回落 `"light"`（I1） |
| M4 | `stores/system/themeStore.ts` | 收缩为 `{mode, resolved, applyState}`；删除 `setMode` / `cycleMode` / `initLocal` / `subscribe` 与 3 个 import（`@tauri-apps/api/event`、`@tauri-apps/api/window`、`settingsDispatcher`） | store 内不得残留任何跨窗口 / 持久化调用（J5、J6） |
| M5 | `src/components/ThemeToggle.tsx` | `cycleMode` 改为 `themeService.cycleTheme()`；`mode` 仍从 store 读 | 展示文案与循环顺序 `system → light → dark` 不变（I1） |
| M6 | `src/main.tsx` | 启动链 `await useThemeStore.getState().initLocal()` 改为 `await themeService.initTheme()` | 同步改 `src/__tests__/startupBoundary.test.ts:36` 的断言串 |
| M7 | `src/hooks/useTheme.ts` | `subscribe` 改为 `themeService.subscribeTheme()` | 幂等（重复调用只注册一次），与现有 `subscribed` 标志同语义 |
| M8 | `settingsDispatcher` + `initSettingSystem` | 删除 `dispatchThemeChanged` 及 `useThemeStore` / `WebviewWindow` import；`theme_change` sideEffect 改为 `themeService.applyTheme(mode, {persist: false})` | `persist:false` 时**不**重复 patch / 不重复广播 `ConfPatched`（conf 已由 `dispatchConfPatch` 处理），只广播 `ThemeChanged`（I1） |
| M9 | 测试 | 新增 `src/stores/system/__tests__/themeStore.test.ts`（断言 `applyState`；现状无 themeStore 单测）；新增 `src/services/system/__tests__/themeService.test.ts`（`resolveTheme` 三分支 / `applyTheme` 两分支 / `cycleTheme` 循环）；`src/__tests__/startupBoundary.test.ts:36` 断言串随 M6 改写；`services/settingEvents.ts` 的对端 `resolved` 回写保持不变 | 覆盖 M3 的每个导出（A4） |

### 4.2 Provider 链路消环（P1）

| 编号 | 落点 | 动作 | 约束 |
|---|---|---|---|
| M10 | `stores/providerStore.ts` | 删除 `saveProvider` / `deleteProvider` 动作与 `settingsDispatcher` import；保留 `loadProviders` / `fetchModels` | store 回到「只持列表 + 加载」（J5） |
| M11 | `settings/provider/ProviderManager.tsx` | `saveProvider(input)` → `dispatchProviderSaved(input)`；`deleteProvider(id)` → `dispatchProviderDeleted(id)`（视图→机制，方向合法） | 唯一调用方（N14），改动面 2 处（I2） |
| M12 | `stores/__tests__/providerStore.test.ts` | 删除对已删动作的用例与 dispatcher mock | 不保留死 mock（A4） |
| M13 | `settingsDispatcher` | `dispatchProviderSaved` / `dispatchProviderDeleted` 保持不变（service + `loadProviders` + 广播） | 保存后列表刷新与跨窗口广播不变（I2） |

### 4.3 传输层收口（P1）

| 编号 | 落点 | 动作 | 约束 |
|---|---|---|---|
| M14 | `services/desktop/storageService.ts` | 迁入事件名常量（`storage:inventory-updated` / `storage:entry-stats-updated` / `STORAGE_SNAPSHOT_EVENTS`）与通用订阅函数 `subscribeSnapshotEvents(source, onEvent)`（保留 `SnapshotEventSource` 注入点）；新增 `subscribeStorageSnapshot(onEvent)` 作为「注入真实 `listen`」的页面入口；`useStorageSnapshot.ts` 删除 `@tauri-apps/api/event` import，改调页面入口 | 页面卸载后 `unlisten` 仍生效；`snapshotLoader.test.ts` 只改 import 路径（`snapshotLoader.test.ts:4-7`），注入式断言不变（I3） |
| M15 | `features/vault/settings/BiometricSwitchRender.tsx` | 删除 `listen` import；订阅收口到 vault 领域事件入口（复用 `vault/core/hooks/useVaultEvents.ts`，不足则在 `vault/core/` 补一个订阅函数），组件改为消费 hook | 生物识别可用/已登记状态随事件刷新不变（I4） |
| M16 | 断言 | `src/settings/**`、`src/features/*/settings/**` 的 `@tauri-apps/api` import 数为 0 | 由 G1 规则 R4 / R5 强制 |
| M17 | `stores/system/startupStore.ts` | `listen(CAPABILITY_CHANGED_EVENT)` 收口到 `services/system/capabilityEvents.ts`（新增 `subscribeCapabilityChanged(handler)`），store 只保留 `applyCapabilityState` 并调用该订阅函数 | `stores` 零 `@tauri-apps/api`（J6、G1 R6）；启动能力探测的时序与 `subscribeStartupCapabilities()` 调用点不变（I7） |

### 4.4 特性挂载点归位（P2）

| 编号 | 落点 | 动作 | 约束 |
|---|---|---|---|
| M18 | 新建 `settings/core/lexicon/entryNameRegistry.ts` | 迁入 `FEATURE_ENTRY_NAME_KEYS` / `CORE_ENTRY_IDS` / `registerEntryNames`（含「特性不得登记 core 条目」守卫）与 `lookupFeatureEntryName(value)` | 守卫的报错文案与判定不变（I5） |
| M19 | `settings/pages/storage/lexicon.ts` | 删除上述符号，词表查找函数改为调用 core 的 `lookupFeatureEntryName`；`translateKey` 兜底逻辑留在页面 | 未知条目 `warn` + 原样回显的行为不变（I5） |
| M20 | `features/vault/module.ts` | 改从 `@/settings/core/lexicon/entryNameRegistry` 导入 `registerEntryNames` | 特性→机制合法边；`features/**` 零 `settings/pages` 依赖（G1 R3） |

### 4.5 机制→领域注册表反转（P3，可暂缓）

| 编号 | 落点 | 动作 | 约束 |
|---|---|---|---|
| M21 | 新建 `settings/core/field/capabilityVisibility.ts` | 导出 `registerCapabilityVisibility(domain, factory)` 与 `capabilityVisibility(domain, ...caps)`；后者返回**延迟解析**谓词 | 未注册时 `log.warn` 并返回 `true`（保守可见，字段不消失），不抛错（R4、I7） |
| M22 | `mascot` 模块入口 | 在模块加载末尾 `registerCapabilityVisibility("mascot", createMascotCapabilityVisible)` | 注册只发生一次，重复注册覆盖且告警 |
| M23 | `fieldDefinitions.ts:151` | 改用 `capabilityVisibility("mascot", ...)`，删除 `@/mascot` import | 字段可见性判定结果逐项不变（I1 同类） |
| M24 | 单测 | 未注册 → `true` + warn；注册后按 `caps` 求值；`getAllRendererMetas` 变化后下一次求值生效 | 覆盖延迟解析语义（N13） |

### 4.6 迁移顺序约束

- M1 必须先于 M3（`themeService` 依赖 `confSyncService`）；M3 先于 M4–M8。
- M10 先于 M11（先删动作再改调用点，否则中间态调用不存在的方法）。
- M14 / M15 / M17 互不依赖，可并行。
- M18 先于 M19 / M20（先建 core 注册表再改两端）。
- M25–M28 必须**同批**：M28 收窄 `featureInvoke` 入参为 `FeatureIpc`，M25–M27 恰为全部调用点（N17 三处），拆批会在中间态类型红。
- 同一批次的「纯搬移」与「行为改写」必须分提交（CODE-SPLIT-PRINCIPLE §7）。

### 4.7 特性反向边消解（P1）

| 编号 | 落点 | 动作 | 约束 |
|---|---|---|---|
| M25 | 新建 `src/features/vault/ipc.ts` | 导出 `vaultIpc = { namespace: "vault" } satisfies FeatureIpc`；`features/vault/module.ts` 的 `ipc:` 改为 `vaultIpc`（从 `./ipc` 导入）；`vault/core/vault.service.ts:72` 改 `featureInvoke(vaultIpc)` 并删除 `import { vaultModule } from "@/features/vault/module"` | 拼接结果仍为 `plugin:vault\|<cmd>`，命令名逐字不变（I9）；`vault.service` 其余代码零改动（I1 同类） |
| M26 | 新建 `src/features/timekeeper/ipc.ts` | 导出 `timekeeperIpc = { namespace: "timekeeper" } satisfies FeatureIpc`；`features/timekeeper/module.ts` 的 `ipc:` 改为 `timekeeperIpc`；`features/timekeeper/tool/clock.service.ts:5` 改 `featureInvoke(timekeeperIpc)` | 同上；`plugin:timekeeper\|<cmd>` 不变（I9） |
| M27 | 新建 `src/features/serial_debug/ipc.ts` | 导出 `serialDebugIpc = { namespace: "serial-debug" } satisfies FeatureIpc`；`features/serial_debug/module.ts` 的 `ipc:` 改为 `serialDebugIpc`；`features/serial_debug/tool/serialDebug.service.ts:13` 改 `featureInvoke(serialDebugIpc)` | 同上；`plugin:serial-debug\|<cmd>` 不变（I9）；namespace 字面量带连字符，逐字照抄现状 |
| M28 | `src/services/featureIpc.ts` | `pluginCommand(namespace: FeatureId, ...)` 保留；`featureCommand(ipc: FeatureIpc, command)` / `featureInvoke(ipc: FeatureIpc)` 改收 `FeatureIpc`；删除 `Pick<FeatureModule, "ipc">` 与「无 `ipc` 时退回裸命令名」分支 | `FeatureModule.ipc` 字段保留（`module.ts` 从 `./ipc` 取值）；调用点仅 3 处（N17），无动态调用（R9） |

- 环被打断的机理：`module.ts` →（`load: () => import(...)` 动态边）→ 工具入口 → service → **`ipc.ts`（叶子，无出边）**；`module.ts` 不再是环上的终点，44 条 warn 归零（N17）。
- `ipc.ts` 只允许依赖 `FeatureIpc` **类型**（同目录相对路径 `../types`，即 `@/features/types`，`import type` 形式），禁止依赖任何运行时模块（J13 / 注 2）。

---

## 5 门禁

两步：G1 为手写源码扫描（「扫描源码 → 断言违规集合为空」范式，N12）；G2 为 `dependency-cruiser` 包装（J10 / N16）。均接入 `scripts/check.mjs`。

### G1 反向边扫描（`scripts/check-layer-boundaries.mjs`）

| 规则 | 源（glob） | 禁止目标 | 当前命中 | 修后 |
|---|---|---|---|---|
| R1 | `src/stores/**` | `src/settings/**` | 1 文件（`themeStore.ts`，2 条 import） | 0（M4 / M10） |
| R2 | `src/settings/core/**`（除 §3.3 豁免文件） | 领域目录（`chat`/`vault`/`orb`/`mascot`/`tools`/`history`/`screenshot`）、`settings/pages/**`、`settings/shared/**` | 1（`fieldDefinitions`） | 0（M23）或白名单（P3 暂缓时） |
| R3 | `src/features/**` | `src/settings/pages/**` | 1（`vault/module.ts`） | 0（M20） |
| R4 | `src/settings/**` | `@tauri-apps/api/**` | 1（`settingsDispatcher`） | 0（M8） |
| R5 | `src/settings/pages/**`、`src/features/*/settings/**` | `@tauri-apps/api/(event\|core)` | 2 | 0（M14 / M15） |
| R6 | `src/stores/**` | `@tauri-apps/api/**` | 2（`themeStore`、`startupStore`） | 0（M4 / M17） |
| R7 | `src/chat/**` | `src/settings/pages/**`、`src/settings/shared/**` | 0 | 0（回归护栏） |
| R8 | `src/features/*/module.ts` | `ipc:` 的值为**内联对象字面量**（必须是从 `./ipc` 导入的标识符） | 3（`vault` / `timekeeper` / `serial_debug` 均为 `ipc: { namespace: ... }`） | 0（M25–M27，J13 单源） |

- R8 是 J13 的源码级护栏：它不判 import 方向，只判「namespace 字面量在 `module.ts` 内出现」；`ipc.ts` 是唯一合法出现位置。上表「当前命中」为 B9 之前的快照，B9 已落地后实际为 0。

> 编号说明：本节 R1–R8 是**门禁规则**编号；§9 的 R1–R9 是**风险**编号。同号不同域，引用时分别写作「G1 R1」「§9 R8」，不跨节混引。

- 白名单只有一处：§3.3 的豁免文件清单（当前 1 项 `initSettingSystem.ts`）。
- **白名单活性**（G3）：清单内文件必须存在；清单项若已不再命中任何规则则判红（防豁免腐化）。
- 输出：命中时打印 `规则 / 文件:行 / import 串`，退出码 1。

### G2 文件级环扫描（`scripts/check-import-cycles.mjs`）

- 工具：`dependency-cruiser@^18.9.0`（唯一新增 devDependency，纯 dev、不进产物）；配置为根级 `.dependency-cruiser.cjs`；`package.json` 的 `lint:cycles` 现直调 depcruise（B9 阶段的人工查看入口），B5 落地后改指向本包装脚本。
- 范围：`src/**`；`exclude` 已排除 `dist` / `src-tauri` / `references` / `temp-backup` / `node_modules`；`tsConfig` 指向 `tsconfig.json`，`@/` 别名按 tsconfig 解析（手写脚本做不到这一点，J10）。
- 规则（J3 分级，两条互补且不重叠）：
  - `no-circular`（`severity: error`）：`to: { circular: true, viaOnly: { dependencyTypesNot: ["dynamic-import"] } }` —— 环上**全部**边为静态时判 error。
  - `no-circular-lazy`（`severity: warn`）：`to: { circular: true, via: { dependencyTypes: ["dynamic-import"] } }` —— 环上**含至少一条**动态边时判 warn。
- `options.combinedDependencies: false`：同一对模块间的静态边与动态边不合并，否则 `via` / `viaOnly` 判定失真（N16）。
- 包装脚本职责（depcruise 本身给不了的部分）：
  - 解析 `--output-type json`，`error` 条数必须为 0（**阻断**）。
  - warn 条数必须 ≤ **6**（J14 预算），超出即红。
  - `unresolved` 边数必须为 0 —— 解析失败会让环判定假绿（R3）。
  - 模块数必须 ≥ 1200（金丝雀；当前 1427，留余量），防 glob / 配置写错导致扫空。
  - 打印 error 与 warn 的闭合路径清单（`A → B → … → A`），供人工复核。
- 耗时与退出码：全量 ≈5.3s；有 error 时 2、仅 warn 时 0（实测，N16）。
- 落地实测（B9 完成后复测）：模块 1427 / 依赖 3323 / 动态边 67 / `unresolved` 0；**error 2 + warn 6**，warn 恰为 W1–W6、特性相关 warn 归零；`npm run lint:cycles` 因 2 条 error 退出码 2，B2 / B3 落地后应转 0。

### W 警告清单（warn 预算登记项，J14）

落地后 warn 环固定为下列 6 条（全部是 settings 注册表懒加载环，N18）。depcruise 的 `cycle` 数组不重复首节点，故每条的首尾为**同一模块**：

| 编号 | 闭合路径 | 环上的动态边 |
|---|---|---|
| W1 | `settings/core/runtime/query.ts → settings/core/runtime/snapshot.ts → settings/core/registry/builtinRegistry.ts → settings/core/registry/pages/agents.ts → settings/pages/agentMode/index.tsx → settings/shared/renderers/SettingField.tsx → settings/core/field/fieldRegistry.ts` | `pages/agents.ts → agentMode/index.tsx`（`load`） |
| W2 | `settings/core/registry/pages/agents.ts → settings/pages/agentMode/index.tsx → settings/shared/layout/SettingsPageShell.tsx → settings/core/registry/pageRegistry.ts → settings/core/registry/builtinRegistry.ts` | `pages/agents.ts → agentMode/index.tsx` |
| W3 | `settings/core/registry/pages/overview.ts → settings/overview/SettingsOverview.tsx → settings/core/field/fieldRegistry.ts → settings/core/registry/builtinRegistry.ts` | `pages/overview.ts → SettingsOverview.tsx` |
| W4 | `settings/core/runtime/snapshot.ts → settings/core/registry/builtinRegistry.ts → settings/core/registry/pages/agents.ts → settings/pages/agentMode/index.tsx → settings/shared/layout/SettingsPageShell.tsx → settings/core/registry/pageRegistry.ts` | `pages/agents.ts → agentMode/index.tsx` |
| W5 | `settings/core/registry/pageRegistry.ts → settings/core/runtime/snapshot.ts → settings/core/registry/builtinRegistry.ts → settings/core/registry/pages/overview.ts → settings/overview/SettingsOverview.tsx` | `pages/overview.ts → SettingsOverview.tsx` |
| W6 | `settings/shared/renderers/SettingField.tsx → settings/core/field/fieldRegistry.ts → settings/core/registry/builtinRegistry.ts → settings/core/registry/pages/agents.ts → settings/pages/agentMode/index.tsx` | `pages/agents.ts → agentMode/index.tsx` |

- 这 6 条是同一结构的换序变体：`builtinRegistry` / `pageRegistry` / `fieldRegistry` 与两个页面描述符的懒加载互指。页面描述符用 `load: () => import(...)` 是既有懒加载架构，不改（X9）。
- depcruise 打印的起点是环上任意节点（同一环的旋转等价），比对时按**环集合**而非字面顺序；本表统一以 `registry` / `runtime` 节点起写。
- 任一条**新增或消失**都必须更新本表与预算（J14）——「消失」也要登记，因为它意味着结构性变动而非单纯修复。

### G4 接入与反向验证

- `scripts/check.mjs` 步骤表新增两步（G1、G2 包装），顺序在 lint 之后、契约校验之前。
- G1 `--self-test`：内置注入样本——① 一条 `stores → settings` 违规边，断言必红；② 白名单项指向不存在文件 / 不再命中任何规则，断言必红（G3 活性）。
- G2 `--self-test`：临时生成样本——① 纯静态三文件环（断言命中 error）；② 含一条 `import()` 的四文件环（断言命中 warn 且不阻断）；③ 扫描根指向空目录（断言金丝雀判红）——同时防「脚本失效」「分级写反」「扫空假绿」。
- 反向验证：把 M25 的改动临时回退（`vault.service.ts` 改回 `featureInvoke(vaultModule)`），G2 必须重新报出 vault 混合环，证明环检测覆盖特性反向边而不只是 settings。
- 新增依赖仅 `dependency-cruiser`（J10）；G1 仍为零第三方依赖的手写脚本。

---

## 6 不变式

| 编号 | 不变式 | 对应 |
|---|---|---|
| I1 | 主题：`system` 取主窗主题、取不到回落 `light`；切换顺序 `system→light→dark`；切换后本窗立即生效且广播到对端；`theme_change` sideEffect 只广播 `ThemeChanged` 一次 | M3–M8 |
| I2 | 设置写入：`patchConf` → 本地 `loadConf` → 广播 `ConfPatched` 三步顺序与失败抛出语义不变；Provider 保存/删除后列表刷新 + 广播不变 | M1 / M2 / M13 |
| I3 | 存储快照事件：页面卸载后监听器全部释放；注入式订阅的断言与覆盖不变，仅 import 路径改变 | M14 |
| I4 | vault 生物识别：可用/已登记状态随事件刷新，轮询兜底逻辑不变 | M15 |
| I5 | 存储条目文案：core 条目禁止特性登记（报错文案不变）；未知条目 `warn` + 原样回显 | M18 / M19 |
| I6 | 门禁：G1 单次全量扫描 < 1s 且零第三方依赖；G2 全量 ≈5.3s、仅新增 `dependency-cruiser`；两者 `--self-test` 必红 | G1 / G2 / G4 |
| I7 | 关闭态：特性关闭时设置页不出现未注册渲染器报错；能力谓词未注册时字段默认可见 | M21 / feature-gating-spec |
| I8 | 契约：本规格不触发 `contract:gen`，`wire` 与 `ConfDto` 不变 | J12 |
| I9 | 插件命令 wire：M25–M28 后 `featureInvoke` 拼出的命令串与现状**逐字相同**（`plugin:vault\|` / `plugin:timekeeper\|` / `plugin:serial-debug\|`） | M25–M28 / J13 |

---

## 7 验收

| 编号 | 验收项 | 判定 |
|---|---|---|
| A1 | 门禁 | `npm run check` 全绿；G1 / G2 的 `--self-test` 通过 |
| A2 | 环 | G2 的 **error = 0**；warn = **6** 且与 W 清单逐条一致；`unresolved` = 0；模块数 ≥ 1200（金丝雀） |
| A3 | 边界零断言 | G1 规则 R1、R3–R8 全部 0 命中；R2 视 P3 状态（归零或白名单 + 「暂缓」标注）；白名单仅剩 §3.3 清单 |
| A4 | 测试 | `npm run test` 全绿；新增 `themeService` / `capabilityVisibility` 单测；删除的 store 动作无残留引用；`featureInvoke` 三处调用点行为不变（`src/services/__tests__/featureIpc.test.ts` 的命令串断言，B9 已落地） |
| A5 | 冒烟 | ① 主窗 + 设置窗同时开，`ThemeToggle` 循环三次，两窗一致、重启后保持；② Provider 新增/删除后列表与对端刷新；③ 存储页进出无监听泄漏；④ vault 生物识别状态随事件刷新 |
| A6 | 文档同步 | ① [CODE-STRUCTURE](../CODE-STRUCTURE.md) §3.2 表新增「角色」列并引用本规格 §3.1；② [ARCHITECTURE](../ARCHITECTURE.md) 分层章节改为「已落地」并引用本规格；③ `docs/CODE-INDEX.md` 重新生成（`npm run docs:index -- --summary`）；④ 本文档 §2 快照不回填 |
| A7 | 环门禁反向验证 | 临时回退 M25（`featureInvoke(vaultModule)`）后 G2 必须重新报出 vault 混合环；临时在 `stores` 注入一条静态回边后 G1 R1 必须报红（两条都验证完即回退） |

---

## 8 不做

| 编号 | 不做项 | 理由 |
|---|---|---|
| X1 | 不搬 `Provider` 类型别名到中立层 | 方向已合法（J11 / N9），搬动零收益 |
| X2 | 不搬页面 id 常量到 `src/config` | `chat → settings/core/registry` 是领域→机制合法边（N9） |
| X3 | 不收口 `orb` 5 文件对窗口 API 的直连 | orb 是独立窗口域，窗口句柄即其职责面 |
| X4 | 不收口 `serial_debug` / `timekeeper` 等工具视图对事件的直连 | 工具视图的事件即其协议，抽服务层只增加间接层 |
| X5 | 不引入 `madge` / `eslint-plugin-import` | 环检测已选定 `dependency-cruiser`（J10）；再引入第二套环工具属重复建设 |
| X6 | 不拆 `settings/core` 目录 | 其内部已单层，拆分只会制造新的目录级互指 |
| X7 | 不重构设置四层声明式系统 | 结构本身合理，本规格只改依赖方向 |
| X8 | 不改 `features` 的模块化/特性门控机制 | feature-gating-spec 已是硬约束，本规格只加「不得伸手进设置页」 |
| X9 | 不修 6 条 settings 注册表懒加载环（W1–W6） | 页面描述符 `load: () => import(...)` 是既有懒加载架构（与 X7 同源），环上含动态边、无初始化期风险；以 warn 预算 + W 清单登记（J14 / N18） |

---

## 9 风险

| 编号 | 风险 | 处置 |
|---|---|---|
| R1 | 主题链改动触及启动顺序（`initLocal` → `initTheme`） | I1 + A5 ①；M6 同步改 `startupBoundary` 断言串 |
| R2 | `confSyncService` 抽取后 12 处 `dispatchConfPatch` 调用点行为漂移 | M2 保留函数名与签名，只换实现；I2 断言三步顺序 |
| R3 | 环扫描假绿：别名 / `index` 解析不全，或配置写错导致扫空 | G2 包装断言 `unresolved` = 0 + 模块数 ≥ 1200 金丝雀；G2 `--self-test` 注入三文件环必须命中 |
| R4 | 注册表反转后 mascot 未加载导致谓词失效 | 未注册时 `warn` + 返回 `true`（字段不消失）；P3 独立可回滚 |
| R5 | 删除 `providerStore` 动作影响外部调用点 | N14 已确认唯一调用方；A4 全仓 grep 无残留 |
| R6 | 门禁规则过严误伤新增合法边 | 新增合法边走 §3.3 白名单 + G3 活性校验，不散落 eslint 正则 |
| R7 | I87 归档后后端边界无活跃规格与环门禁覆盖（仅 `app_dirs` 消环落地，其余冻结），新增后端环不会被告警 | G1 / G2 扫描根仅 `src/**`（§11）；重启后端边界时按 §11 两条前置立新规格，并复用同一套「文件级环 + 反向边」判据 |
| R8 | warn 预算腐化：新增环被「顺手」计入预算，警告静默累积 | 预算是**固定值 6**而非「当前数量」，超出即红；新增或消失均须改 W 清单（J14） |
| R9 | 收窄 `featureInvoke` 签名后遗漏调用点 | 调用点仅 3 处（N17）且全为静态调用，由 `tsc` 强制暴露；`ipc.ts` 为无出边叶子，不会被 service 反向依赖 |

---

## 10 阶段

| 阶段 | 内容 | 出口条件 |
|---|---|---|
| P1（消环 + 传输层） | M1–M17、M25–M28；G1 / G2 / G4 落地并接入 `check` | A1–A3 绿；A5 ①②③ 通过；A7 通过 |
| P2（挂载点归位） | M18–M20 | G1 R3 归零；A5 ④ 通过 |
| P3（注册表反转，可暂缓） | M21–M24 | G1 R2 归零；未落地时该规则以白名单形式记录并标注「暂缓」 |

P1 分三段合入：先 B1–B4 消掉 2 条 error（G2 的 error 归零），再 B9 消掉 44 条特性 warn，最后 B5 把 G2 接入 `check` 并把 warn 预算收紧到 6。P1 合入前 G2 不进 `check`（避免红基线阻断），先在本地运行验证。

---

## 11 承接关系（I87 归档后）

I87 归档后，仓库的「边界治理」议题不再有活跃文档。本规格承接其中**前端部分**，后端部分维持冻结、不在本规格内重启。

| 项 | 内容 |
|---|---|
| 上游文档 | I87-crate-boundary-optimization-spec / I87-crate-boundary-optimization-tasklist（均已归档） |
| 上游范围 | 后端 crate 边界三项：`assistant-crypto` 依赖面切分、`app_dirs` 消环与下沉、`cmd/chat/insert.rs` 迁移 |
| 上游终态 | 仅 `app_dirs` **消环**落地（`RiskTier` 归位 `src-tauri/src/app_dirs/registry.rs`）；其余共 37 条冻结 |
| 本规格承接 | 边界治理线的前端部分：角色模型（§3）、文件级环消解（§4.1 / §4.2 / §4.7）、挂载点归位（§4.4）、注册表反转（§4.5）、传输层收口（§4.3）、门禁（§5） |
| 本规格不承接 | 上述 37 条冻结项维持冻结；解冻须由独立规格重新拍板，不在本规格的 M / G / A 编号内 |
| 共用判据 | J3（文件级环分级）与 J5（被写方单向）与 I87 消环同源，属同一原则在前端的第二次应用，不另立判据；J13（namespace 单源）来自 I24 插件化契约，与 I87 的「依赖面收口」同构 |
| 门禁边界 | G1 / G2 扫描根仅 `src/**`，不扫 `src-tauri/**`（`.dependency-cruiser.cjs` 的 `exclude` 已覆盖 `src-tauri` / `references` / `temp-backup`）；后端门禁仍归 `scripts/gate/` 既有目录，本规格不注册新后端脚本 |

后续若重启后端边界，需满足两条前置：① I87 冻结项的恢复条件已成立（见其归档文档的暂缓清单）；② 新规格与本规格共用同一套「文件级环 + 反向边」判据，避免两处口径分裂。