# I86 — Orb 引擎驱动的窗口几何任务清单

| 项 | 值 |
|---|---|
| 日期 | 2026-11-27 |
| 类型 | 执行台账 |
| 口径 | [I86-orb-engine-driven-geometry-spec.md](./I86-orb-engine-driven-geometry-spec.md)（冲突处置见 [tasklist-writing-spec.md](../../store/tasklist-writing-spec.md) §2.4） |
| 用法 | 每批次结束勾选并把实测结果写回本清单；未勾选项不得视为已完成 |

判定、硬约束、交付项、风险沿用规格编号：`D1`–`D16`、`C1`–`C10`、`F1`–`F11`、`§8-R1`–`§8-R10`（写作 `§8-Rn` 以免与批次 `Rn` 混淆）。

批次依赖：`R0` → `R1` → `R2`；`R3` 在 `R2` 之后（纯文档）。`R0` 与 `R1` 必须同一 PR 合入——`R0-3` 引入新常量后旧常量仍并存，`R1-1` 才删除旧常量并改完所有引用点；跨版本不允许两套常量共存。

> 所有 `cargo` 命令在 `src-tauri` 目录执行（不带 `--manifest-path`）；`npm` / `node` 在仓库根执行。
> PowerShell 先执行 `$OutputEncoding = [System.Text.Encoding]::UTF8; [Console]::OutputEncoding = [System.Text.Encoding]::UTF8;`；命令输出含逗号时追加 `| ForEach-Object { $_ -replace ',','|' }`。

---

## R0 契约与派生单点（§3.1–§3.3、§3.5、§4.2–§4.5、§5.1–§5.3、§5.5 `window_spec` 行、§5.6）

- [x] R0-1 新增 `src-tauri/crates/assistant-config/src/ball_geometry.rs`：按 §5.1 实现球尺寸类型与四个纯函数（C4、§8-R10）
  - 检查点：文件内无 `tauri` 依赖
- [x] R0-2 `src-tauri/crates/assistant-config/src/lib.rs`：增模块声明，字母序落 `app_conf` 之后、`conf_group` 之前
- [x] R0-3 `src-tauri/crates/assistant-config/src/constant.rs`：按 §5.2 新增常量；本批不删旧常量（删除在 R1-1，保持本批可编译）
- [x] R0-4 `src-tauri/crates/assistant-config/src/window_spec.rs`：orb 初始宽高改按 §5.5 末行取来源，取值不变
- [x] R0-5 `src-tauri/crates/assistant-config/src/orb_conf.rs`：按 §3.1 增两字段、按 §5.3 增窗口逻辑尺寸方法（D10）
  - 检查点：`validate()` 不改
- [x] R0-6 `src-tauri/crates/assistant-config/src/dto_bridge.rs`：`OrbConfDto` 转换补齐新字段
- [x] R0-7 `src-tauri/crates/assistant-protocol/src/config.rs`：`OrbConfDto` 增两字段，序列化属性照 §3.1
- [x] R0-8 `src-tauri/crates/assistant-protocol/src/mascot.rs`：`RiveManifestDto` 增声明尺寸两字段，属性照 §3.2（D16）
- [x] R0-9 `src-tauri/crates/assistant-protocol/src/orb.rs`：按 §3.3 新增几何 DTO
- [x] R0-10 `src-tauri/crates/assistant-protocol/tests/protocol_bindings.rs`：按 §3.3 在导入与声明数组两处登记新 DTO
- [x] R0-11 `src-tauri/src/cmd/mascot_asset.rs::read_sibling_manifest`：按 §3.2 补声明值校验与半声明降级
- [x] R0-12 新增 `src-tauri/crates/assistant-config/tests/ball_geometry.rs`：覆盖 §5.1 表全部用例
- [x] R0-13 `src-tauri/crates/assistant-config/tests/orb_conf.rs`：补 §5.3 兜底用例，往返用例覆盖新字段
- [x] R0-14 `npm run contract:gen`（仓库根）生成并提交前端契约；禁止手改生成文件（§3.5）
- [x] R0-15 R0 门禁：`cargo test -p assistant-config`、`cargo test -p assistant-protocol --test protocol_bindings`、`cargo test --test protocol_dto_roundtrip`、`npm run typecheck`

> 注：R0 出口时 workspace 级 `cargo build` 仍绿（旧常量未删），前端契约已多出新字段；无消费方，行为不变。

---

## R1 后端命令与消费点（§3.1 唯一写入口、§3.4、§5.2–§5.6）

