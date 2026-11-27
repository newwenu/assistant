# I86 — Orb 引擎驱动的窗口几何任务清单

| 项 | 值 |
|---|---|
| 日期 | 2026-11-27 |
| 类型 | 执行台账 |
| 口径 | [I86-orb-engine-driven-geometry-spec.md](./I86-orb-engine-driven-geometry-spec.md)（冲突时以规格为准） |
| 用法 | 每批次结束勾选并把实测结果写回本清单；未勾选项不得视为已完成 |

批次、判定、硬约束、风险一律沿用规格编号：`D1`–`D16`（§0 判定）、`C1`–`C10`（§2 硬约束）、`F1`–`F11`（§1.1 交付）、`§8-R1`–`§8-R10`（§8 风险，写作 `§8-Rn` 以免与批次 `Rn` 混淆）。本清单只记「改哪个文件、做什么动作」，不复述规格里的数值、字段清单与类型清单。

批次依赖：`R0` → `R1` → `R2`；`R3` 在 `R2` 之后（纯文档）。`R0` 与 `R1` 必须同一 PR 合入——`R0-3` 引入新常量后旧常量仍并存，`R1-1` 才删除旧常量并改完所有引用点；跨版本不允许两套常量共存。

> 所有 `cargo` 命令在 `src-tauri` 目录执行（不带 `--manifest-path`）；`npm` / `node` 在仓库根执行。
> PowerShell 先执行 `$OutputEncoding = [System.Text.Encoding]::UTF8; [Console]::OutputEncoding = [System.Text.Encoding]::UTF8;`；命令输出含逗号时追加 `| ForEach-Object { $_ -replace ',','|' }`。

---

## R0 契约与派生单点（§3、§5.1–§5.3）

- [ ] R0-1 新增 `src-tauri/crates/assistant-config/src/ball_geometry.rs`：`BallSize { width, height }` + `derive_ball_size` / `window_size` / `keep_center` / `ball_from_window` 四个纯函数，签名照 §5.1（C4、§8-R10）
  - `derive_ball_size`：非有限 / `<= 0` / `> 8192` → `None`；长边 `ORB_BALL_LONG_EDGE`；短边 `round` 后 clamp 到 `[ORB_BALL_MIN_SHORT_EDGE, ORB_BALL_LONG_EDGE]`（§4.2、§4.3、D7/D8）
  - `keep_center`：入参裸整数（不引 `WindowBounds`，避免新增 `assistant-config → assistant-orb` 依赖）；`i64` 差值 + `round(delta/2)`，防负数截断偏移（§4.5、§5.1）
  - 文件内零 `tauri` 依赖（§5.1）
- [ ] R0-2 `src-tauri/crates/assistant-config/src/lib.rs` 增 `pub mod ball_geometry;`，按字母序落 `app_conf` 之后、`conf_group` 之前
- [ ] R0-3 `src-tauri/crates/assistant-config/src/constant.rs` 增 `ORB_BALL_LONG_EDGE: u32 = 84`、`ORB_BALL_MIN_SHORT_EDGE: u32 = 24`；**本批不删** `ORB_COLLAPSED_SIZE` / `ORB_COLLAPSED_WINDOW_SIZE` / `ORB_HITBOX_SIZE`（删除在 R1-1，保持本批可编译）
- [ ] R0-4 `src-tauri/crates/assistant-config/src/window_spec.rs`：orb 的 `width` / `height` 改 `ORB_BALL_LONG_EDGE + 2 * ORB_CHROME_INSET`（值不变，仅换来源）（§5.5 末行）
- [ ] R0-5 `src-tauri/crates/assistant-config/src/orb_conf.rs`：增 `ball_width` / `ball_height`（`Option<u32>` + `#[serde(default)]`），`new()` 置 `None`；增 `ball_window_logical() -> (u32, u32)`（有效则派生，否则 `(88, 88)` 兜底）（§3.1、§5.3、D10）
  - **不改** `validate()`：越界值在 `ball_window_logical()` 内兜底，不把磁盘脏值升级成加载失败（`LOAD_POLICY = Lenient`）
