# I86 — Orb 引擎驱动的窗口几何规格

| 项 | 内容 |
|---|---|
| 状态 | 已实施（R0–R3 落地；`cargo test` / `npm run typecheck` / `npm test` / `npm run lint:fix` 全绿；M1–M12 手工验收待执行，见 §10 实施偏差） |
| 日期 | 2026-11-27 |
| 类型 | 窗口几何规格（尺寸权威下放给渲染引擎） |
| 关联 | 架构：`docs/ARCHITECTURE.md` §3.1；启动分层：I75-startup-layering-spec（已归档）§5；拆分判据：`docs/principle/CODE-SPLIT-PRINCIPLE.md`；契约：`docs/CODE-INDEX.md` |
| 影响范围 | `assistant-config`（新增纯函数模块 + 常量 + conf 组）、`assistant-orb`（两个签名双轴化）、`assistant-protocol`（2 个 DTO 扩展 + 1 个新 DTO）、`src-tauri/src`（1 条新命令 + 6 处尺寸消费点）、前端 `src/orb`、`src/mascot`、`src/config` |
| 一句话 | 收起态 Orb 的窗口尺寸不再由前后端各自硬编码正方形，而是由渲染引擎的固有画板宽高比驱动：前端探测、后端派生并认可、两端只认后端回传的结果。 |

> 自包含：本文档单独交给实施者即可完成开发与验收。只引用《代码拆分原则》与既有规格，不复述其条款。
> 边界：**不改展开面板尺寸、不改渲染引擎实现、不引入 Rust 侧 `.riv` 解析器**（见 §0 D3、§1.2）。

---

## 0 判定

| # | 判定 | 结论 | 理由 |
|---|---|---|---|
| D1 | 尺寸权威归属 | **引擎的固有宽高比**是唯一输入，窗口尺寸由它派生 | 「引擎控制的窗口尺寸」的语义就是把尺寸定义权交给引擎；常量只保留兜底职责 |
| D2 | 派生权归属 | 派生公式只在 **Rust** 一处实现，前端不重复计算 | 前端一旦也实现一份，必然出现取整差 1px 的双源（球体 CSS 与窗口不一致 → 边缘露底或裁切） |
| D3 | 后端能否自行解析 `.riv` | **否**。不引入 Rust 侧 Rive 解析器 | 实测内置 `mascot.riv` 中 504 不以 u32 / float 明文存在，624 仅出现在无关字段；`.riv` 为变长编码二进制，自研解码器或绑 C++ `rive-runtime` 成本远超收益（§8 R1） |
| D4 | 探测位置 | **前端**：`@rive-app/webgl2` 运行时 `rive.bounds` / `rive.artboardWidth/Height` | 运行时已加载解析结果，`bounds` 直接给出画板包围盒（`rive.d.ts` 已声明，无需新增依赖） |
| D5 | 上报通道 | 新增自定义 Tauri 命令 `apply_orb_artboard_size`，**不让前端调 `window.setSize`** | capability 里虽开了 `core:window:allow-set-size`，但窗口几何的真相在 Rust（展开锚点、屏幕巡检、截图快照），前端直改会造成双源不一致 |
| D6 | 上报层级 | 在 `MascotRenderer` 的渲染器契约上统一加 `onIntrinsicSize`，三个渲染器各自实现 | GIF / SVG 切换后同样要上报，否则窗口会残留上一个渲染器的比例 |
| D7 | 基准边 | **长边恒为 `ORB_BALL_LONG_EDGE = 84`**，短边按比例派生 | 长边固定使窗口在两轴上都不超过现有 88px 包络，屏幕边界、吸附、巡检的既有行为不被放大 |
| D8 | 短边下限 | `ORB_BALL_MIN_SHORT_EDGE = 24`，低于则截断 | 过窄窗口的命中区不可抓取；截断产生的空档在透明窗口里不可见（§4.3） |
| D9 | 运行期真值 | **窗口实际尺寸**是运行期唯一真值；`OrbConf.ball_*` 只是建窗/复位提示 | 展开锚点从「旧收起窗口」反推球尺寸；收起锚点用 `conf.ball_*`（此时旧窗口是展开态，反推不出球）。配置漂移不会影响运行期几何 |
| D10 | 持久化 | `OrbConf` 新增 `ball_width` / `ball_height`（逻辑像素，`Option<u32>`） | 冷启动必须在引擎加载前就有正确尺寸，否则会先闪 88×88 再跳变 |
| D11 | 位置保持 | 改尺寸时**保持球心不动**，再按屏幕做一次 clamp | 尺寸变化若固定左上角，球会横向漂移半个差值，用户视角是「球自己挪了」 |
| D12 | 展开态处理 | 展开态只落盘、不改窗；收起路径按 conf 派生尺寸 | 展开态窗口是 424×604，此时 resize 会打断面板布局；收起本来就是一次 set_size，顺带套用即可 |
| D13 | 截图态处理 | 截图会话中命令直接返回当前几何、不落盘不改窗 | 会话期间窗口被撑成全屏，任何 resize 都会破坏快照/恢复不变式 |
| D14 | 正方形回归 | 84×84 派生结果必须仍是 88×88，行为逐字节不变 | 内置 `mascot.riv` 是 504×624（长方形），但 SVG/GIF 与历史配置必须能回到正方形基线 |
| D15 | 是否给用户开关 | **不提供**「强制正方形」设置项 | 想用正方形就选 SVG 渲染器（其固有尺寸即正方形），再给开关等于给同一件事两个入口 |
| D16 | 伴生 manifest | `RiveManifestDto` 新增 `artboard_width` / `artboard_height`（`Option<f64>`） | 自定义素材可在引擎加载完成前就拿到声明尺寸，首帧即正确；后端不解析 `.riv` 也能间接「认可」声明值 |

---

## 1 范围与交付

### 1.1 交付功能