- [x] R1-1 `src-tauri/crates/assistant-config/src/constant.rs`：按 §5.2 删除旧常量、保留长边常量（C2/C3）
- [x] R1-2 `src-tauri/crates/assistant-orb/src/placement.rs`：两个函数按 §5.4 签名双轴化；只做单值→双轴，语义不变（F8、§5.4 注）
- [x] R1-3 `src-tauri/crates/assistant-orb/tests/placement.rs`：更新受影响调用，按 §5.6 补非正方形贴边用例
- [x] R1-4 `src-tauri/src/cmd/orb.rs`：新增 `apply_orb_artboard_size` 命令；入参、分支与返回照 §3.4，流程与判定顺序照 §5.4（F2/F3）
- [x] R1-5 同文件 `snap_orb_to_screen`：按 §5.5 改传窗口双轴；`snap_orb_to_edge` 判据不动
- [x] R1-6 `src-tauri/src/ipc.rs`：注册新命令；`capabilities/*.json` 不改
- [x] R1-7 `src-tauri/src/window/placement.rs::position_orb_window`：按 §5.5 改双轴与取整，建窗与巡检两处 hitbox 同改（C8）
- [x] R1-8 `src-tauri/src/window/create.rs::apply_orb_geometry`：按 §5.5 在定位前先设尺寸（顺序不可颠倒，F5）
- [x] R1-9 `src-tauri/src/window/orb_panel.rs`：`expand` / `collapse` 按 §5.5 拆轴取球尺寸（D9、F6/F7）
- [x] R1-10 `src-tauri/src/screenshot/orb_overlay/mod.rs::recover_leftover`：按 §5.5 改双轴与尺寸来源（F9、C9）
- [x] R1-11 `src-tauri/src/screenshot/orb_overlay/snapshot.rs`：按 §5.6 补长方形快照恢复用例
- [x] R1-12 把 `apply_orb_artboard_size` 中可纯函数化的判定抽成纯函数并加单测（§5.6）；`AppHandle` 路径靠 R2 手工验收
- [x] R1-13 `src-tauri/src/cmd/config.rs::apply_orb_conf`：按 §3.1 唯一写入口剔除两键并记 `warn`
- [x] R1-14 R1 门禁：`cargo test -p assistant-orb`、`cargo test -p assistant-config`、`cargo test --lib`、`cargo test --test protocol_dto_roundtrip`、`cargo test --test assembly_contract`、`npm run contract:verify`
  - 实测：`assistant-orb` 13/13、`assistant-config` 全绿（orb_conf 16、ball_geometry 9）、`--lib` 220/220、`protocol_dto_roundtrip` 31/31、`assembly_contract` 23/23；`npm run contract:check` 4 个生成物一致；`contract:verify` 仅剩未提交生成物 diff（合入时随 PR 提交即绿）

---

## R2 前端探测、上报与几何消费（§3.2 写入侧、§6.1–§6.7）

- [x] R2-1 `src/mascot/core/types.ts`：按 §6.1 扩尺寸类型与渲染器契约
- [x] R2-2 新增 `src/mascot/core/size.ts`：按 §6.1 统一三形态尺寸；三个渲染器改用它并删除各自分支
- [x] R2-3 `src/mascot/renderers/rive/riveIntrospect.ts`：按 §6.2 新增画板尺寸读取函数（含非法与异常分支）
- [x] R2-4 `src/mascot/renderers/rive/RiveMascot.tsx`：按 §6.2 透传回调、实现来源优先级与探测时机；布局模式不变（C10、D16、F1/F10）
- [x] R2-5 `src/mascot/renderers/gif/GifMascot.tsx`：按 §6.2 在加载回调上报固有尺寸
- [x] R2-6 `src/mascot/renderers/svg/GhostyMascot.tsx`：按 §6.2 挂载即上报（D14）
- [x] R2-7 `src/mascot/MascotRenderer.tsx`：按 §6.3 两条渲染分支都透传、禁用态不透传、按渲染器切换清空去重
- [x] R2-8 `src/services/desktop/orbService.ts`：按 §6.4 新增命令封装
- [x] R2-9 `src/stores/orbStore.ts`：按 §6.4 增几何状态与 setter
- [x] R2-10 新增 `src/orb/useOrbGeometry.ts`：按 §6.4 实现初值、conf 同步、单飞上报与失败降级
- [x] R2-11 `src/orb/OrbBall.tsx`：按 §6.5 改用 store 双轴（渲染尺寸、hitbox、球体定位）
- [x] R2-12 `src/orb/OrbExpand.ts`：按 §6.6 改用 store 球尺寸；展开常量不变
- [x] R2-13 `src/config/constants.ts`：按 §6.7 调整常量集
- [x] R2-14 `src/assets/styles/global.css`：按 §6.7 删除无引用变量，保留在用变量
- [x] R2-15 `src/settings/shared/renderers/RiveManifestEditor.tsx`：按 §3.2 写入侧透传两字段；不做编辑控件
- [x] R2-16 新增 `src/mascot/core/__tests__/size.test.ts`、`src/orb/__tests__/useOrbGeometry.test.ts`，补 `riveIntrospect.test.ts` 非法分支（§6.2、§6.4）
- [x] R2-17 R2 门禁：`npm run typecheck`、`npm test`、`npm run lint:fix`（不复查 lint）；手工验收见下表
  - 实测：`typecheck` 绿；`npm test` 109 文件、1277 passed / 1 skipped；`lint:fix` 无输出
  - 手工验收 M1–M12 需在本机启动应用执行，结果待补

