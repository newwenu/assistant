# I93b — 磁盘余量事实

| 项 | 值 |
|---|---|
| 状态 | 已实施（B1–B3，见 [I93b-disk-free-space-tasklist](./I93b-disk-free-space-tasklist.md)） |
| 日期 | 2026-12-01 |
| 类型 | 事实层新增（单函数 + 一个 crate feature 开关） |
| 依据 | [I93-local-model-embedded-spec](./I93-local-model-embedded-spec.md)（唯一消费方）、[I93a-app-dir-managed-base-pre-spec](./I93a-app-dir-managed-base-pre-spec.md)（同阶段前置，决定「根在哪」，本文件决定「根还剩多少」）、[CODE-SPLIT-PRINCIPLE](../principle/CODE-SPLIT-PRINCIPLE.md) |
| 关联 | I76-resource-probe-spec（已归档，`assistant-resource-probe` 的来历与分层）、I61 / I67（存储盘点，已归档） |
| 一句话 | 在 `assistant-resource-probe` 里加一个**事实函数** `available_space(path) -> Option<u64>`，回答「这条路径所在的盘还剩多少字节」，供 I93 在导入前与设置页展示；不新增命令、不新增页签、不缓存。 |

**文档性质**：设计规格。只定事实口径与不可得语义，不记进度。

**编号约定**：`T1–T3` 术语、`J1–J7` 判定、`N1–N4` 基线、`C` 代码改动、`V1–V6` 验收、`INV1–INV4` 不变量、`X1–X4` 不做、`OQ1–OQ2` 待决、`K1–K3` 风险。

---

## 0 术语

| 编号 | 术语 | 含义 | 禁止 |
|---|---|---|---|
| T1 | **可用字节（available bytes）** | 该盘对**当前进程身份**可分配的剩余空间（`available_space` 口径），不是容量、不是已用 | 不用「剩余空间」含糊表述——容量 / 已用 / 可用三者不同 |
| T2 | **事实（fact）** | 一次调用给出一个可空标量，不含判定、不含阈值、不含文案 | 不叫「服务」「探测服务」——它没有生命周期 |
| T3 | **不可得（unavailable）** | `None`：路径不落在任何可枚举盘上（网络盘未映射、虚拟文件系统、平台不支持） | 不用 `0` 表示不可得——`0` 是「盘满了」，语义相反 |

---

## 1 现状

| 编号 | 事实 | 位置 |
|---|---|---|
| N1 | `assistant-resource-probe` 的定位是「进程资源采样」，输出 `ProcessSnapshotDto`；平台后端只产 `RawSnapshot` | `src-tauri/crates/assistant-resource-probe/src/lib.rs` |
| N2 | 该 crate 的 `sysinfo` 只开 `features = ["system"]`（`version = "0.40"`），无盘枚举能力 | `src-tauri/crates/assistant-resource-probe/Cargo.toml` |
| N3 | 应用层已依赖该 crate（workspace 依赖 `assistant-resource-probe`） | `src-tauri/Cargo.toml` |
| N4 | 存储页已有体积事实（`fs_stats` 的 `DirStats.bytes`），但那是**已占用**，不是**可用**；两者不可互推 | `src-tauri/src/app_dirs/fs_stats.rs` |

后果：I93 的「导入前检查空间」与「模型目录还剩多少」目前都算不出——只能靠导入失败后的 `ioError` 事后告知，而 8 GiB 的写入失败代价是「盘写满 + 部分文件残留」。

---

## 2 判定

| # | 判定 | 理由 |
|---|---|---|
| J1 | 只回答**可用字节**，不回答容量 / 已用 | 消费方需要的是「能不能放下这次导入」，容量与已用都不能回答这个问题（T1） |
| J2 | 归属 `assistant-resource-probe`，新增 `disk.rs`，开启 `sysinfo` 的 `disk` feature；**不新建 crate** | N3 已把该 crate 接进应用层；新建 crate 只为 30 行事实会重付一次依赖与编译成本 |
| J3 | **不改** `ProcessSnapshotDto`、**不加**设置页签：这是事实函数，不是采样页 | 事实函数与「一轮全系统枚举」是两种成本模型，混进快照会让每次轮询都枚举盘 |
| J4 | **不缓存**：每次调用重新取 | 盘余量是秒级变化的事实；缓存只会让「刚删了 10 GiB」的界面继续报旧值 |
| J5 | 路径不存在时，沿父目录上溯到第一个存在者再取 | 导入目标是「将要创建的目录」，它此刻必然不存在；直接 `None` 会让最常见场景失效 |
| J6 | 路径不落在任何可枚举盘上 → `None`，**不猜** | 猜一个「最近的盘」会在网络盘 / 挂载点场景下给出错误数字，比 `null` 更糟（T3） |
| J7 | 只给事实，不做「能否放下」的判定 | 阈值（含安全余量）属于消费方策略；事实层写死阈值会绑死所有消费方 |

---

## 3 设计

```rust
/// 事实函数：`path` 所在盘的可用字节（T1）。
/// `path` 不存在时沿父目录上溯（J5）；无可枚举盘时 `None`（J6 / T3）。
/// 不缓存（J4）、不 panic。
pub fn available_space(path: &Path) -> Option<u64>;
```