| 编号 | 功能 |
|---|---|
| F1 | 前端探测：Rive 从 `rive.bounds` 取画板包围盒宽高；GIF 从 `naturalWidth/Height`；SVG 取固定 `viewBox` 正方形 |
| F2 | 后端派生：由画板宽高比派生球尺寸（长边 84、短边按比例、下限 24）与窗口尺寸（各加 2×`ORB_CHROME_INSET`） |
| F3 | 后端认可：clamp 越界、幂等、保持球心、屏幕内 clamp 一次、落盘 `OrbConf`、返回实际生效值 |
| F4 | 前端渲染：球体 hitbox 与渲染容器使用后端回传的逻辑尺寸，不再读常量 |
| F5 | 冷启动：建窗后、显示前按 `OrbConf.ball_*` 套用尺寸，无闪变 |
| F6 | 收起：`collapse_orb_panel` 按 conf 派生尺寸归位，非正方形窗口同样正确 |
| F7 | 展开：`expand_orb_panel` 用实际球尺寸（`inner_size - 2*inset` 反推）计算锚点 |
| F8 | 定位与巡检：`position_orb_window`、`ensure_orb_on_screen`、`anchor_bottom_right` 改为双轴 |
| F9 | 截图复位：`recover_leftover` 按 conf 派生双轴尺寸，不再写死正方形 |
| F10 | 伴生 manifest 声明尺寸：`artboardWidth/Height` 参与探测来源优先级 |
| F11 | 正方形回归：84×84 → 88×88 全链路不变 |

### 1.2 不交付

- 展开面板（420×600）的尺寸、锚点算法、方向判定：保持现状，只把「球尺寸」输入从常量换成实测值。
- Rust 侧 `.riv` 二进制解析、Rive 素材合法性深校验（仍只校验 `RIVE` 魔数）。
- 用户可见的尺寸设置项 / 比例设置项（D15）。
- 多球、多窗口、窗口可缩放。
- 非收起态的窗口尺寸联动（展开态不跟随）。

---

## 2 术语与硬约束

| # | 术语 / 约束 | 定义 |
|---|---|---|
| C1 | 画板固有尺寸 | 引擎声明的 artboard 包围盒宽高（逻辑单位），与容器大小无关 |
| C2 | 球尺寸 | 收起态球体的逻辑像素宽高，长边恒 84 |
| C3 | 窗口尺寸 | 收起态窗口逻辑像素宽高 = 球尺寸 + 2×`ORB_CHROME_INSET` |
| C4 | 硬约束·派生单点 | 派生公式只在 `assistant-config::ball_geometry` 一处实现；前端与其它 Rust 调用点只能调它或读回传值 |
| C5 | 硬约束·运行期真值 | 运行期以窗口实际尺寸为准；除建窗与异常复位外，不得用常量假设窗口形状 |
| C6 | 硬约束·前端不写窗口 | 前端禁止调用 `window.setSize` 改动 Orb 几何，尺寸只能经命令；位置仅保留拖拽这一条既有路径（`src/orb/OrbDrag.tsx` 的 `setPosition`），其余定位一律走命令。既有拖拽代码不属本次改造范围、不得据本条删除或改写 |
| C7 | 硬约束·包络不放大 | 派生后的窗口在两轴上都 ≤ 88px，且长边等于 88px（正方形时两轴均 88） |
| C8 | 硬约束·取整一致性 | 派生使用 `f64 → round`，物理换算使用 `logical * scale → round`；同一函数内不得混用 `as u32` 截断与 `round` |
| C9 | 硬约束·不破坏截图不变式 | 截图会话进行中，任何几何命令都必须是只读的 |
| C10 | 硬约束·布局 Fit 不变 | `RiveMascot` 必须保持 `Fit.Contain`；改 `Fit.Layout` 会让 `resizeDrawingSurfaceToCanvas` 覆写画板尺寸，探测结果失真 |

---

## 3 数据契约

### 3.1 `OrbConf` 新增字段

`src-tauri/crates/assistant-config/src/orb_conf.rs`：

```rust
#[serde(default)]
pub ball_width: Option<u32>,
#[serde(default)]
pub ball_height: Option<u32>,
```

- `new()` 默认 `None`，表示「引擎尚未上报」，此时走正方形兜底。
- 语义：**上次后端认可过的球尺寸**（逻辑像素），不是画板尺寸、不是窗口尺寸。
- 兼容：旧 `orb-config.json` 缺这两个键，`serde(default)` 反序列化为 `None`，无需迁移。
- **唯一写入口**：这两键只能由 `apply_orb_artboard_size` 命令写入。`patch_conf` 是通用 merge，而 orb 的 `ORB_SIDE_EFFECTS`（`src-tauri/src/cmd/config.rs`）只处理 `always_on_top` / `click_through`，任何 UI 或前端代码 patch 这两键都会造成「conf 已变、窗口未变」的静默漂移。因此 `apply_orb_conf` 必须先剔除 `ball_width` / `ball_height` 再合并（剔除后记一条 `warn` 日志），settings 侧也不得为它们生成可编辑控件。

同步改动：

| 文件 | 改动 |
|---|---|
| `src-tauri/crates/assistant-protocol/src/config.rs` | `OrbConfDto` 增加 `ball_width` / `ball_height`（`Option<u32>`，不加 `skip_serializing_if`，键恒在、值可 `null`；**不加** `#[ts(optional = nullable)]`，与 `OrbConfDto` 现有 `position_x` 等字段同范式，前端类型即 `number \| null`） |
| `src-tauri/crates/assistant-config/src/dto_bridge.rs` | `impl From<OrbConf> for OrbConfDto` 补齐两字段 |
| `src-tauri/tests/protocol_dto_roundtrip.rs` | `config_dtos_cover_every_config_field` 会自动覆盖；确认字段集合断言通过 |

### 3.2 `RiveManifestDto` 新增字段

`src-tauri/crates/assistant-protocol/src/mascot.rs`：

```rust
#[serde(default)]
#[ts(optional = nullable)]
pub artboard_width: Option<f64>,
#[serde(default)]
#[ts(optional = nullable)]
pub artboard_height: Option<f64>,
```

