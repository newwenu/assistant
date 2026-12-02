# 低风险 crate 结构清理

> 性质：轻量任务（quicktask）。单议题：把 `assistant-clock` / `assistant-i18n` / `assistant-orb` / `assistant-crash` / `assistant-config` 五个低风险 crate 的结构债一次性清理，且**不改 wire 契约（DTO）与前端类型**；不动构建链、不放宽关闭态与双语对齐门禁、无新增第三方依赖；源码落点 5 个 crate 的 `src` 目录 + 1 个调用点目录（`src-tauri/src/cmd/timekeeper`）；内联清单 15 项。
> 状态：已完成（B1–B5 已落地；五个 crate 的 `cargo test` 全绿）。
> 依据：[doc-naming-spec](../../store/doc-naming-spec.md) §7、[tasklist-writing-spec](../../store/tasklist-writing-spec.md)、[crate-architecture](../../store/crate-architecture.md)、[CODE-SPLIT-PRINCIPLE](../../principle/CODE-SPLIT-PRINCIPLE.md)（单一职责与去重复实现）。
> 关联：[quicktask-conf-group-mechanism-spec](./quicktask-conf-group-mechanism-spec.md)（本文 `assistant-config` 三项沿用其机制层口径，不推翻既有设计）。

---

## 0 依据与现状事实

### 0.1 边界

| 约束 | 本任务如何守住 |
|---|---|
| 不改 wire 契约与前端类型 | `text()` 仍返回 `&'static str`；`ClockRuntime::reset` 仅在本 crate 内增加 `now_ms` 参数并同步唯一生产调用点；`ScreenBounds` / `WindowBounds` 两个公开路径保留 |
| 不动构建链 | 不引入 `phf` 等构建期生成；`build.rs` 只算目录指纹的现状保留 |
| 不触发 DTO 同步 | `ClockSnapshot` 字段不变（`generation` 不进快照）；`contract:gen` 只作门禁重跑，预期无 diff |
| 不新增依赖 | 只用 `std`（`OnceLock` / 显式栈 / `Vec`）与既有 workspace 依赖 |
| 不碰行为敏感面 | `assistant-crash` 的 hook 安装时序与 panic 路径写入逻辑不动；`assistant-config` 的 `serde_ignored` 严格性不动 |

### 0.2 现状事实

| 编号 | 事实 | 位置 |
|---|---|---|
| N1 | `reset()` 是 `ClockRuntime` 中唯一不接受 `now_ms` 参数的方法，内部直接调全局 `now_ms()`；其余方法（`start` / `pause` / `resume` / `set_mode` / `snapshot`）全部由调用方注入时间 | `src-tauri/crates/assistant-clock/src/lib.rs` L258 |
| N2 | `elapsed_for` 与 `pause` 用 `(now_ms - started).max(0)`：先做减法再钳制，极端回拨下 `i64` 减法可溢出 | 同上 L131、L218 |
| N3 | `snapshot_inner` 用 `inner.duration_ms - elapsed`，依赖随后 `clamp(0, duration)` 兜底 | 同上 L143 |
| N4 | `generation` 是独立的 `AtomicU64`，`set_mode` / `pause` / `reset` 都在**释放锁之后**才 `bump_generation()`，存在「状态已变、generation 未变」窗口；`Ordering` 一律 `SeqCst` | 同上 L104、L120-124、L173、L218、L258 |
| N5 | `text()` 每次调用都 `format!("{resolved}\0{key}")` 造缓存键并取 `RwLock` 读锁；未命中的任意 key 被 `Box::leak` 永久驻留，缓存无界 | `src-tauri/crates/assistant-i18n/src/lib.rs` L69-93 |
| N6 | `locale_code()` 每次 `replace('_', "-")` + `to_ascii_lowercase()`，两次堆分配；输入已是 `zh-CN` / `en-US` 时也照做 | 同上 L60-66 |
| N7 | `WindowBounds`（geometry）与 `ScreenBounds`（hover）字段完全相同；`window_edges` 与 `screen_edges` 是两份同构实现 | `src-tauri/crates/assistant-orb/src/geometry.rs` L4、L95、L106；`src-tauri/crates/assistant-orb/src/hover.rs` L8-14 |
| N8 | `snap_orb_to_edge` 外层判一次 `bounds_inside_screens`，内部调用的 `snap_to_nearest_screen` 再判一次；单次调用最多两遍全量扫描 | `geometry.rs` L166、L159 |
| N9 | `PointerHoverObservation::now` 在 `Visible` 分支是**绝对时间**（与 `delay` 比较），在淡入淡出分支是**增量**；同一字段两种语义 | `hover.rs` L16-23、L46-96 |
| N10 | `opacity()` 的 `fade_secs == 0` 分支不可达（`HOVER_FADE_DURATION` 是常量 300ms） | `hover.rs` L99-110 |
| N11 | `walk_stats` 为递归遍历，崩溃目录由调用方传入、可配置为任意路径 | `src-tauri/crates/assistant-crash/src/crash_dump.rs` L44-92 |
| N12 | `install_crash_handler` 用 `std::mem::forget(h)` 让 handler 存活，语义隐晦 | 同上 L148-171 |
| N13 | 三个平台的 `write_dump` 各自重复 `match ... eprintln!` 两分支 | 同上 L218、L232、L245 |
| N14 | `amend_json_config` 走 `T → Value → BTreeMap → String → Deserializer` 五步，`BTreeMap` 往返只为合并顶层键 | `src-tauri/crates/assistant-config/src/json_config.rs` L216-264 |
| N15 | `recover_temp` 在 `fs::read` 失败时也删除 `.tmp`，本可恢复的字节被丢弃 | `src-tauri/crates/assistant-config/src/atomic_write.rs` L19-34 |
| N16 | `AppConf::new()` 手写一份默认值，与同文件 `default_*` 函数、字段上的 `#[serde(default = "...")]` 构成三处同源；其中 `close_to_tray` 的 `#[serde(default)]` 走 `bool::default() = false`，而 `new()` 给 `true` | `src-tauri/crates/assistant-config/src/app_conf.rs` L7-24、L44-45、L125-146 |
| N17 | 上述 `close_to_tray` 差异已被测试显式锁定（`deserialize_missing_optional_fields_use_defaults` 断言缺字段为 `false`），因此它属于产品口径而非笔误 | `src-tauri/crates/assistant-config/tests/app_conf.rs` L79-89 |