- [ ] R0-6 `src-tauri/crates/assistant-config/src/dto_bridge.rs`：`impl From<OrbConf> for OrbConfDto` 补齐 `ball_width` / `ball_height`（§3.1）
- [ ] R0-7 `src-tauri/crates/assistant-protocol/src/config.rs`：`OrbConfDto` 增 `ball_width` / `ball_height`（`Option<u32>`，**不加** `skip_serializing_if`、**不加** `#[ts(optional = nullable)]`，与同结构 `position_x` 同范式）（§3.1）
- [ ] R0-8 `src-tauri/crates/assistant-protocol/src/mascot.rs`：`RiveManifestDto` 增 `artboard_width` / `artboard_height`（`Option<f64>` + `#[serde(default)]` + `#[ts(optional = nullable)]`）（§3.2、D16）
- [ ] R0-9 `src-tauri/crates/assistant-protocol/src/orb.rs`：新增 `OrbBallGeometryDto`（`ball_width` / `ball_height` / `window_width` / `window_height` / `applied`，`camelCase` + `deny_unknown_fields`）（§3.3）
- [ ] R0-10 `src-tauri/crates/assistant-protocol/tests/protocol_bindings.rs`：**两处**登记 `OrbBallGeometryDto`——`use` 导入清单、`declarations` 数组（字母序落 `NodeStateDto` 与 `OrbConfDto` 之间）（§3.3）
- [ ] R0-11 `src-tauri/src/cmd/mascot_asset.rs::read_sibling_manifest`：反序列化后校验两字段——要么都缺省，要么都 `> 0` 且 `<= 8192`；半声明记 `warn` 后按缺省处理（§3.2）
- [ ] R0-12 新增 `src-tauri/crates/assistant-config/tests/ball_geometry.rs`：§5.1 表 6 组用例（504×624 / 512×512 / 1000×200 / 非法入参 / `ball_from_window` 两组 / `keep_center` 球心不变 ±1px）
- [ ] R0-13 `src-tauri/crates/assistant-config/tests/orb_conf.rs` 补用例：两字段缺省 → `(88, 88)`；`68/84` → `(72, 88)`；越界与半声明 → 兜底；`serialize_deserialize_roundtrip` 覆盖新字段（§5.3、§5.6）
- [ ] R0-14 `npm run contract:gen`（仓库根）生成 `src/types/protocol.contract.ts` 并提交；**禁止手改生成文件**（§3.5、§9.1）
- [ ] R0-15 R0 门禁：`cargo test -p assistant-config`（cwd = `src-tauri`）、`cargo test -p assistant-protocol --test protocol_bindings`、`cargo test --test protocol_dto_roundtrip`、`npm run typecheck`

> 注：R0 出口时 workspace 级 `cargo build` 仍是绿的（旧常量未删），但前端类型已多出 `ballWidth/ballHeight`；无消费方，行为不变。

---

## R1 后端命令与消费点（§3.4、§5.4–§5.6）