- 语义：素材作者声明的画板宽高（逻辑单位），可小数。
- 只有自定义 Rive 素材有伴生 manifest（`rive/custom-manifest.json`）；内置 `mascot.riv` 无 manifest，走运行时探测。
- **来源优先级**：声明值只用于「引擎未就绪」的抢先上报，`rive.bounds` 才是真值。二者关系固定为：
  1. manifest 就绪 → 立即上报一次声明值（首帧即正确比例）。
  2. `rive.bounds` 就绪 → 与「已上报过的值」比较，`Math.round` 后两轴差均 ≤ 1 视为一致，不再上报；超出则**以 bounds 为准**再上报一次（修正作者的过期/错误声明），并记一条 `info` 日志。
  3. 无 manifest 时跳过第 1 步，直接走第 2 步。
  4. 同一 `(src|buffer)` 生命周期内 bounds 最多纠正一次，避免抖动。
- 校验：`read_sibling_manifest` 反序列化后补一条校验——两字段要么都缺省，要么都 `> 0` 且 `<= 8192`；只给一半视为无效声明（记 warn 后按缺省处理）。
- 写入侧不得丢字段：`src/settings/shared/renderers/RiveManifestEditor.tsx` 的 `toDraft` / `toManifest` 是从草稿重建整个 manifest 的，新增字段必须随草稿透传（否则用户在该编辑器里保存一次，就静默清掉素材已声明的画板尺寸）。本期只做透传，不做编辑 UI、不做自动填充（§10）。
- 前向兼容代价：旧版应用读新版 manifest 会因 `deny_unknown_fields` 报错。安装路径在旧版上表现为「manifest invalid」，属可接受降级（用户可删伴生文件）。

### 3.3 新增 `OrbBallGeometryDto`

`src-tauri/crates/assistant-protocol/src/orb.rs`：

```rust
/// 收起态球体与窗口的实际几何（逻辑像素）。字段即后端认可后的结果。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrbBallGeometryDto {
    pub ball_width: u32,
    pub ball_height: u32,
    pub window_width: u32,
    pub window_height: u32,
    /// 是否已真实应用到窗口。`false` 表示几何已认可/落盘，但当前无法改窗（展开态 / 截图态）。
    pub applied: bool,
}
```

同步：`src-tauri/crates/assistant-protocol/tests/protocol_bindings.rs` 的 `decl` 列表按字母序插入 `OrbBallGeometryDto::decl(&cfg)`（位于 `NodeStateDto` 与 `OrbConfDto` 之间）。

### 3.4 命令

```rust
#[command]
pub fn apply_orb_artboard_size(
    app: AppHandle,
    artboard_width: f64,
    artboard_height: f64,
) -> Result<OrbBallGeometryDto, String>
```

| 入参状态 | 行为 | 返回 |
|---|---|---|
| 非有限、`<= 0`、`> 8192` | 拒绝 | `Err`（文案不面向用户，仅日志） |
| 截图会话进行中 | 只读：**不做派生**，直接回传 conf 中已认可的几何（`ball_*` + `ball_window_logical()`） | `Ok`，`applied = false` |
| 展开态（`inner_size` 任一轴 > 最大收起包络 88） | 派生并落盘 `OrbConf`，不改窗 | `Ok`，`applied = false`（回传**新派生**值） |
| 派生结果与当前窗口尺寸相同 | 幂等，不落盘不改窗 | `Ok`，`applied = false`（回传当前窗口几何） |
| 其它 | 保持球心 → 改窗 → 屏幕内 clamp → 落盘 | `Ok`，`applied = true` |

截图分支必须回传**旧几何**而不是新派生值：此时窗口是全屏态，前端若拿到新 `ballWidth/ballHeight`，会立刻按新球尺寸渲染进旧窗口（hitbox 仍用未变的 `windowWidth`），出现裁切或露缝；而窗口要等会话结束后的下一次上报才会真正改。展开态分支相反——新值落盘后由 `collapse_orb_panel` 套用，回传新值才能让前端与「收起时将要用的几何」保持一致。

命令注册：`src-tauri/src/ipc.rs` 的 `generate_handler` 增加 `cmd::apply_orb_artboard_size`（`ipc.rs` 现有 Orb 命令块在 14–22 行，插在 `cmd::snap_orb_to_screen` 之后）。前端调用不需要改 `src-tauri/capabilities/*.json`——那是核心/插件权限白名单，自有命令不受其约束。

前端 invoke 的键名用 camelCase（与 `orbService.getScreenSize` 传 `centerX` 一致），Rust 侧仍收 snake_case 参数。

### 3.5 生成物

改完 `OrbConfDto`、`RiveManifestDto`、`OrbBallGeometryDto` 后执行 `npm run contract:gen`，提交生成的前端契约（`src/types/protocol.contract.ts`）。禁止手改生成文件。

---

## 4 尺寸推导

### 4.1 定义

```
LONG   = ORB_BALL_LONG_EDGE = 84        // 球体长边（逻辑 px）
MIN    = ORB_BALL_MIN_SHORT_EDGE = 24   // 短边下限
INSET  = ORB_CHROME_INSET = 2           // 透明边缘
```

### 4.2 公式

```
输入 (w0, h0) = 画板固有宽高
ratio = w0 / h0

若 ratio >= 1:
    ball_w = LONG
    ball_h = round(LONG / ratio)
否则:
    ball_h = LONG
    ball_w = round(LONG * ratio)

short = min(ball_w, ball_h)
若 short < MIN:  短边置 MIN，长边保持 LONG

window_w = ball_w + 2*INSET
window_h = ball_h + 2*INSET
```

要点：

- **长边不放大**（D7/C7）：即使画板极端长条，窗口也绝不超出 88px 包络。
- **短边截断不留白边**：窗口透明，`Fit.Contain` 产生的空档在桌面上不可见，只有命中区会变窄——这正是 `MIN` 要保护的对象。
- **不修正比例误差**：取整后盒子的宽高比与画板可能差 0.1%~0.2%，`Fit.Contain` 会留亚像素空档，同样不可见。禁止为了消除这点误差而让窗口尺寸取小数（窗口尺寸必须是整数逻辑像素）。

### 4.3 取整与 clamp 顺序

1. 比例派生 → `round`；
2. 短边 clamp 到 `[MIN, LONG]`；
3. 窗口 = 球 + 2*INSET（整数运算，无取整）；
4. 物理换算：`(logical as f64 * scale).round() as u32`（仅用于屏幕 clamp 与截图复位，C8）。

### 4.4 示例

