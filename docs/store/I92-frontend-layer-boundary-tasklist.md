# I92 任务清单 — 前端分层与边界治理

- 状态：B9 已落地并通过门禁；B1–B8 待执行
- 日期：2026-12-01
- 规格：[I92-frontend-layer-boundary-spec](./I92-frontend-layer-boundary-spec.md)
- 合入约束：B1 → B2 → B3；B4 与 B2 / B3 无文件重叠，可同批；B9 已落地（改动本身不依赖 B1–B4）；B5 在 B1–B4、B9 之后（其 `check` 全链需 error 归零）；B6 依赖 B5；B7 依赖 B5 且可暂缓；B8 依赖 B6
- 顺序依据：规格 §4.6（迁移顺序约束）
- 门禁块：围栏标记 `gate-accept`（代码中称「结构化执行块」），入口 `scripts/gate.mjs`（用法 `node scripts/gate.mjs --help`），字段与校验规则以 `scripts/gate/core.mjs` 顶部注释为准

> 执行前必须读批次标题所指规格章节。条目只写落点与动作，判定与取值见规格。

---

## B1 服务层抽取（§4.1 M1–M3）

依赖：无。合入：单独一批。

- [ ] `src/services/system/confSyncService.ts`：新建（M1）
- [ ] `src/services/system/themeService.ts`：新建（M3）
- [ ] `src/settings/core/runtime/settingsDispatcher.ts`：`dispatchConfPatch` 改为委托（M2）

完成判据：`wave` 内各命令通过；契约与注册表两步不红。

```gate-accept
wave: B1
- name: 类型检查
  run: npm run typecheck
- name: 门禁全链
  run: npm run check
```

> gate-result: B1 | 待执行 | 本行由 `npm run rust:gate` 执行后原地替换（通过与否都写）

---

## B2 主题链改接（§4.1 M4–M9）

依赖：B1。合入：单独一批；批内按 M4 → M8 顺序。

- [ ] `src/stores/system/themeStore.ts`：收缩为状态与单入口（M4）
- [ ] `src/components/ThemeToggle.tsx`：改调服务层（M5）
- [ ] `src/main.tsx`：启动链改调服务层（M6）
- [ ] `src/hooks/useTheme.ts`：订阅改调服务层（M7）
- [ ] `src/settings/core/runtime/settingsDispatcher.ts`：删除主题广播动作及相关 import（M8）
- [ ] `src/settings/core/registry/initSettingSystem.ts`：`theme_change` 副作用改调服务层（M8）
- [ ] `src/__tests__/startupBoundary.test.ts`：断言串同步（M6 / M9）
- [ ] `src/stores/system/__tests__/themeStore.test.ts`：新建（M9）
- [ ] `src/services/system/__tests__/themeService.test.ts`：新建（M9）

完成判据：`wave` 内各命令通过；`themeStore` 与 `settingsDispatcher` 互不 import（B5 前人工检索核对，B5 后由 G1 R1 强制）。

```gate-accept
wave: B2
- name: 类型检查
  run: npm run typecheck
- name: 主题链用例
  run: npx vitest run src/services/system/__tests__/themeService.test.ts src/stores/system/__tests__/themeStore.test.ts src/__tests__/startupBoundary.test.ts
```

> gate-result: B2 | 待执行 | 本行由 `npm run rust:gate` 执行后原地替换（通过与否都写）

---

## B3 Provider 链消环（§4.2 M10–M13）

依赖：B2（同改 `settingsDispatcher.ts`，不得并行）。合入：单独一批。

- [ ] `src/stores/providerStore.ts`：删除保存 / 删除动作与 dispatcher import（M10）
- [ ] `src/settings/provider/ProviderManager.tsx`：调用点改调 dispatcher（M11）
- [ ] `src/stores/__tests__/providerStore.test.ts`：删除已删动作的用例与 mock（M12）
- [ ] `src/settings/core/runtime/settingsDispatcher.ts`：两个 Provider 动作保持原样（M13）

完成判据：`wave` 内各命令通过；`providerStore` 不再 import dispatcher，且无被删动作的调用残留。

```gate-accept
wave: B3
- name: 类型检查
  run: npm run typecheck
- name: providerStore 用例
  run: npx vitest run src/stores/__tests__/providerStore.test.ts
```

> gate-result: B3 | 待执行 | 本行由 `npm run rust:gate` 执行后原地替换（通过与否都写）

---

## B4 传输层收口（§4.3 M14–M17）

依赖：无（与 B2 / B3 无文件重叠）。合入：单独一批。