- [ ] R1-1 `src-tauri/crates/assistant-config/src/constant.rs`：删 `ORB_COLLAPSED_SIZE` / `ORB_COLLAPSED_WINDOW_SIZE` / `ORB_HITBOX_SIZE`；保留 `ORB_BALL_LONG_EDGE` 语义为「长边」（§5.2、C2/C3）
- [ ] R1-2 `src-tauri/crates/assistant-orb/src/placement.rs`：`anchor_bottom_right(area, w, h, margin)` 双轴化；`ensure_orb_on_screen` 的 `hitbox_size: u32` 改为 `hitbox_w: u32, hitbox_h: u32`（`win_w/win_h` 已是双轴，不动）（§5.4、F8）
- [ ] R1-3 `src-tauri/crates/assistant-orb/tests/placement.rs`：更新 `anchor_bottom_right_insets_margin`、`anchor_bottom_right_respects_work_area_height` 两处调用；新增「非正方形窗口贴右边缘」用例，断言吸附后右边缘 = 屏幕右 + `border_x` - `edge_buffer`（§5.6）
- [ ] R1-4 `src-tauri/src/cmd/orb.rs`：新增 `#[command] apply_orb_artboard_size(app: AppHandle, artboard_width: f64, artboard_height: f64) -> Result<OrbBallGeometryDto, String>`，流程照 §5.4 九步（§3.4、F2/F3）
  - 入参拒绝：非有限 / `<= 0` / `> 8192` → `Err`（文案只进日志）
  - 截图会话中（`crate::screenshot::is_active()`）→ 只读回传，不落盘不改窗（C9、D13）
  - 展开态（`inner_size` 任一轴 > 88）→ 只落盘，`applied = false`（D12）
  - 幂等（`inner_size` 两轴 == `round(logical * scale)`）→ 不落盘不改窗，`applied = false`
  - 否则：`keep_center` → `set_position` → `set_size(LogicalSize)` → `ensure_orb_on_screen`（新双轴）→ 落盘 `ball_*` + 实际 `position_x/y` → `applied = true`（D11）
  - 落盘一律 `OrbConf::load()` / `save()`，不用启动快照（§5.4）
  - 单位：派生用逻辑像素，与窗口 API 交互前 `logical * scale → round`，回传 DTO 用逻辑值（C8）
- [ ] R1-5 同文件 `snap_orb_to_screen`：`ORB_HITBOX_SIZE` 改传 `size.width` / `size.height`；`snap_orb_to_edge` 的「已展开」判据不动（§5.5）
- [ ] R1-6 `src-tauri/src/ipc.rs`：`generate_handler!` 在 `cmd::snap_orb_to_screen` 之后增 `cmd::apply_orb_artboard_size`；`capabilities/*.json` **不改**（自有命令不受 ACL 约束）（§3.4）
- [ ] R1-7 `src-tauri/src/window/placement.rs::position_orb_window`：`collapsed_phys` 单值（`as u32` 截断）改为 `conf.ball_window_logical()` 双轴 + `round`；建窗路径与巡检路径两处 `ensure_orb_on_screen` 的 hitbox 都改传窗口双轴（巡检复用 `size.width/size.height`）（§5.5、C8）
- [ ] R1-8 `src-tauri/src/window/create.rs::apply_orb_geometry`：`position_orb_window` 之前先 `set_size(LogicalSize(conf.ball_window_logical()))`（此时窗口隐藏，无闪变；`position_orb_window` 依赖窗口尺寸，顺序不可颠倒）（§5.5、F5）
- [ ] R1-9 `src-tauri/src/window/orb_panel.rs`：`expand_orb_panel` 用 `ball_from_window(旧收起窗口逻辑宽高, ORB_CHROME_INSET)` 反推球尺寸、`collapse_orb_panel` 用 `conf.ball_width/height`；两处锚点公式 x 项用球宽、y 项用球高（含 `EXPANDED_W/H - 球边` 的补偿项）；`collapse` 的 `set_size` 改 `conf.ball_window_logical()`（§5.5、F6/F7、D9）
- [ ] R1-10 `src-tauri/src/screenshot/orb_overlay/mod.rs::recover_leftover`：`edge` 单值改双轴 `(w*scale, h*scale).round()`，尺寸取 `conf.ball_window_logical()`；`reset_collapsed` 的 `PhysicalSize` 传双轴（§5.5、F9、C9）
- [ ] R1-11 `src-tauri/src/screenshot/orb_overlay/snapshot.rs`：现有 `88, 88` 用例保持（快照存实际物理尺寸，与形状无关）；补一条「72×88 快照可原样恢复」（§5.6）
- [ ] R1-12 把 `apply_orb_artboard_size` 中可纯函数化的判定抽成纯函数并加 `#[cfg(test)]` 单测：入参拒绝 4 类、展开态判定、幂等判定、`keep_center` 后的新坐标；`AppHandle` 相关路径靠 R2 手工验收覆盖（§5.6）
- [ ] R1-13 R1 门禁：`cargo test -p assistant-orb`、`cargo test -p assistant-config`、`cargo test --lib`（cwd = `src-tauri`）、`cargo test --test protocol_dto_roundtrip`、`cargo test --test assembly_contract`、`npm run contract:verify`

