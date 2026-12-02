# I96 任务清单 — Orb 悬浮球等比缩放

- 状态：待实施
- 日期：2026-12-02
- 规格：[I96-orb-ball-scale-spec.md](./I96-orb-ball-scale-spec.md)（执行前必读，本清单只给落点与动作）
- 批次依赖：B1 → B2；B1 → B3；B1、B3 → B4；B2、B3、B4 → B5（依据规格 §8）
- 完成判据口径：每条条目的完成判据为「落点已改 + 该批次门禁通过」，不另写中间态

---

## B1 — 配置与派生（规格 §3.1–§3.6、§4.1–§4.4、§7.1 A1–A7）

依赖：无

- [ ] `src-tauri/crates/assistant-config/src/constant.rs`：新增缩放相关常量（§3.1）
- [ ] `src-tauri/crates/assistant-config/src/ball_geometry.rs`：`derive_ball_size` 接入缩放参数（§4.1）
- [ ] `src-tauri/crates/assistant-config/src/orb_conf.rs`：配置组新增两字段（§3.2）
  - [ ] 补丁校验按 §3.3
  - [ ] 命令独占键按 §3.4
  - [ ] `ball_window_logical` 有效区间按 §3.5
- [ ] `src-tauri/crates/assistant-protocol/src/config.rs`：`OrbConfDto` 新增对应字段（§3.6）
- [ ] `src-tauri/crates/assistant-config/src/dto_bridge.rs`：补字段映射（§3.6）
- [ ] `src-tauri/crates/assistant-config/tests/ball_geometry.rs`：补派生用例（§7.1 A1–A3）
- [ ] `src-tauri/crates/assistant-config/tests/orb_conf.rs`：补校验与建窗尺寸用例（§7.1 A4、A6）

```gate-accept
wave: B1
- name: 契约生成与校验
  run: npm run contract:check
- name: 配置 crate 单测
  run: cargo test -p assistant-config
```

> gate-result: B1 | 未执行

---

## B2 — 生效链与阈值（规格 §5.1–§5.3、§6.1）

依赖：B1

- [ ] `src-tauri/src/cmd/orb.rs`：抽取共享几何入口，判定顺序按 §5.2
  - [ ] `apply_orb_artboard_size` 读取缩放比例并按 §5.1 落盘画板比例
  - [ ] `is_orb_expanded` 阈值按 §6.1
- [ ] `src-tauri/src/cmd/config.rs`：Orb 副作用表新增缩放条目（§5.3）
- [ ] 自检：展开态、截图态、幂等分支与 §5.2 逐条对齐

```gate-accept
wave: B2
- name: 后端单测
  run: cargo test
```

> gate-result: B2 | 未执行

---

## B3 — 前端边界与消费（规格 §3.1、§4.5、§7.1 A8）

依赖：B1

- [ ] `src/config/constants.ts`：镜像最大长边常量（§3.1）
- [ ] `src/orb/useOrbGeometry.ts`：合法区间上界按 §3.1 调整
- [ ] `src/orb/__tests__/useOrbGeometry.test.ts`：补边界用例（§7.1 A8）
- [ ] 自检：前端不新增几何推导与窗口写入（§4.5、C7）

```gate-accept
wave: B3
- name: 类型检查
  run: npm run typecheck
- name: Orb 几何用例
  run: npx vitest run src/orb/__tests__/useOrbGeometry.test.ts
```

> gate-result: B3 | 未执行

---

## B4 — 设置项与文案（规格 §3.7、§7.1 A9）

依赖：B1、B3

- [ ] `src/settings/core/field/fieldDefinitions.ts`：外观悬浮球分组新增设置项（§3.7）
- [ ] `src/i18n/locales/zh-CN/settings.json`：新增文案键（§3.7）
- [ ] `src/i18n/locales/en-US/settings.json`：新增同名文案键（§3.7）
- [ ] `src/settings/__tests__/fixtures/snapshot.full.json`、`snapshot.vaultless.json`：按新设置项重新生成

```gate-accept
wave: B4
- name: 设置快照更新
  run: npx vitest run src/settings/__tests__/settingsSnapshot.golden.test.ts -u
- name: 设置页用例
  run: npx vitest run src/settings/__tests__
- name: i18n 全项检查
  run: node scripts/check-i18n.mjs
- name: 静态检查
  run: npm run lint
```

> gate-result: B4 | 未执行

---

## B5 — 文档回写

依赖：B2、B3、B4

- [ ] `docs/ARCHITECTURE.md`：回写 Orb 尺寸与外观设置现状（§3、§4.3）
- [ ] `docs/DEVLOG.md`：追加本次决策与踩坑
- [ ] `docs/CODE-INDEX.md`：执行 `npm run docs:index -- --summary`
- [ ] `docs/store/I96-orb-ball-scale-spec.md`：状态改为已实施

```gate-accept
wave: B5
- name: 文档现状核对
  manual: true
  note: 对照规格 §3、§4.3 与实现，确认 ARCHITECTURE 描述与代码一致；确认 DEVLOG 条目记录的是决策与坑而非步骤
```

> gate-result: B5 | 未执行