- [ ] `src/services/desktop/storageService.ts`：迁入快照事件订阅与页面入口（M14）
- [ ] `src/settings/pages/storage/useStorageSnapshot.ts`：删除 `@tauri-apps/api/event` import，改调页面入口（M14）
- [ ] `src/settings/pages/storage/__tests__/snapshotLoader.test.ts`：import 路径同步（M14）
- [ ] `src/features/vault/settings/BiometricSwitchRender.tsx`：删除 `listen` import，改消费领域事件入口（M15）
- [ ] `src/vault/core/hooks/useVaultEvents.ts`：按 M15 补订阅入口（M15）
- [ ] `src/services/system/capabilityEvents.ts`：新建（M17）
- [ ] `src/stores/system/startupStore.ts`：订阅收口到 `capabilityEvents`（M17）

完成判据：`wave` 内各命令通过；M16 成立；`src/stores/**` 零 `@tauri-apps/api`（J6 / G1 R6）。B5 前以检索核对，B5 后由脚本强制。

```gate-accept
wave: B4
- name: 类型检查
  run: npm run typecheck
- name: 存储页与服务层用例
  run: npx vitest run src/settings/pages/storage/ src/services/__tests__/
```

> gate-result: B4 | 待执行 | 本行由 `npm run rust:gate` 执行后原地替换（通过与否都写）

---

## B9 特性反向边消解（§4.7 M25–M28）

依赖：B1–B4（`lint:cycles` 需 error 归零后才全绿；本批改动自身不依赖 B1–B4）。合入：单独一批。

位置说明：编号取 B9（补插批次，晚于既定 B1–B8 序列）；文件内按依赖顺序排在 B4 之后、B5 之前——B5 的 `check` 全链要求 error 归零，而本批与 B1–B4 无文件重叠，可并行推进。

- [x] `src/features/vault/ipc.ts`：新建，导出 `vaultIpc`（M25）
- [x] `src/features/vault/module.ts`：`ipc:` 改取 `vaultIpc`（M25）
- [x] `src/vault/core/vault.service.ts`：改 `featureInvoke(vaultIpc)`，删除 `@/features/vault/module` import（M25）
- [x] `src/features/timekeeper/ipc.ts` / `module.ts` / `tool/clock.service.ts`：同 M25 形态（M26）
- [x] `src/features/serial_debug/ipc.ts` / `module.ts` / `tool/serialDebug.service.ts`：同 M25 形态（M27）
- [x] `src/services/featureIpc.ts`：`featureCommand` / `featureInvoke` 收窄为 `FeatureIpc`，删除「无 `ipc` 时退回裸命令名」分支（M28）
- [x] `src/services/__tests__/featureIpc.test.ts`：新建，断言 `pluginCommand` / `featureCommand` 命令串与三个 `ipc` 常量命名空间（I9 / A4）

完成判据：`wave` 内各命令通过；`dependency-cruiser` 的 warn 环由 50 降至 6（仅剩 W1–W6），特性相关 warn 环为 0（A2）；三处命令串仍为 `plugin:vault|` / `plugin:timekeeper|` / `plugin:serial-debug|`（I9）；`src/features/*/module.ts` 内不再出现 `ipc:` 内联字面量（G1 R8 归零）。

本批不含环扫描条目：全量环扫描在 B2 / B3 落地前恒因 2 条既有 error 退出码 2，把它放进本批门禁只会得到一条与 B9 无关的红行。A2 以「人工运行 `npm run lint:cycles` 读 warn 计数」（已实测 50 → 6）判定，机器强制归 B5 的 `check-import-cycles.mjs`（含 warn 预算断言）。

实测补充（2026-12-01）：`npx depcruise src --config .dependency-cruiser.cjs --output-type err` 报 2 error + 6 warn（1427 模块 / 3323 依赖，warn 的 6 条与 W1–W6 逐条同构，仅起点旋转不同）；`featureInvoke(` 全仓 3 处调用点均已传 `ipc` 常量，无 `<module>` 形态残留。

```gate-accept
wave: B9
- name: 类型检查
  run: npm run typecheck
- name: 特性与服务用例
  run: npx vitest run src/features/ src/services/
```

> gate-result: B9 | 2026-12-01 15:19 | 通过 22/22 项 | 24.1s | base=3cbd25ee+dirty(128) · 自动生成行，请勿手动编辑；重复执行会原地替换本行

---

## B5 门禁脚本与接入（§5 G1 / G2 / G4）

依赖：B1–B4、B9。合入：单独一批。

- [x] `.dependency-cruiser.cjs`：根级配置，两条互补规则（`no-circular` error / `no-circular-lazy` warn）+ `combinedDependencies: false`（J3 / N16）
- [x] `package.json`：`dependency-cruiser@^18.9.0` devDependency 与 `lint:cycles`（现直调 depcruise，供 B9 阶段人工查看）
- [ ] `scripts/check-layer-boundaries.mjs`：新建，实现 G1 规则（R1–R8）、白名单与 `--self-test`（含 G3 活性）
- [ ] `scripts/check-import-cycles.mjs`：新建，实现 G2 包装（error 阻断、warn ≤ 6 预算、`unresolved` = 0、模块数金丝雀、闭合路径打印）与 `--self-test`
- [ ] `package.json`：`lint:cycles` 改指向 `scripts/check-import-cycles.mjs`，不再直调 depcruise
- [ ] `scripts/check.mjs`：lint 之后、契约检查之前新增两步，各带 `--self-test`（G4）