实现要点：

| 要点 | 做法 |
|---|---|
| 盘枚举 | `sysinfo::Disks`（`disk` feature）；取「挂载点最长且被 `path` 包含」的那块盘（避免 `/` 与 `/home` 双挂载时取错） |
| 父目录上溯 | 最多上溯到根；每层只做 `metadata` 存在性判断，不遍历 |
| 平台差异 | 盘枚举与余量读取三平台同一实现（`sysinfo` 已屏蔽）；仅挂载点比较有一对 `cfg` 分支：Windows 盘符大小写不敏感，而 `Path::starts_with` 只做精确组件比较（K3） |
| 失败 | 枚举失败 / 无匹配 → `None`；不返回 `Err`（事实缺失与错误是两回事） |

---

## 4 代码改动清单

| # | 文件 | 改动 |
|---|---|---|
| C1 | `src-tauri/crates/assistant-resource-probe/Cargo.toml` | `sysinfo` features 加 `"disk"` |
| C2 | `src-tauri/crates/assistant-resource-probe/src/disk.rs` | **新增**：`available_space()` + 挂载点匹配 + 父目录上溯 |
| C3 | `src-tauri/crates/assistant-resource-probe/src/lib.rs` | `pub mod disk;`（不 `pub use`，避免与 `source` / `tree` 的采样 API 混在一个命名空间） |
| C4 | `src-tauri/crates/assistant-resource-probe/tests/disk_available_space.rs`（新增）与同 crate `Cargo.toml` 的 `[dev-dependencies] tempfile` | 临时目录 `Some`；深层不存在路径上溯；不可得路径 `None` |

**不得**改动：`ProcessSnapshotDto` / `ResourceTabDto` / `MAX_ENTRIES` / 采样间隔常量（J3）。

---

## 5 验收

| 编号 | 判据 |
|---|---|
| V1 | 对存在目录返回 `Some(n)` 且 `n > 0`（盘未满的机器上） |
| V2 | 对「不存在的三层深路径」返回与最近存在父目录相同的值（J5）；因不缓存（J4），两次读取间盘余量可漂移，用例成对读取、任一次相等即成立 |
| V3 | 对不可枚举路径（如不存在的盘符 / 未挂载路径）返回 `None`，不返回 `Some(0)`（J6 / T3）；Unix 上该情形不可构造，用例仅在 Windows 执行 |
| V4 | 同一进程内连续两次调用结果独立（无缓存，J4） |
| V5 | 进程快照输出与改动前逐字段相同（J3） |
| V6 | `cargo test -p assistant-resource-probe` 通过；`cargo build` 无新增 warning |

---

## 6 不变量

| 编号 | 不变量 | 检查方式 |
|---|---|---|
| INV1 | 不缓存、不持有全局状态 | 代码审查（无 `static`） |
| INV2 | 不 panic、不 `unwrap` IO 结果 | `clippy` + 代码审查 |
| INV3 | 不改进程采样面 | V5 |
| INV4 | 不新增 tauri 命令 | 命令表 diff 为空 |

---

## 7 不做（`X`）

| 编号 | 不做 | 理由 |
|---|---|---|
| X1 | 不做「总量 / 已用 / 使用率」 | 消费方不需要（J1）；要展示使用率是另一块设计 |
| X2 | 不做后台轮询与变化订阅 | 轮询成本与「秒级事实」不匹配，消费方按需调即可（J4） |
| X3 | 不把盘信息塞进进程页签 | 页签是「一轮全系统枚举」的产物，成本模型不同（J3） |
| X4 | 不在事实层做阈值判定 | J7 |

---

## 8 待决（`OQ`）

| 编号 | 待决 | 影响 |
|---|---|---|
| OQ1 | 是否需要同时给 `total_space`（供「已用 / 总量」展示） | 若 I93 设置页要画使用条则需要；否则不做（X1） |
| OQ2 | 便携根在外接盘时，是否要区分「盘存在但路径不可读」与「盘不存在」 | 前者是 `Err`（IO 失败，如实暴露），后者是 `None`；两者不合并。可写性不由本能力回答（I93d §1 不做探针，写失败即 `ioError`） |

---

## 9 风险与缓解

| 编号 | 风险 | 缓解 |
|---|---|---|
| K1 | 开启 `disk` feature 增加编译时间与二进制体积 | 只在 `assistant-resource-probe` 内开启，不影响其它 crate 的 feature 面 |
| K2 | Windows 上未映射的网络盘不在 `Disks` 列表中 | 返回 `None`（J6）；消费方按「不可得」展示，不阻塞导入 |
| K3 | 挂载点重叠导致取错盘 | 「最长匹配优先」规则 + V2 的测试 |

---

## 10 交叉引用

| 主题 | 文档 |
|---|---|
| 消费方 | [I93-local-model-embedded-spec](./I93-local-model-embedded-spec.md) |
| 根位置（同阶段前置） | [I93a-app-dir-managed-base-pre-spec](./I93a-app-dir-managed-base-pre-spec.md) |
| 采样 crate 的来历 | I76-resource-probe-spec（已归档） |
| 已占用体积事实 | I61 / I67（已归档） |