---

## R2 前端探测、上报与几何消费（§6）

- [ ] R2-1 `src/mascot/core/types.ts`：新增 `MascotSize { width; height }`；`MascotRendererProps.size` 扩为 `number | string | MascotSize`；新增 `onIntrinsicSize?: (size: MascotSize) => void`（§6.1）
- [ ] R2-2 新增 `src/mascot/core/size.ts`：`toBoxStyle(size)` 把三种入参统一成两轴 CSS 值（数字 → `Npx`，字符串原样，对象 → `Wpx/Hpx`）；三个渲染器改用它，删除各自 `typeof size === "number" ? ... : size`（§6.1）
- [ ] R2-3 `src/mascot/renderers/rive/riveIntrospect.ts` 新增 `readArtboardSize(rive)`：`maxX-minX` / `maxY-minY`，`rive` 为空 / `bounds` 为空 / 宽高非正 / 抛异常 → `null`（§6.2）
- [ ] R2-4 `src/mascot/renderers/rive/RiveMascot.tsx`：`RIVE_LAYOUT` 保持 `Fit.Contain`（C10）；壳把 `onIntrinsicSize` 透传 `RiveStage`（壳里「未 ready」占位不上报）；上报来源优先级 = `manifest.artboardWidth/Height` 优先，否则 rAF 轮询 `readArtboardSize`（上限 2s，超时 `warn` 放弃）；`src` / `buffer` 变化重置探测（§6.2、F1/F10）
- [ ] R2-5 `src/mascot/renderers/gif/GifMascot.tsx`：`<img>` 的 `onLoad` 上报 `naturalWidth/Height`（§6.2）
- [ ] R2-6 `src/mascot/renderers/svg/GhostyMascot.tsx`：挂载即上报 `VIEWBOX × VIEWBOX`（正方形）（§6.2、D14）
- [ ] R2-7 `src/mascot/MascotRenderer.tsx`：**两条**渲染分支（未知渲染器回退 svg、正常渲染）都透传 `onIntrinsicSize`；`disabled` 返回 `null` 时不透传；`lastReportedRef` 按 `Math.round` 去重、`renderer` 变化清空（§6.3）
- [ ] R2-8 `src/services/desktop/orbService.ts`：增 `applyOrbArtboardSize(artboardWidth, artboardHeight)`，`invoke` 键名用 camelCase，返回 `OrbBallGeometryDto`（§6.4）
- [ ] R2-9 `src/stores/orbStore.ts`：增 `ballWidth` / `ballHeight` / `windowWidth` / `windowHeight`（默认 84/84/88/88）+ `setBallGeometry`（§6.4）
- [ ] R2-10 新增 `src/orb/useOrbGeometry.ts`：初值读 `getConfValue("orb")` 的 `ballWidth/ballHeight`（`null`/缺失 → `ORB_BALL_FALLBACK`）；订阅用 `useConfGroup("orb")` 做 conf 变化同步（`getConfValue` 是一次性读取，不触发重渲染）；`reportIntrinsic` 单飞串行（后到覆盖待发值）；收到 DTO 调 `setBallGeometry`；`applied === false` 不额外动作；失败只 `log.warn`（§6.4）
- [ ] R2-11 `src/orb/OrbBall.tsx`：挂 `useOrbGeometry`；`size` 改 `{ width: ballWidth, height: ballHeight }`；hitbox 内联 `width/height` 改 `windowWidth/windowHeight`；`ballLeft` / `ballTop` 的 `calc(100% - ...)` 改 `ORB_CHROME_INSET + ballWidth` / `+ ballHeight`（§6.5、F4）
- [ ] R2-12 `src/orb/OrbExpand.ts`：`ballCenterX/Y`、`roomLeft/Up` 改用 store 的球宽高；`ORB_EXPANDED_*`、`EXPAND_DIRECTION_HYSTERESIS_PX` 不变（§6.6）
- [ ] R2-13 `src/config/constants.ts`：`ORB_COLLAPSED_SIZE` → `ORB_BALL_LONG_EDGE`；删 `ORB_HITBOX_SIZE`；增 `ORB_BALL_MIN_SHORT_EDGE = 24`、`ORB_BALL_FALLBACK = { width: 84, height: 84 } as const`（该文件零 import，不引 `MascotSize`，避免 `config → mascot` 反向依赖）（§6.7）
- [ ] R2-14 `src/assets/styles/global.css`：删 `--orb-ball-size` / `--orb-hitbox-size`（已核实全仓库无 `var()` 引用）；`--orb-chrome-inset` **保留**（被同文件 orb 面板的 `top/left/right/bottom` 使用）（§6.7）
- [ ] R2-15 `src/settings/shared/renderers/RiveManifestEditor.tsx`：`toDraft` / `toManifest` 透传 `artboardWidth` / `artboardHeight`（该编辑器是从草稿重建整个 manifest，不透传会在保存时静默清掉素材已声明的尺寸）；本期不做编辑控件、不做自动填充（§3.2 写入侧、§10）
- [ ] R2-16 新增测试：`src/mascot/core/__tests__/size.test.ts`（`toBoxStyle` 三形态）、`src/orb/__tests__/useOrbGeometry.test.ts`（单飞去重、失败保留当前尺寸、`applied=false` 不抛）；`riveIntrospect.test.ts` 补 `readArtboardSize` 的非法/异常分支（§6.2、§6.4）
- [ ] R2-17 R2 门禁：`npm run typecheck`、`npm test`、`npm run lint:fix`（不复查 lint）；手工验收见下表