| 画板 (w0 × h0) | ratio | 球 (w × h) | 窗口 (w × h) | 说明 |
|---|---|---|---|---|
| 504 × 624（内置 `mascot.riv`） | 0.8077 | 68 × 84 | 72 × 88 | 本次目标形态 |
| 512 × 512 | 1.0 | 84 × 84 | 88 × 88 | 正方形回归基线 |
| 1000 × 200 | 5.0 | 84 × 24 | 88 × 28 | 短边触底 24 |
| 200 × 1000 | 0.2 | 24 × 84 | 28 × 88 | 竖长条 |
| 3000 × 100 | 30.0 | 84 × 24 | 88 × 28 | 极端长条，靠 MIN 兜底 |
| 未上报 / 无 manifest | — | 84 × 84 | 88 × 88 | 冷启动兜底 |

### 4.5 位置保持

改尺寸时以**球心**为不变量：

```
old_win = 当前窗口物理矩形
new_ball = 派生球尺寸（逻辑）
new_win_logical = new_ball + 2*INSET
delta_phys_w = new_win_w - old_win_w      // i64，可能为负
delta_phys_h = new_win_h - old_win_h
new_x = old_win.x - round(delta_phys_w / 2)
new_y = old_win.y - round(delta_phys_h / 2)
```

随后调用一次 `ensure_orb_on_screen`（带新窗口尺寸）把窗口拉回屏幕内，避免缩小后落在屏幕外。

### 4.6 DPI

- 改窗统一用 `tauri::LogicalSize`，跨显示器 DPI 变化由系统保持逻辑尺寸稳定，无需额外处理。
- 屏幕 clamp / 巡检用物理像素，按 `scale_factor` 换算（C8）。
- `ORB_HITBOX_*` 语义从「正方形边长」改为「窗口逻辑尺寸」，即 hitbox 恒等于窗口（含 2px 透明环），与现状一致。

---

## 5 后端落地

### 5.1 `assistant-config`：新增 `ball_geometry.rs`

放 `assistant-config` 而不是 `assistant-orb`，原因是依赖方向（已核对 `Cargo.toml`）：

- `assistant-vault` 依赖 `assistant-config`，而 `assistant-orb` 依赖 `tauri`；
- 若把派生函数放 `assistant-orb`，`assistant-config::OrbConf::ball_window_logical` 就必须依赖 `assistant-orb`，等于把 `tauri` 拖进 `assistant-vault` 的依赖图；
- 反向（`assistant-orb` 依赖 `assistant-config`）也不必要——`assistant-orb` 的双轴化函数只需要宽高参数，不需要派生。

`src-tauri/crates/assistant-config/src/ball_geometry.rs`（纯函数，无 tauri 依赖，便于单测）：

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BallSize {
    pub width: u32,
    pub height: u32,
}

/// 画板固有宽高 → 球尺寸。非有限 / 非正 / 超上限返回 None。
pub fn derive_ball_size(artboard_w: f64, artboard_h: f64) -> Option<BallSize>;

/// 球尺寸 → 窗口逻辑尺寸。
pub fn window_size(ball: BallSize, inset: u32) -> (u32, u32);

/// 改尺寸时保持球心：返回新的窗口左上角（物理像素）。
/// 入参用裸整数而非 `WindowBounds`，避免为此引入对 `assistant-orb` 的依赖。
pub fn keep_center(
    old_x: i32,
    old_y: i32,
    old_w: u32,
    old_h: u32,
    new_w: u32,
    new_h: u32,
) -> (i32, i32);

/// 由窗口逻辑尺寸反推球尺寸（运行期真值路径，D9）。
pub fn ball_from_window(window_w: u32, window_h: u32, inset: u32) -> BallSize;
```

`src-tauri/crates/assistant-config/src/lib.rs` 增加 `pub mod ball_geometry;`。

单测（`src-tauri/crates/assistant-config/tests/ball_geometry.rs`，集成测试，走公开 API；该目录已有同名范式 `orb_conf.rs` / `window_requirements_bindings.rs`）：

| 用例 | 断言 |
|---|---|
| 504×624 | `BallSize { width: 68, height: 84 }`，窗口 `(72, 88)` |
| 512×512 | `(84, 84)`，窗口 `(88, 88)` |
| 1000×200 | `(84, 24)`（短边触底） |
| 0 / 负数 / `NaN` / `inf` / 9000 | `None` |
| `ball_from_window(72, 88, 2)` | `(68, 84)`；`ball_from_window(88, 88, 2)` → `(84, 84)` |
| `keep_center` 正方形→长方形 | 球心坐标在变换前后相等（±1px 取整容差） |

`assistant-orb` 侧只做双轴化（§5.4 签名），不新增派生逻辑。

### 5.2 `assistant-config`：常量

`src-tauri/crates/assistant-config/src/constant.rs`：

| 旧 | 新 | 说明 |
|---|---|---|
| `ORB_COLLAPSED_SIZE: u32 = 84` | `ORB_BALL_LONG_EDGE: u32 = 84` | 语义由「正方形边长」变为「长边」 |
| `ORB_COLLAPSED_WINDOW_SIZE: u32 = 88` | 删除 | 由 `window_size()` 派生，不再作为常量 |
| `ORB_HITBOX_SIZE: u32 = 88` | 删除 | hitbox 即窗口尺寸，双轴后无「单边长」语义 |
| 新增 | `ORB_BALL_MIN_SHORT_EDGE: u32 = 24` | 短边下限 |

`ORB_CHROME_INSET`、`ORB_EXPANDED_*`、`ORB_SNAP_BORDER_X`、`WINDOW_EDGE_BUFFER` 不变。

### 5.3 `assistant-config`：conf 组

`src-tauri/crates/assistant-config/src/orb_conf.rs`：

```rust
impl OrbConf {
    /// 建窗 / 复位用的窗口逻辑尺寸：conf 有效则用，否则正方形兜底。
    pub fn ball_window_logical(&self) -> (u32, u32);
}
```

实现直接调同 crate 的 `ball_geometry::window_size`；有效性判据：`ball_width`/`ball_height` 均 `Some` 且均在 `[MIN_SHORT, LONG]`，否则兜底 `(88, 88)`（= `ORB_BALL_LONG_EDGE + 2*ORB_CHROME_INSET`）。

### 5.4 命令实现

命令写进现有的 `src-tauri/src/cmd/orb.rs`（该文件已是 Orb 命令族：conf / 穿透 / 吸附 / 屏幕尺寸，新命令属同一变化原因，按拆分原则 §1「只对应一个变化原因的文件不动」不另起文件）；`cmd/mod.rs` 已有 `pub use orb::*;`，无需新增声明。

流程按 §3.4 的表，关键顺序：

1. `derive_ball_size` → 失败即 `Err`。
2. `window_size` → `(ww, wh)`。
3. 截图判定优先：`crate::screenshot::is_active()` → **不派生、不落盘、不改窗**，直接回传 conf 已认可几何（§3.4）。
4. 展开态判定（`inner_size` 任一轴 > 88）→ 落盘 `OrbConf`（仅当与 conf 现值不同）→ 回传新派生值，`applied = false`。
5. 读 `outer_position` / `outer_size` / `scale_factor`。
6. 幂等判定：`inner_size` 两轴与 `round(logical * scale)` 相等即视为一致 → `applied = false`。若后续发现某缩放比下换算不闭合，改用 `(inner / scale).round() == logical` 比较，二者择一、不得同时存在。
7. `keep_center` → `set_position` → `set_size(LogicalSize)`。
8. `ensure_orb_on_screen`（新尺寸）→ 若返回新坐标则 `set_position`。
9. 落盘 `OrbConf`：`ball_width/height` + 实际 `position_x/y`。
10. 返回实际生效的 `OrbBallGeometryDto`。

单位约定：`derive_ball_size` / `window_size` 全程逻辑像素；与窗口 API 交互前统一 `logical * scale_factor → round` 转物理，回传 DTO 用逻辑值。

落盘一律经 `OrbConf::load()` / `save()`（与 `placement.rs` 巡检同范式），不要拿启动快照写回。

签名变更（`assistant-orb`，双轴化）：

```rust
// anchor_bottom_right：单值边长 → 双轴
pub fn anchor_bottom_right(area: &ScreenBounds, w: u32, h: u32, margin: i32) -> (i32, i32);