### 0.3 测试与调用点盘点

| 编号 | 事实 |
|---|---|
| T1 | `clock`：`tests/clock_runtime.rs` 覆盖墙钟重算、暂停恢复、完成幂等、generation 递增；含 2 处 `rt.reset()` 调用需随签名改传参 |
| T2 | `i18n`：`tests/i18n.rs` 覆盖双语切换、未知 key 兜底、`text()` 直查；本任务不改 API，测试无需改 |
| T3 | `orb`：`tests/hover.rs`（含 proptest）与 `tests/placement.rs`；`PointerHoverObservation` 仅在本 crate 与测试内使用，无 `src-tauri` 调用点 |
| T4 | `crash`：`crash_dump.rs` 内联测试覆盖目录创建、panic hook 落盘、产物统计、符号链接跳过 |
| T5 | `config`：`tests/atomic_write.rs` 有 4 个 `recover_temp` 用例；`tests/` 另有 `app_conf` / `structure` 等 |
| T6 | `clock` 的 `reset` 唯一生产调用点：`src-tauri/src/cmd/timekeeper/mod.rs` 的 `timekeeper_reset` |

---

## 1 判定

| 编号 | 判定 |
|---|---|
| J1 | 时间语义只能有一个入口：`ClockRuntime` 的所有方法都必须由调用方注入 `now_ms`，内部不得读全局时钟 |
| J2 | 溢出防护写成代码事实（`saturating_sub`），不靠事后 `clamp` 兜底 |
| J3 | 「状态 + 版本号」必须同锁原子更新；版本号只用于订阅方去重，不进入 DTO |
| J4 | i18n 目录是有限集合，加载期一次性定型；运行时不为已定义 key 付分配与加锁成本 |
| J5 | 几何类型只保留一份定义；公开路径用类型别名保留，跨 crate 调用点零改动 |
| J6 | 崩溃处理只做可读性重构，不改 hook 安装时序与 panic 路径的写入顺序 |
| J7 | 配置写回与恢复的语义变更必须能由既有测试表达，或在清单内显式改测试 |
| J8 | 默认值只有一个来源：`new()` 复用 `default_*`，字段标注与之一致 |

---

## 2 决策