---

## R3 文档收口（§10）

- [ ] R3-1 `docs/ARCHITECTURE.md` §3.1：把「初始窗口 88×88」改为「初始窗口由引擎固有比例派生，正方形基线 88×88」（§10）
- [ ] R3-2 `docs/CODE-INDEX.md`：增 `src-tauri/crates/assistant-config/src/ball_geometry.rs` 与 `src-tauri/crates/assistant-config/tests/ball_geometry.rs` 条目；在 `src-tauri/src/cmd/orb.rs`、`src/orb/useOrbGeometry.ts` 条目上补一句职责说明（§10）
- [ ] R3-3 回填规格 §0 判定与 §10 的状态：记录实施中与规格的任何偏差（无偏差则注明「实现与规格一致」）；若 `ball_from_window` / `keep_center` 签名在落地时调整，同步改规格 §5.1 代码块（不以清单替代规格）
- [ ] R3-4 文档自查（仓库无链接脚本，人工执行）：`docs/` 内相对链接可解析、无本机绝对路径、活跃文档不指向 `docs/archived/`

---

## 验收对照

### 自动化（§9.1）

| 判据 | 落点条目 |
|---|---|
| `cargo test -p assistant-config` 全绿（派生 / 反推 / `keep_center` / conf 兜底） | R0-12 / R0-13 |
| `cargo test -p assistant-orb` 全绿（`placement` 双轴化） | R1-2 / R1-3 |
| `cargo test -p assistant-protocol --test protocol_bindings` 无差异 | R0-9 / R0-10 |
| `npm run contract:gen` 产物含 `ballWidth` / `ballHeight` / `artboardWidth` / `artboardHeight` | R0-14 |
| `npm run typecheck` / `npm run lint` 无新增错误 | R0-15 / R2-17 |
| `npm run contract:check` 通过 | R0-14 / R1-13 |

### 手工（§9.2）

