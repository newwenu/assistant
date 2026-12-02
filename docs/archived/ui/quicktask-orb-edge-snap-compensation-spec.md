# 移除 Orb 贴边补偿常量

> 性质：轻量任务（quicktask）。单议题：删除渲染引擎驱动几何之后已失效的 `ORB_SNAP_BORDER_X = 24` 贴边补偿，并把巡检的「视觉框」修正为球体实际占位（窗口四周各内缩 `ORB_CHROME_INSET`）。
> 状态：已完成。
> 日期：2026-12-02。
> 依据：[doc-naming-spec](../../store/doc-naming-spec.md) §7、[crate-architecture](../../store/crate-architecture.md)；历史成因见 [DEVLOG](../../DEVLOG.md)（`ORB_SNAP_BORDER_X` 条目）。
> 关联：[quicktask-low-risk-crate-cleanup-spec](../infra/quicktask-low-risk-crate-cleanup-spec.md)（同属「无引用常量 / 冗余抽象清理」方向，本文只处理 Orb 贴边一处）。

---

## 0 依据与现状事实

### 0.1 边界

| 约束 | 本任务如何守住 |
|---|---|
| 不改 wire 契约与前端类型 | 只改 Rust 侧常量与纯计算函数，`OrbBallGeometryDto` / `OrbConf` 字段零变化 |
| 不动构建链 | 无 `build.rs`、无 feature、无依赖变更 |
| 不新增依赖 | 只用既有 `std` 与 crate 内类型 |
| 不碰行为敏感面 | 拖拽 clamp、展开方向滞回、位置持久化、吸附动画时长全部不动；只改「吸附目标 x」与「巡检视觉框」两处纯计算 |

### 0.2 现状事实

| 编号 | 事实 | 位置 |
|---|---|---|
| N1 | `ORB_SNAP_BORDER_X: i32 = 24` 只在 `snap_orb_to_edge` 调用点被读取，无其它引用，无常量断言测试 | `src-tauri/crates/assistant-config/src/constant.rs` L30、`src-tauri/src/cmd/orb.rs` L13/L277 |
| N2 | `snap_orb_to_edge(screens, bounds, edge_buffer, border_x)` 的 `border_x` 只加在**右边缘**目标上；左边缘目标 `screen.x + edge_buffer` 不加 | `src-tauri/crates/assistant-orb/src/geometry.rs` L166-190 |
| N3 | 该常量起源于旧几何「窗口 88、hitbox 48、hitbox 偏移 (12,12)」，用于补偿球心不在窗口中心；I1 中从 `ORB_VISUAL_CENTER_OFFSET_X` 解耦为独立常量 24 | `docs/DEVLOG.md`（`ORB_SNAP_BORDER_X` 条目）、`docs/archived/ui/I1-orb-no-clickthrough-spec.md` |
| N4 | 现几何：窗口 = 球 + `2 × ORB_CHROME_INSET`（2），前端 `.orb-hitbox` 铺满窗口并以 flex 居中球体，球在窗口四周各留 2px | `src-tauri/crates/assistant-config/src/ball_geometry.rs`、`src/assets/styles/global.css` L198-207、`src/orb/OrbBall.tsx` |
| N5 | 因此 `border_x = 24` 使右吸附目标越出屏幕 20px：窗口右缘 = 屏幕右 + 20，球右缘 = 屏幕右 + 18 | 由 N2 + N4 推导 |
| N6 | 巡检每 800ms 用 `ensure_orb_on_screen` 判定，`Some` 即 `set_position` + 写回 `OrbConf`，不判「是否与当前一致」；N5 的位置被判出屏且 clamp 后仍判出屏，形成每轮写盘的循环 | `src-tauri/src/window/placement.rs` L52-87 |
| N7 | `ensure_orb_on_screen` 的视觉框取 `(x + inset, y + inset, hitbox_w, hitbox_h)`，而 `hitbox_w/hitbox_h` 在所有调用点都由 `OrbWindowBox::uniform` 填成窗口宽高，于是视觉框右/下各多出 `inset`；窗口贴屏幕右/下缘（拖拽可达成）时永久判出屏，即使 `border_x` 为 0 | `src-tauri/crates/assistant-orb/src/placement.rs` L73-113 |
| N8 | `OrbWindowBox` 的 `uniform` 是唯一构造路径，`hitbox_w/hitbox_h` 恒等于 `w/h` | 同上；调用点 `src-tauri/src/window/placement.rs` L25/L71、`src-tauri/src/cmd/orb.rs` L116/L233 |
| N9 | `tests/placement.rs` 的 `snap_orb_to_edge` 用例全部传 `border_x = 0`，24 这条路径无覆盖 | `src-tauri/crates/assistant-orb/tests/placement.rs` L131-142、L174-179 |
| N10 | `slow-tests` 下的 `snap_edge_preserves_size` 用 100×100 输入却断言结果 88×88，断言本身写错 | 同上 L174-179 |

### 0.3 测试与调用点盘点

| 编号 | 事实 |
|---|---|
| T1 | `snap_orb_to_edge` 生产调用点唯一：`cmd/orb.rs` 的 `snap_orb_to_edge` 命令 |
| T2 | `ensure_orb_on_screen` 生产调用点三处：启动定位 `position_orb_window`、巡检线程、`cmd/orb.rs` 的尺寸变更与拖拽落点校正；全部走 `OrbWindowBox::uniform` |
| T3 | `ensure_orb_on_screen` 当前无单元测试，只有 `snap_to_nearest_screen` / `bounds_inside_screens` 的用例 |
| T4 | `ORB_SNAP_BORDER_X` 在 `docs/store` 与 `docs/ARCHITECTURE.md` 均无引用；仅存于归档文档与 DEVLOG（归档冻结不改） |