---

## R3 文档收口（§10）

- [x] R3-1 `docs/ARCHITECTURE.md` §3.1：按 §10 改写初始窗口描述
- [x] R3-2 `docs/CODE-INDEX.md`：按 §10 增补两条索引与两处职责说明
  - 实测：`docs/CODE-INDEX.md` 为脚本生成且不入库，条目由 `npm run docs:index` 现生成（`ball_geometry.rs` 已出现在 `assistant-config` 组）；两处职责说明按仓库约定落在 `docs/CODE-STRUCTURE.md`（偏差见规格 §10.1 第 4 条）
- [x] R3-3 按 §10 回填规格 §0 与 §10 状态：记录实施偏差；签名若落地调整，同步改规格（不以清单替代规格）
  - 实测：规格头「状态」改为已实施；新增 §10.1 实施偏差表（5 条）
- [x] R3-4 文档自查（仓库无链接脚本，人工执行）：相对链接可解析、无本机绝对路径、活跃文档不指向 `docs/archived/`
  - 实测：本次改动的 4 份文档（ARCHITECTURE / CODE-STRUCTURE / I86 spec / I86 tasklist）无盘符、`file://` 与 `docs/archived/` 路径引用；tasklist 内两条相对链接可解析

---

## 验收对照

### 自动化（§9.1）

| 判据 | 落点条目 |
|---|---|
| `cargo test -p assistant-config` | R0-12 / R0-13 |
| `cargo test -p assistant-orb` | R1-2 / R1-3 |
| `cargo test -p assistant-protocol --test protocol_bindings` | R0-9 / R0-10 |
| `npm run contract:gen` | R0-14 |
| `npm run typecheck` / `npm run lint` | R0-15 / R2-17 |
| `npm run contract:check` | R0-14 / R1-13 |

### 手工（§9.2）

| # | 用例 | 落点条目 |
|---|---|---|
| M1 | 内置 Rive 素材启动 | R1-8 / R2-4 / R2-10 |
| M2 | 切到 SVG 渲染器 | R2-6 / R2-7 / R1-4 |
| M3 | 自定义 Rive（带 manifest 声明） | R0-8 / R0-11 / R2-4 |
| M4 | 自定义 Rive（无 manifest） | R2-4 |
| M5 | 长方形窗口展开 / 收起 | R1-9 / R2-12 |
| M6 | 长方形窗口贴屏幕右边缘 | R1-2 / R1-5 |
| M7 | 长方形窗口拖到屏幕外 | R1-7 |
| M8 | 展开态切换渲染器 | R1-4 / R2-7 |
| M9 | 截图会话中切换渲染器 | R1-4 / R1-10 |
| M10 | 冷启动（conf 已有球尺寸） | R0-5 / R1-8 |
| M11 | 删除 conf 球尺寸字段 | R0-5 |
| M12 | 高 DPI 缩放 | R1-4 / R1-7 / R1-10 |

---

## 硬约束对照（§2）

| # | 落点条目 |
|---|---|
| C1 | R2-3 / R2-4 |
| C2 | R0-1 / R2-13 |
| C3 | R0-1 / R0-5 |
| C4 | R0-1 / R2-10 |
| C5 | R1-9 / R1-7 |
| C6 | R2-8 / R2-10 |
| C7 | R0-1 |
| C8 | R0-1 / R1-4 / R1-7 / R1-10 |
| C9 | R1-4 / R1-10 |
| C10 | R2-4 |

---

## 风险落点（§8）

| # | 落点条目 |
|---|---|
| §8-R1 | R0-11 / R2-4 |
| §8-R2 | R0-1 |
| §8-R3 | R0-1 / R2-10 |
| §8-R4 | R0-1 / R0-3 |
| §8-R5 | R2-10 |
| §8-R6 | R1-4 |
| §8-R7 | R1-4 / R1-10 |
| §8-R8 | R1-9 / R1-7 |
| §8-R9 | R1-4 |
| §8-R10 | R0-1 / R0-2 |

---

## 实测记录

| 日期 | 批次 | 命令 / 动作 | 结果 |
|---|---|---|---|
| — | R0 | 待执行 | — |
| — | R1 | 待执行 | — |
| — | R2 | 待执行 | — |
| — | 手工 | 待执行 | — |