| 编号 | 决策 | 理由 |
|---|---|---|
| O1 | `reset(&self, now_ms: Millis)`，生产调用点 `timekeeper_reset` 改传 `now_ms()`，测试改传固定值 | N1；与其余方法一致后，`reset` 才可被测试固定时间 |
| O2 | `elapsed_for` / `pause` 改 `now_ms.saturating_sub(started)`；`snapshot_inner` 的剩余时间改 `duration_ms.saturating_sub(elapsed)` 后再 `clamp(0, duration_ms)` | N2、N3；保留 `clamp` 只作为「不超过总时长」的上界，不再承担防负职责 |
| O3 | `generation` 移入 `ClockInner`（`u64`），在持锁状态下随状态变更一起 `+= 1`；`Ordering` 相关的 `AtomicU64` 整体删除，`generation()` 改为加锁读取 | N4；ticker 每轮读一次（`src-tauri/src/cmd/timekeeper/ticker.rs` L18），加锁成本可忽略。**不把 generation 放进 `ClockSnapshot`**，避免 DTO 变更 |
| O4 | `catalog()` 初始化时把每份目录的键值都 `Box::leak` 成 `&'static str` 并存入 `HashMap<&'static str, &'static str>`；`text()` 对命中 key 直接查表返回，不再构造缓存键、不再取锁；未命中 key 维持既有「leak + 缓存」语义 | N5；目录是有限集合，命中路径的分配与锁可整体消除，同时保留 `text() -> &'static str` 契约与未知 key 兜底行为 |
| O5 | `locale_code()` 先做零分配匹配（`eq_ignore_ascii_case`），未命中再走规范化 | N6；`zh-CN` / `en-US` 是绝对多数输入 |
| O6 | 新增 `Rect`（`x: i32` / `y: i32` / `width: u32` / `height: u32`），`hover::ScreenBounds` 与 `geometry::WindowBounds` 改为其类型别名；`window_edges` 与 `screen_edges` 合并为单个 `edges(Rect)` | N7；用别名而非改名，`src-tauri/src/screenshot/capture` 与 `placement.rs` 的既有路径全部继续可用 |
| O7 | `snap_orb_to_edge` 先算一次 `inside = bounds_inside_screens(...)`，把结果传给内部逻辑，不再二次判定 | N8 |
| O8 | `PointerHoverObservation` 拆为 `now`（绝对时刻，仅用于 delay 判定）与 `delta`（距上次更新的增量，仅用于淡入淡出推进）；同步改 `tests/hover.rs` 的 `obs()` 构造 | N9；两种语义分离后，状态机推进不再依赖「调用方按什么频率喂观测」的隐含约定 |
| O9 | `opacity()` 删除 `fade_secs == 0` 分支，改由 `HOVER_FADE_DURATION` 非零的常量断言保证 | N10；删死分支而不是留不可达代码 |
| O10 | `walk_stats` 改为显式 `Vec<PathBuf>` 栈遍历，保持「符号链接跳过、非常规文件跳过、NotFound 视为空目录」三条语义 | N11；崩溃目录可配置，深树不应有栈风险 |
| O11 | handler 改由 `static OnceLock<crash_handler::CrashHandler>` 持有，去掉 `std::mem::forget` | N12；存活意图写成类型事实，避免后人误删 `forget` 静默卸载 |
| O12 | 抽 `fn report_dump(result: std::io::Result<()>, path: &Path)`，三个平台分支只保留各自的 writer 构造 | N13 |
| O13 | `amend_json_config` 直接在 `serde_json::Map` 上合并补丁再序列化一次，删除 `BTreeMap` 往返；`serde_ignored` 收集未知键的段落原样保留 | N14；严格性来自 `serde_ignored`，与容器类型无关 |
| O14 | `recover_temp` 仅在读取成功后删除 `.tmp`；读取失败保留文件并 `log::warn!` | N15；留证优先于「清干净」，残留文件下次仍可被读取 |
| O15 | `AppConf::new()` 改为复用 `default_*` 函数与 `default_keybindings()`，删除手写常量；`close_to_tray` 的 `#[serde(default)]` **保持不动** | N16；只收敛「有 `default_*` 可复用」的字段，不改变任何反序列化结果。`close_to_tray` 的差异由 N17 锁定为既有产品口径，改动它属行为变更，不在本任务范围 |

---

## 3 影响面

| crate | 文件 | 改动 |
|---|---|---|
| `assistant-clock` | `src/lib.rs`、`tests/clock_runtime.rs` | O1、O2、O3 |
| 调用点 | `src-tauri/src/cmd/timekeeper/mod.rs` | O1（`timekeeper_reset` 传 `now_ms()`） |
| `assistant-i18n` | `src/lib.rs` | O4、O5（测试与 API 不变） |
| `assistant-orb` | `src/geometry.rs`、`src/hover.rs`、`src/lib.rs`、`tests/hover.rs`、`tests/placement.rs` | O6–O9 |
| `assistant-crash` | `src/crash_dump.rs` | O10–O12（内联测试同步） |
| `assistant-config` | `src/json_config.rs`、`src/atomic_write.rs`、`src/app_conf.rs`、`tests/atomic_write.rs`、`tests/app_conf.rs` | O13–O15 |
| DTO / 前端 / 构建链 | 无 | `contract:gen` 预期无 diff，仅作为门禁重跑 |

---

## 4 清单

### B1 assistant-clock