---

## 1 判定

| 编号 | 判定 |
|---|---|
| J1 | 吸附左右两侧的视觉结果必须对称：球缘距屏幕缘都是 `edge_buffer + ORB_CHROME_INSET` |
| J2 | 巡检的视觉框必须等于球体实际占位，不得使用「窗口 + 偏移」的近似；判定结果必须幂等（`Some` 修正后的位置再次判定应为 `None`） |
| J3 | 补偿量不能以「传 0」的方式留壳：失效的参数与常量一并删除，避免后人误以为它还有语义 |
| J4 | 吸附算法、动画、持久化、拖拽 clamp 的其余行为逐字不变 |

---

## 2 决策

| 编号 | 决策 | 理由 |
|---|---|---|
| O1 | 删除 `ORB_SNAP_BORDER_X`；`cmd/orb.rs` 去掉 import 与 `let border_x`，`snap_orb_to_edge` 改三参 | N1、N3；补偿前提（球心 ≠ 窗口中心）已不存在，留着只会右移 24px |
| O2 | `snap_orb_to_edge` 删除 `border_x` 参数，右目标 = `screen.x + width - bounds.width - edge_buffer` | N2；左右对称由 J1 保证，参数已恒为 0 |
| O3 | `ensure_orb_on_screen` 视觉框改为 `(x + inset, y + inset, hitbox_w - 2*inset, hitbox_h - 2*inset)`（`saturating_sub`），同步修正 `OrbWindowBox` 文档注释 | N7；命中区铺满窗口、球在其中居中，视觉区就是命中区四周内缩 `chrome_inset` |
| O4 | 保留 `OrbWindowBox` 与 `uniform` 不变，仅改视觉框计算 | N8；调用点零改动，风险最小；命中区未来若小于窗口仍可表达 |
| O5 | `tests/placement.rs`：`snap_orb_to_edge` 用例改三参并补左右对称断言；新增 `ensure_orb_on_screen` 的「贴边不再判出屏」与「修正幂等」用例；修正 `slow-tests` 中写错的尺寸断言 | N9、N10、J2 |

---

## 3 影响面

| crate / 目录 | 文件 | 改动 |
|---|---|---|
| `assistant-config` | `src/constant.rs` | O1（删常量） |
| `assistant-orb` | `src/geometry.rs`、`src/placement.rs`、`tests/placement.rs` | O2–O5 |
| `assistant-app` | `src/cmd/orb.rs` | O1（去 import 与实参） |
| 前端 / DTO / 构建链 | 无 | `contract:gen` 预期无 diff |

---

## 4 清单

- [x] Q1-1 删除 `ORB_SNAP_BORDER_X`，`cmd/orb.rs` 去 import 与 `let border_x`，`snap_orb_to_edge` 改传三参。验收：`cargo check -p assistant-app` 通过，全仓搜索 `ORB_SNAP_BORDER_X` 只剩文档历史记录
- [x] Q1-2 `geometry.rs` 的 `snap_orb_to_edge` 去掉 `border_x` 参数，右目标去掉补偿。验收：`cargo test -p assistant-orb` 中 `snap_orb_edge` 断言左 `4`、右 `1920 - 88 - 4`
- [x] Q2-1 `ensure_orb_on_screen` 视觉框按 `chrome_inset` 四周内缩，更新 `OrbWindowBox` 文档注释。验收：窗口 72×88 贴右缘（`x = 1920 - 72`）与贴下缘时返回 `None`
- [x] Q2-2 补测试：左右吸附对称（球缘距边相等）、部分出屏时修正后视觉框完整在屏、`ensure` 对修正结果再判返回 `None`、修正 `slow-tests` 的 100×100 断言。验收：`cargo test -p assistant-orb --all-targets` 全绿
- [x] Q3-1 在 `docs/DEVLOG.md` 追加一条记录（成因、两处改动、验证口径）。验收：条目含常量名与「巡检写盘循环」根因

---

## 5 不做项

| 项 | 原因 |
|---|---|
| 删除 `OrbWindowBox`、直接传 `WindowBounds` | 属公开 API 收敛，收益是少一层包装；本任务只改计算，不扩大调用点改动面 |
| 给巡检加「位置未变则跳过写盘」的短路 | 视觉框修正后已不再产生幽灵修正；真正的去重属巡检语义变更，另立议题 |
| 改 `WINDOW_EDGE_BUFFER` 取值或吸附动画时长 | 与补偿无关，用户可感知，需单独评估 |
| 修订归档文档中的 `ORB_SNAP_BORDER_X` 表述 | 归档冻结，按规则不改 |

---

## 6 门禁

在 `src-tauri` 目录下执行（不用 `--manifest-path`）：

```
cargo fmt -p assistant-config -p assistant-orb
cargo clippy -p assistant-config -p assistant-orb --all-targets
cargo test -p assistant-orb --all-targets
cargo check -p assistant-app
```

完成后跑仓库门禁（本任务不改 DTO，`contract:gen` 预期无 diff）：

```
npm run contract:gen
npm run typecheck
npm run lint
```