| # | 用例 | 落点条目 |
|---|---|---|
| M1 | 内置 `mascot.riv`（504×624）启动 → 球 68×84、窗口 72×88，`orb-settling` 期间完成无闪变 | R1-8 / R2-4 / R2-10 |
| M2 | 切到 SVG → 球 84×84、窗口 88×88 | R2-6 / R2-7 / R1-4 |
| M3 | 自定义 Rive（带 manifest 声明）→ 首帧即声明比例 | R0-8 / R0-11 / R2-4 |
| M4 | 自定义 Rive（无 manifest）→ 引擎加载后收敛到探测比例 | R2-4 |
| M5 | 长方形窗口下展开 / 收起 → 面板位置正确、收起后贴回原角、比例保持 | R1-9 / R2-12 |
| M6 | 长方形窗口拖到屏幕右边缘松手 → 吸附语义与既有 `border_x` 一致 | R1-2 / R1-5 |
| M7 | 长方形窗口拖到屏幕外 → 巡检把窗口拉回屏内（两轴均可见） | R1-7 |
| M8 | 展开态切换渲染器 → 面板不跳变；收起后为新比例 | R1-4 / R2-7 |
| M9 | 截图会话中切换渲染器 → 窗口尺寸不变；会话结束后比例已更新 | R1-4 / R1-10 |
| M10 | 冷启动（`orb-config.json` 已有 68×84）→ 首帧即 72×88 | R0-5 / R1-8 |
| M11 | 删除 `orb-config.json` 的 ball 字段 → 回落 88×88 正方形 | R0-5 |
| M12 | 125% / 150% 缩放 → 物理尺寸按比例换算，球体无模糊、无黑边 | R1-4 / R1-7 / R1-10 |

---

## 硬约束对照（§2）

| # | 落点条目 |
|---|---|
| C1 画板固有尺寸 | R2-3 / R2-4 |
| C2 球尺寸（长边恒 84） | R0-1 / R2-13 |
| C3 窗口尺寸 = 球 + 2×inset | R0-1 / R0-5 |
| C4 派生单点 | R0-1（唯一实现）；R2-10 只读回传值，前端无 `84 → 短边` 推导 |
| C5 运行期真值 | R1-9（`expand` 反推）/ R1-7（巡检用实测） |
| C6 前端不写窗口 | R2-8 / R2-10（只走命令） |
| C7 包络不放大 | R0-1（长边固定 + 短边 clamp） |
| C8 取整一致性 | R0-1 / R1-4 / R1-7 / R1-10（统一 `round`） |
| C9 截图不变式 | R1-4（只读）/ R1-10 |
| C10 `Fit.Contain` 不变 | R2-4（不得改 `Fit.Layout`） |

---

## 风险落点（§8）

| # | 落点条目 |
|---|---|
| §8-R1 `.riv` 无明文宽高 | R0-11 / R2-4（引擎探测 + manifest 声明双通道，不做 Rust 解析） |
| §8-R2 取整比例差 | R0-1（整数逻辑尺寸 + `Fit.Contain` 亚像素空档） |
| §8-R3 前后端双源 | R0-1 / R2-10（C4） |
| §8-R4 极端长条命中区 | R0-1 / R0-3（`ORB_BALL_MIN_SHORT_EDGE`） |
| §8-R5 探测晚于 settling | R2-10（一帧内改窗；彻底消除列为后续） |
| §8-R6 展开态改窗打断面板 | R1-4（D12） |
| §8-R7 截图期间改窗 | R1-4 / R1-10（D13、C9） |
| §8-R8 conf 与窗口不一致 | R1-9 / R1-7（D9） |
| §8-R9 多显示器负坐标 | R1-4（`keep_center` 后仍过一次 `ensure_orb_on_screen`） |
| §8-R10 依赖方向 | R0-1（`keep_center` 用裸整数入参）/ R0-2 |

---

## 实测记录

| 日期 | 批次 | 命令 / 动作 | 结果 |
|---|---|---|---|
| — | R0 | 待执行 | — |
| — | R1 | 待执行 | — |
| — | R2 | 待执行 | — |
| — | 手工 | 待执行 | — |