// ensure_orb_on_screen：hitbox 单值 → 双轴（win_w/win_h 已是双轴，无需改）
pub fn ensure_orb_on_screen(
    screens: &[ScreenBounds],
    win_x: i32, win_y: i32, win_w: u32, win_h: u32,
    chrome_inset: u32,
    hitbox_w: u32, hitbox_h: u32,
) -> Option<WindowBounds>;
```

> 现状 `ensure_orb_on_screen` 的 `win_w/win_h` 已是双轴，只有 `hitbox_size` 是单值；巡检路径也已传 `size.width/size.height`。所以双轴化只需改 `hitbox_size` 与 `anchor_bottom_right`，再补齐「建窗路径仍用单值 `collapsed_phys`」这一处。
>
> `hitbox_*` 的语义沿用现状：函数内部把视觉框算成 `(win + inset, hitbox_*)`，因此传**窗口尺寸**会让视觉框在右、下各多 `chrome_inset`（当前 `snap_orb_to_screen` 就是这么传的）。本次**只做单值→双轴，不改语义**：不要顺手改成传 `win - 2*inset`，那会改变 clamp 边界且现有测试未覆盖该差异。若要修正，另开一条变更并补测试。

### 5.5 尺寸消费点改造

| 文件 | 现状 | 改造 |
|---|---|---|
| `src-tauri/crates/assistant-orb/src/geometry.rs` | `snap_orb_to_edge` 已用 `bounds.width/height` | 无需改动 |
| `src-tauri/crates/assistant-orb/src/placement.rs` | `anchor_bottom_right(area, size, margin)`；`ensure_orb_on_screen(.., hitbox_size)` | 按上文签名双轴化；`WindowBounds::new` 调用不变 |
| `src-tauri/src/window/placement.rs` | 建窗路径 `collapsed_phys` 单值（`(88 * scale) as u32` 截断）、hitbox 传 `ORB_HITBOX_SIZE`；巡检路径已双轴但 hitbox 仍单值 | `position_orb_window` 改用 `conf.ball_window_logical()` 双轴 + `round` 换算（符合 C8）；建窗与巡检两处的 hitbox 都改传窗口双轴（巡检直接复用 `size.width/size.height`，建窗用刚算出的物理双轴） |
| `src-tauri/src/cmd/orb.rs` | `snap_orb_to_screen` 传 `ORB_HITBOX_SIZE` | 传窗口实际双轴；`snap_orb_to_edge` 的「已展开」判据不变 |
| `src-tauri/src/window/orb_panel.rs` | 两处 `ORB_COLLAPSED_SIZE` 同时充当「球宽」和「球高」（`ball_x`/`ball_y` 的球边，以及 `expand` 里 `EXPANDED_W/H - 球边` 的补偿）；`collapse` 的 `set_size` 写死正方形 | 拆轴：x 项用 `ball.width`、y 项用 `ball.height`。`expand`：球尺寸从**旧收起窗口**反推（`ball_from_window(old_logical_w, old_logical_h, INSET)`，旧窗口即收起态），窗口 `set_size` 仍为 `ORB_EXPANDED_WINDOW_*`。`collapse`：球尺寸取 `conf.ball_width/height`（旧窗口是展开态，反推不出），窗口 `set_size` 用 `conf.ball_window_logical()` 双轴 |
| `src-tauri/src/window/create.rs` | `apply_orb_geometry` 只调 `position_orb_window`，不设尺寸 | 在建窗后、`show_window` 前先按 `conf.ball_window_logical()` 设 `LogicalSize`，**再**定位（`position_orb_window` 依赖窗口尺寸）；此时窗口隐藏，无闪变 |
| `src-tauri/src/screenshot/orb_overlay/mod.rs` | `edge` 单值 | 双轴 `(w*scale, h*scale)`；尺寸取自 `conf.ball_window_logical()` |
| `src-tauri/crates/assistant-config/src/window_spec.rs` | `width/height` 均取 `ORB_COLLAPSED_WINDOW_SIZE`（88） | 该常量删除后改用 `ORB_BALL_LONG_EDGE + 2 * ORB_CHROME_INSET`（仍为 88），只作建窗初始值；真实尺寸由 `apply_orb_geometry` 覆盖 |

### 5.6 后端测试

| 位置 | 用例 |
|---|---|
| `assistant-config/tests/ball_geometry.rs` | §5.1 表 |
| `assistant-orb/tests/placement.rs` | `anchor_bottom_right` 改双轴后更新 2 个用例；新增「非正方形窗口贴右边缘」用例，断言 `snap_orb_to_edge` 后窗口右边缘 = 屏幕右 + `border_x` - `edge_buffer` |
| `src-tauri/src/screenshot/orb_overlay/snapshot.rs` | 现有用例中的 `88, 88` 保持（快照存实际物理尺寸，与形状无关）；补一条「72×88 快照可原样恢复」 |
| `src-tauri/tests/protocol_dto_roundtrip.rs` | `OrbConfDto` 字段集合断言随新字段通过 |

---

## 6 前端落地

### 6.1 渲染器契约

`src/mascot/core/types.ts`：

```ts
export interface MascotSize {
  width: number;
  height: number;
}