完成判据：两个脚本 `--self-test` 均按预期判红；在仓库上运行退出码 0；warn 环恰为 6 且与 W 清单逐条一致（J14 / A2）；G3 每条白名单都有对应命中。

```gate-accept
wave: B5
- name: 反向边脚本自检
  run: node scripts/check-layer-boundaries.mjs --self-test
- name: 环扫描脚本自检
  run: node scripts/check-import-cycles.mjs --self-test
- name: 反向边扫描
  run: node scripts/check-layer-boundaries.mjs
- name: 环扫描
  run: node scripts/check-import-cycles.mjs
- name: 门禁全链
  run: npm run check
```

> gate-result: B5 | 待执行 | 本行由 `npm run rust:gate` 执行后原地替换（通过与否都写）

---

## B6 特性挂载点归位（§4.4 M18–M20）

依赖：B5（需 G1 R3 断言）。合入：单独一批。

- [ ] `src/settings/core/lexicon/entryNameRegistry.ts`：新建，自 `settings/pages/storage/lexicon.ts` 迁入注册符号与守卫（M18）
- [ ] `src/settings/pages/storage/lexicon.ts`：删除已迁出符号，查找改调 core（M19）
- [ ] `src/features/vault/module.ts`：改从 core 导入（M20）

完成判据：`wave` 内各命令通过；G1 R3 通过（A3）。

```gate-accept
wave: B6
- name: 类型检查
  run: npm run typecheck
- name: 存储页与特性用例
  run: npx vitest run src/settings/pages/storage/ src/features/
- name: 反向边扫描
  run: node scripts/check-layer-boundaries.mjs
```

> gate-result: B6 | 待执行 | 本行由 `npm run rust:gate` 执行后原地替换（通过与否都写）

---

## B7 机制 → 领域注册表反转（§4.5 M21–M24，可暂缓）

依赖：B5。合入：单独一批；暂缓时本批不执行，G1 R2 按规格 §10 登记暂缓态。

- [ ] `src/settings/core/field/capabilityVisibility.ts`：新建（M21）
- [ ] `src/mascot/index.ts`：模块入口末尾注册工厂（M22）
- [ ] `src/settings/core/field/fieldDefinitions.ts`：改用 core 谓词，删除 `@/mascot` import（M23）
- [ ] `src/settings/core/field/__tests__/capabilityVisibility.test.ts`：新建（M24）

完成判据：`wave` 内各命令通过；G1 R2 通过（A3）。

```gate-accept
wave: B7
- name: 类型检查
  run: npm run typecheck
- name: 谓词用例
  run: npx vitest run src/settings/core/field/
- name: 反向边扫描
  run: node scripts/check-layer-boundaries.mjs
```

> gate-result: B7 | 待执行 | 本行由 `npm run rust:gate` 执行后原地替换（通过与否都写）

---

## B8 文档同步与总检（§7 A6）

依赖：B6。合入：可与其他批同批。

- [ ] `docs/CODE-STRUCTURE.md`：§3.2 表新增「角色」列并引用规格 §3.1（A6 ①）
- [ ] `docs/ARCHITECTURE.md`：分层章节标注已落地并引用规格（A6 ②）
- [ ] `docs/CODE-INDEX.md`：重新生成（A6 ③）
- [ ] `docs/store/I92-frontend-layer-boundary-spec.md`：§2 快照不回填（A6 ④）
- [ ] 冒烟核对（A5 ①②③④）

完成判据：`wave` 内各命令通过；冒烟四条通过。

人工冒烟（A5 ①②③④：双窗主题一致、Provider 增删刷新、存储页无监听泄漏、vault 状态随事件刷新）。不写进门禁块：`manual` 项会计入跳过数，使该批永远达不到「完整验收通过」，结果行也就不会被回写。人工项完成后在此处记一行时间与结论即可。

```gate-accept
wave: B8
- name: 门禁全链
  run: npm run check
- name: 全量用例
  run: npm run test
- name: 索引重生成
  run: npm run docs:index -- --summary
```

> gate-result: B8 | 待执行 | 本行由 `npm run rust:gate` 执行后原地替换（通过与否都写）

---

## 暂缓与恢复

B7 暂缓时的白名单登记与恢复前置见规格 §10 与 §9 R4；恢复时只执行本批条目。