- [x] B1-1 `reset` 改为 `reset(&self, now_ms: Millis)`，`timekeeper_reset` 传 `now_ms()`，`tests/clock_runtime.rs` 两处改传固定值并补 `started_at_ms == None` 断言。验收：`cargo test -p assistant-clock` 全绿，且测试中不再出现无参 `reset()`
- [x] B1-2 `elapsed_for` / `pause` 改 `saturating_sub`，`snapshot_inner` 剩余时间改先 `saturating_sub` 再 `clamp`。验收：新增一条「`now_ms < started_at_ms` 时 elapsed 为 0 且不 panic」的用例
- [x] B1-3 `generation` 移入 `ClockInner`，持锁递增，删除 `AtomicU64` 与 `Ordering`；`generation()` 加锁读取。验收：既有 `generation_changes_on_state_commands` 通过，`ClockSnapshot` 字段零变化

### B2 assistant-i18n

- [x] B2-1 `catalog()` 加载期 leak 全部键值，`text()` 命中路径直查、不建缓存键、不取锁。验收：`tests/i18n.rs` 不改即全绿，未知 key 仍返回 key 本身
- [x] B2-2 `locale_code()` 增加零分配快路径。验收：`locale_code("zh-CN")` / `locale_code("en-US")` / `locale_code("zh_CN")` / `locale_code("fr-FR")` 四条断言

### B3 assistant-orb

- [x] B3-1 引入 `Rect`，`ScreenBounds` / `WindowBounds` 改为类型别名，`window_edges` / `screen_edges` 合并。验收：`src-tauri/src/screenshot/capture` 与 `placement.rs` 无编译错误
- [x] B3-2 `snap_orb_to_edge` 单次判定屏内。验收：`tests/placement.rs` 全绿，行为结果与改前一致
- [x] B3-3 `PointerHoverObservation` 拆 `now` / `delta`，状态机按新语义推进。验收：`tests/hover.rs`（含 proptest）全绿
- [x] B3-4 `opacity()` 删除 `fade_secs == 0` 死分支。验收：`tests/hover.rs` 不透明度断言全绿

### B4 assistant-crash

- [x] B4-1 `walk_stats` 改显式栈，保留符号链接 / 非常规文件 / NotFound 三条语义。验收：`dump_stats_skips_symlinks`、`dump_stats_missing_directory_is_empty_state` 全绿
- [x] B4-2 handler 改 `OnceLock` 持有，去掉 `mem::forget`。验收：`panic_hook_writes_into_given_directory` 仍只命中 1 份 `panic_*.log`
- [x] B4-3 三平台 `write_dump` 抽 `report_dump` 公共分支。验收：本机平台的 `cfg` 分支编译通过，且三个分支的日志文案与改前逐字一致

### B5 assistant-config

- [x] B5-1 `amend_json_config` 去 `BTreeMap` 往返，`serde_ignored` 段落保留。验收：`unknown config key` 报错与合并语义的既有用例全绿
- [x] B5-2 `recover_temp` 读取失败保留 `.tmp` 并告警。验收：`tests/atomic_write.rs` 四个用例全绿，新增「目录占位」用例仍返回 `None` 且文件不被删除
- [x] B5-3 `AppConf::new()` 复用 `default_*` 与 `default_keybindings()`，删除手写常量。验收：`tests/app_conf.rs` 全部用例不改即通过（尤其 `deserialize_missing_optional_fields_use_defaults` 保持 `close_to_tray == false`）

---

## 5 不做项

| 项 | 原因 |
|---|---|
| `text()` 改返回 `Option<&'static str>` | 属公开 API 变更，留给后续批次；本任务只做内部实现优化 |
| 构建期生成扁平静态表（`phf`） | 引入新依赖与构建期代码生成，收益仅启动期数百微秒 |
| `assistant-crypto` 的 `get_machine_id` 缓存 | 返回值由 `Vec<u8>` 改 `&'static [u8]` 是签名变更，单独成批 |
| `assistant-serial` / `assistant-resource-probe` 优化 | 需串口 IO 与进程采样行为验证，不属「低风险」 |
| 删除 `conf_group_shims!` | 涉及调用点 API 面收敛，超出本任务边界 |
| 修正 `close_to_tray` 在「缺字段」与「默认实例」上的取值差异 | 现有测试已锁定为产品口径（N17），改动属行为变更，需单独立项 |
| 动 `crash-handler` 安装时序、panic hook 内的写入顺序 | 崩溃路径上任何额外分配与重排都是风险 |

---

## 6 门禁

每个 crate 改完在 `src-tauri` 目录下执行（不用 `--manifest-path`）：

```
cargo fmt -p <crate>
cargo clippy -p <crate> --all-targets
cargo test -p <crate>
```

全部完成后统一跑一次仓库门禁：

```
npm run contract:gen
npm run typecheck
npm run lint
```

`contract:gen` 预期无 diff（本任务不改 DTO）。