export interface MascotRendererProps {
  face: MascotFace;
  scene?: MascotScene;
  /** 方形：数字 / CSS 字符串；长方形：显式宽高。 */
  size?: number | string | MascotSize;
  visemeCode?: string;
  primaryColor?: number | null;
  secondaryColor?: number | null;
  rendererConfig?: RendererConfig;
  /** 引擎固有尺寸（逻辑单位）。仅在需要几何联动的宿主传（Orb）。 */
  onIntrinsicSize?: (size: MascotSize) => void;
}
```

- `size` 为数字/字符串时仍是「正方形边长」，`src/chat/message/MessageInput.tsx` 的 `size={44}` 行为不变（该处**不传** `onIntrinsicSize`）。
- 新增共享工具（建议放 `src/mascot/core/size.ts`）：`toBoxStyle(size) => { width, height }`，把三种入参统一成两轴 CSS 值；三个渲染器改用它的返回值，不再各自写 `typeof size === "number" ? ... : size`。

### 6.2 三个渲染器的固有尺寸来源

| 渲染器 | 来源 | 时机 |
|---|---|---|
| Rive（`RiveMascot.tsx`） | `rive.bounds`（用 `maxX-minX` / `maxY-minY`，包围盒可能带非零 `minX/minY`） | **回调优先**：`useRive` 的 `onRiveReady(rive)`（或参数里的 `onLoad`）触发时读一次 `bounds`；无效时才降级为 rAF 轮询（上限 2s，超时记 warn 放弃） |
| Rive 声明值优先 | `manifest.artboardWidth/Height` | manifest 就绪即可上报，不必等引擎 |
| GIF（`GifMascot.tsx`） | `<img>` 的 `naturalWidth/Height` | `onLoad` 回调 |
| SVG（`GhostyMascot.tsx`） | `VIEWBOX`（正方形） | 挂载即上报一次 |

结构注意：`RiveMascot` 是外层壳（探测 state machine 后渲染 `RiveStage`），真正的 `useRive` 在 `RiveStage` 内，`RiveStage` 以 `` `${src}|${stateMachine}` `` 为 key 重挂载。因此：

- `onIntrinsicSize` 必须由 `RiveMascot` 透传到 `RiveStage`（壳里那段「未 ready」的占位 `<div>` 不上报）。
- `RiveStage` 重挂载天然重置探测，无需手工清理；但**卸载不清空 `MascotRenderer` 的去重缓存**，所以重挂载后若比例相同，不会重复发命令（期望行为）。
- `RiveMascot` 的 `size` 默认值是 `"100%"`，`OrbBall` 传的是数值 84（本次改为显式宽高对象），`MessageInput` 传 44；三者都由 `toBoxStyle` 统一。

探测实现建议放 `src/mascot/renderers/rive/riveIntrospect.ts`（与 `readRiveSchema` 同文件、同风格）：

```ts
export function readArtboardSize(
  rive: Rive | null,
): { width: number; height: number } | null {
  if (!rive) return null;
  try {
    const b = rive.bounds;
    if (!b) return null;
    const w = b.maxX - b.minX;
    const h = b.maxY - b.minY;
    return w > 0 && h > 0 ? { width: w, height: h } : null;
  } catch {
    return null;
  }
}
```

- 轮询用 `requestAnimationFrame`，同一 `(src|buffer)` 生命周期内只启动一次，探测成功即停。
- `src` / `buffer` 变化（换素材）时重置探测状态并重新上报。
- 保持 `RIVE_LAYOUT = new Layout({ fit: Fit.Contain })`（C10）：`Fit.Layout` 会覆写 `artboardWidth`，探测失真。

### 6.3 `MascotRenderer` 去重

`src/mascot/MascotRenderer.tsx`：

- 透传 `onIntrinsicSize` 给具体渲染器：`MascotRenderer` 有**两条**渲染分支（未知渲染器回退 svg、正常渲染），两处都要透传，漏一处就会出现「切到未知渲染器后尺寸不更新」。
- `renderer === disabled` 时不透传（返回 `null`，不渲染）。
- 内部维护 `lastReportedRef`：把尺寸 `Math.round` 后比较，相同则不重复回调；`renderer` 变化时清空（切换后必然重新上报）。
- 回调不做任何 await，避免阻塞渲染路径。

### 6.4 上报与状态

`src/services/desktop/orbService.ts` 新增：

```ts
applyOrbArtboardSize(artboardWidth: number, artboardHeight: number):
  Promise<OrbBallGeometryDto>
```

`src/stores/orbStore.ts` 新增：

```ts
ballWidth: number;      // 默认 84
ballHeight: number;     // 默认 84
windowWidth: number;    // 默认 88（= ballWidth + 2*ORB_CHROME_INSET）
windowHeight: number;   // 默认 88
setBallGeometry: (g: { ballWidth: number; ballHeight: number;
                      windowWidth: number; windowHeight: number }) => void;
```

两套尺寸都进 store，是因为它们用途不同：球尺寸给渲染器/锚点计算，窗口尺寸给 hitbox 定位（§6.5）。窗口尺寸只在命令回传时更新；初始值由 conf 的 `ballWidth/ballHeight` + `2*ORB_CHROME_INSET` 推得（与后端 `window_size` 同式，不涉及 `84 → 短边` 的比例推导，符合 C4）。

新增 `src/orb/useOrbGeometry.ts`（挂载在 `OrbBall` 内，`OrbBall` 在收起/展开两态都常驻，只是隐藏 class）：

- 从 `getConfValue("orb")` 读 `ballWidth/ballHeight` 作为初始值（字段为 `number | null`，`null` 或缺失均取 `ORB_BALL_FALLBACK`）。
- 提供 `reportIntrinsic(size)`：串行化调用（同一时刻只允许一个 in-flight，后到的覆盖待发送值，避免连点切换渲染器打爆 IPC）。
- 收到 DTO 后调 `setBallGeometry(...)`；`applied === false` 时不额外动作（收起/展开路径会自然套用）。
- 失败只 `log.warn`，保留当前尺寸，不阻塞渲染。
- 与 `useOrbConfSync` 的 `ballWidth/ballHeight` 变化同步（conf 被后端落盘后前端 `fetchConf` 会拿到新值）；订阅本身用 `useConfGroup("orb")`（`getConfValue` 是 `getState()` 一次性读取，不触发重渲染，只用于初始值）。

### 6.5 `OrbBall` 使用后端尺寸

- `size={ORB_COLLAPSED_SIZE}` → `size={{ width: ballWidth, height: ballHeight }}`。
- hitbox 内联 `width/height` 用 **`windowWidth/windowHeight`**（与当前窗口 1:1，保持「整个窗口都可点/可拖」的既有行为；正方形时仍是 88×88），不是球尺寸、也不是 `100%`。
- `ballLeft` / `ballTop` 的 `calc(100% - ...)` 里替换为 `ORB_CHROME_INSET + ballWidth` / `ORB_CHROME_INSET + ballHeight`，让球在窗口内居中，四周各留 `ORB_CHROME_INSET`。
- 首次探测发生在 `orb-settling` 隐形期（`settled` 之前），用户看不到尺寸跳变；若探测晚于 settling 完成，改窗仍发生在一帧内，允许短暂可见变化（可接受，记入 §8 R5）。

### 6.6 `OrbExpand` 使用后端尺寸

- 方向判定里的球心/球边全部改用 `useOrbStore` 的 `ballWidth/ballHeight`（`ballCenterX = ballX + ballWidth/2`，`roomLeft = ballX + ballWidth - screenPos.x` 等）。
- `ORB_EXPANDED_WIDTH/HEIGHT`、`EXPAND_DIRECTION_HYSTERESIS_PX`、`PANEL_TRANSITION_MS` 不变。

### 6.7 常量

`src/config/constants.ts`：

| 旧 | 新 |
|---|---|
| `ORB_COLLAPSED_SIZE = 84` | `ORB_BALL_LONG_EDGE = 84` |
| `ORB_HITBOX_SIZE = 88` | 删除（hitbox 用 store 双轴） |
| 新增 | `ORB_BALL_MIN_SHORT_EDGE = 24`（仅用于兜底校验，不参与派生） |
| 新增 | `ORB_BALL_FALLBACK = { width: 84, height: 84 } as const`（该文件是纯常量、无任何 import，不引 `MascotSize` 类型以免 `config → mascot` 反向依赖） |

`ORB_CHROME_INSET` 保留。`src/assets/styles/global.css` 里的 `--orb-ball-size` / `--orb-hitbox-size` 经检索确认**无任何 `var()` 引用**，随本次一并删除；`--orb-chrome-inset` 若同样无引用亦删除，否则保留（实施时以 `grep` 结果为准，不做「顺手清理」）。

---

## 7 时序

| 场景 | 顺序 |
|---|---|
| 冷启动 | 建窗（88×88 兜底）→ `apply_orb_geometry` 按 conf 设尺寸（隐藏中）→ 定位 → 显示 → 前端挂载 → 探测 → 若与 conf 不一致则命令改窗 |
| 首次探测（内置素材） | Rive 加载完成 → `bounds` 有效 → 上报（画板 504×624）→ 后端派生 68×84 / 窗口 72×88 → 前端用回传值渲染 |
| 切换渲染器 | 旧渲染器卸载 → 新渲染器挂载 → 上报 → 后端改窗（`applied` 依当前态） |
| 换 Rive 素材 | `src`/`buffer` 变化 → 重置探测 → 重新上报 |
| 展开 | `setBallVisible(false)` → 前端计算方向（用 store 球尺寸）→ `expand_orb_panel`（Rust 用实测球尺寸算锚点）→ 窗口 424×604 |
| 收起 | `collapse_orb_panel`（Rust 按 conf 派生尺寸归位，几何与当前窗口无关）→ 前端 `setBallVisible(true)` |
| 展开态收到上报 | 落盘 conf、返回 `applied=false`；下次收起生效 |
| 截图会话中收到上报 | 只读返回，不落盘不改窗 |
| 截图异常复位 | `recover_leftover` 按 conf 派生双轴尺寸并 `reset_collapsed` |
| DPI 变化 | 逻辑尺寸不变；巡检用新 `scale_factor` 换算物理像素 |
| 位置巡检 | 每 800ms 用实际窗口双轴做 `ensure_orb_on_screen`（截图会话期间跳过） |

---

## 8 风险与边界

| # | 风险 | 处置 |
|---|---|---|
| R1 | `.riv` 无明文宽高，Rust 无法独立解析 | 已实测确认（504 非 u32/float 明文；624 仅出现在无关字段）；不自研解码器。认可链改为「引擎探测 → 后端派生」，并保留 manifest 声明作为素材侧声明通道 |
| R2 | 取整导致盒子比例与画板差 0.1%~0.2% | `Fit.Contain` 留亚像素空档，透明窗口不可见；禁止用小数窗口尺寸换取零误差 |
| R3 | 前后端各算一遍导致 1px 双源 | C4 单点派生 + 前端只读回传值（前端代码中不得出现 84→短边 的推导） |
| R4 | 极端长条窗口命中区过窄 | `ORB_BALL_MIN_SHORT_EDGE = 24`；低于则截断（窗口仍 24 短边，用户可抓） |
| R5 | 探测晚于 settling 完成 → 改窗发生在可见期 | 可见像素不移动：`keep_center` 保持球心、`.orb-hitbox` 是 flex 居中，变的只是窗口四周透明边（由 2px 收为 2px 内侧、外侧死区由 20px 收为 4px）。因此不构成「球跳一下」，允许发生在 settling 之后。彻底消除需在 `collapseOrbOnInit` 前 await 首次探测（列为 §10 优化项，不在本期） |
| R6 | 展开态改窗打断面板 | D12：展开态只落盘不改窗 |
| R7 | 截图期间改窗破坏快照 | D13 + C9：只读返回 |
| R8 | conf 与实际窗口不一致（外部改窗、异常退出） | D9：运行期以窗口实测为准；conf 只是提示 |
| R9 | 多显示器负坐标 | 沿用现有 `ensure_orb_on_screen` 的物理像素 clamp；`keep_center` 产生的新坐标同样过一遍 clamp |
| R10 | `assistant-config` / `assistant-orb` 依赖方向被改坏 | §5.1 已定：派生落 `assistant-config`（纯函数），`assistant-orb` 只做双轴签名。落地时不得新增 `assistant-config → assistant-orb` 依赖 |

---

## 9 验收

### 9.1 自动化

| 命令 | 期望 |
|---|---|
| `cargo test -p assistant-config` | `ball_geometry` 派生 / 反推 / `keep_center` 全绿；conf 往返、`ball_window_logical` 兜底用例通过 |
| `cargo test -p assistant-orb` | `placement` 双轴化后全绿 |
| `cargo test -p assistant-protocol --test protocol_bindings` | `OrbBallGeometryDto` 已导出，生成物无差异 |
| `npm run contract:gen` | `src/types/protocol.contract.ts` 含 `ballWidth` / `ballHeight` / `artboardWidth` / `artboardHeight` |
| `npm run typecheck` / `npm run lint` | 无新增错误 |
| `npm run contract:check` | 通过 |

### 9.2 手工

| 用例 | 期望 |
|---|---|
| 内置 `mascot.riv`（504×624）启动 | 球 68×84，窗口 72×88；无闪变（`orb-settling` 期间完成） |
| 切到 SVG | 球回到 84×84，窗口 88×88 |
| 切到自定义 Rive（带 manifest 声明尺寸） | 首帧即为声明比例，无需等引擎 |
| 自定义 Rive（无 manifest） | 引擎加载后收敛到探测比例 |
| 长方形窗口下点击展开 / 收起 | 面板位置正确，收起后球贴回原角，比例保持 |
| 长方形窗口拖到屏幕右边缘后松手 | 吸附后球体右缘不越过既有 `border_x` 语义 |
| 长方形窗口拖到屏幕外 | 巡检把窗口拉回屏内（两轴均可见） |
| 展开态切换渲染器 | 面板不跳变；收起后尺寸为新比例 |
| 截图会话中切换渲染器 | 窗口尺寸不变；会话结束后比例已更新 |
| 冷启动（conf 已有 68×84） | 首帧即 72×88，无 88×88 闪现 |
| 删除 `orb-config.json` 的 ball 字段 | 回落到 88×88 正方形，功能正常 |
| 125% / 150% 缩放 | 物理尺寸按比例换算，球体无模糊、无黑边 |

---

## 10 不做与后续

- **不做**：Rust 侧 `.riv` 解析、用户可见的比例/尺寸设置项、展开态尺寸联动、多球。
- **后续可选**：把首次探测前移到 `collapseOrbOnInit` 之前（消除 R5）；伴生 manifest 的写入侧（素材安装 UI）补上 `artboardWidth/Height` 的自动填充（需先有前端探测能力，可在同一命令链上顺带写入）。
- **文档同步**：`docs/ARCHITECTURE.md` §3.1 的「初始窗口 88×88」需改为「初始窗口由引擎固有比例派生，正方形基线 88×88」；`docs/CODE-INDEX.md` 增补 `src-tauri/crates/assistant-config/src/ball_geometry.rs` 与 `src-tauri/crates/assistant-config/tests/ball_geometry.rs` 条目，并在 `src-tauri/src/cmd/orb.rs`、`src/orb/useOrbGeometry.ts` 条目上补一句职责说明。

### 10.1 实施偏差（回填）

| # | 规格原文 | 实际落地 | 理由 |
|---|---|---|---|
| 1 | §6.2 探测实现建议 `readArtboardSize(rive: Rive \| null)` | 参数类型为结构化 `ArtboardBoundsHolder \| null`（`Rive` 实例结构上满足该形状） | 单测可直接传普通对象，避免为测试引入 rive 运行时依赖；行为与规格一致（`maxX-minX` / `maxY-minY`、异常与非法值返回 `null`） |
| 2 | §6.2 轮询「同一 `(src\|buffer)` 生命周期内只启动一次」 | effect 依赖含 `rive`，引擎从 `null` 变为就绪时会重跑一次探测 | `useRive` 的 `rive` 是异步产出；依赖它才能覆盖「挂载时引擎未就绪」的场景，其余约束（rAF 轮询、2s 超时 warn、成功即停）不变 |
| 3 | §6.7 `--orb-chrome-inset` 「若同样无引用亦删除」 | **保留** | 检索确认 `global.css` 的 `.orb-panel` 四边仍在用 `var(--orb-chrome-inset)`；按规格「以 grep 结果为准」执行 |
| 4 | §10 文档同步要求「`docs/CODE-INDEX.md` 增补条目」 | 条目由 `npm run docs:index` 现生成（该文件不入库、禁止手改）；两处职责说明落在 `docs/CODE-STRUCTURE.md`（§3.2 `src/orb/` 行、§4.2 命令层、§4.5 `assistant-config` 行） | 生成物与手写语义分离是仓库既有约定（`structure-index.mjs` 头注） |
| 5 | §9.2 手工验收 M1–M12 | 未执行 | 需本机启动应用逐项验证；自动化门禁已全绿，手工结果待补 |