# Provider 设置页列表与编辑 Drawer 规格

| 项 | 值 |
|---|---|
| 状态 | 实施中：9/12 已验收，B1-4 / B2-3 / B2-4 待手工失败态验证（清单内联） |
| 日期 | 2026-11-27 |
| 类型 | 简易规格（quicktask，命名与清单规则见 [doc-naming-spec](../../store/doc-naming-spec.md) §7） |
| 依据 | [CODE-REVIEW-PRINCIPLE](../../principle/CODE-REVIEW-PRINCIPLE.md) D1（确定行为）、D4（职责边界、无双实现）、D5（一致性收敛到单点）、D6（文档与代码一致）、D11（安全与隐私）、D15（可访问性）；[CODE-SPLIT-PRINCIPLE](../../principle/CODE-SPLIT-PRINCIPLE.md)（组件职责）；[doc-naming-spec](../../store/doc-naming-spec.md) §7（本文文件名与内联清单） |
| 关联 | [I85 存储条目管理弹窗规格](../../store/I85-storage-entry-manage-dialog-spec.md)（同类「列表 + 弹窗」范式，本文沿用其 §5.4 焦点回还与「单一入口」口径）；[dom-identifier-spec](../../store/dom-identifier-spec.md)（本文不引入 `data-testid`，沿用其 X2 口径） |
| 影响范围 | 前端：`src/settings/provider/**`（新增 `ProviderRow.tsx`、`ProviderDrawer/{index.tsx,useProviderForm.ts,sections.tsx}`，删除 `ConnectDialog/**`）、`src/settings/provider/provider.css`、`src/i18n/locales/{zh-CN,en-US}.json`。**不改**：`src-tauri/**`、`src/types/protocol.contract.ts`（不跑 `contract:gen`）、`src/stores/providerStore.ts`、`src/settings/core/provider/**`、`src/chat/**`。**无新增依赖**（antd `Drawer` 已在 `McpServerSettings` 与 `agentMode` 使用） |
| 一句话 | 列表从「Dropdown 菜单找编辑」改为「整行可点 + 行尾直连按钮」，编辑从 Modal 换成 Drawer，并补齐加载 / 空态 / 错误 / 保存失败的状态矩阵 |

---

## 1 现状事实

| 编号 | 事实 | 位置 |
|---|---|---|
| F1 | 行内只有 Dropdown「更多」，编辑与删除藏在二级菜单；行本身不可点 | `src/settings/provider/ProviderManager.tsx` 行渲染 |
| F2 | 搜索命中 0 时整页空白：过滤只作用于 `sections`，空态判定却用全量 `items.length` | `ProviderManager.tsx` 的 `sections`；`src/settings/shared/EntityListContent.tsx` |
| F3 | `loading` 有状态无 UI；`providersError` 只在 `providers.length === 0` 时展示，有数据时重载失败完全静默 | `ProviderManager.tsx` 顶部条件渲染 |
| F4 | 保存 loading 形同虚设：`onSubmit` 是同步签名，`finally setSaving(false)` 先于异步保存完成；保存失败无 catch，弹窗不关、无提示 | `ConnectDialog/useConnectForm.ts`、`ProviderManager.tsx` 的 `handleConnect` |
| F5 | 编辑态密钥语义双写：`apiKeyChanged`（提交装配）与 `keepIfEmpty`（schema）表达同一件事；输入框留空既表示「保留原密钥」，又看不到原值 | `useConnectForm.ts`、`ConnectDialog/fieldSchemas.ts` |
| F6 | 默认模型 Select 不支持搜索；`ModelConfig` 已带 `vision` / `pdf` / `attachment` 能力字段，UI 未使用 | `ConnectDialog/fieldSchemas.ts`、`ConnectDialog/ModelPreviewList.tsx` |

## 2 判定

| 编号 | 判定 | 依据 |
|---|---|---|
| D1 | 编辑载体统一为 Drawer，与 `McpServerSettings` / `agentMode` 同范式；Modal 只保留两处：选择预设、删除确认 | F1、D5 一致性收敛 |
| D2 | 列表行整行可点进入编辑；行尾固定「编辑 / 删除」两个 icon 按钮，高频操作不再进 Dropdown | F1 |
| D3 | 删除确认文案必须带 Provider 名称 | F1；避免多行同名时误删 |
| D4 | 搜索范围 = 名称 + 端点主机 + 默认模型 + 格式文案；命中 0 渲染专用空态，不复用「无数据」文案 | F2 |
| D5 | 状态矩阵分离：首屏骨架；无数据用 `Empty` + 添加引导；有数据时重载失败用常驻可关闭 `Alert`，列表不清空 | F3 |
| D6 | 保存必须真实异步：`onSubmit` 返回 `Promise<void>`，`await` 完成后才关闭；失败留在 Drawer 内展示后端 message | F4 |
| D7 | 编辑态密钥只读掩码 + 显式「更换密钥」；未更换时提交 `apiKey: ""` 且 `apiKeyChanged: false`，删掉 schema 侧的 `keepIfEmpty` 双写 | F5 |
| D8 | 默认模型 Select 加 `showSearch` + `optionFilterProp="label"`；「获取模型」成功回填选项并展开预览，点预览项回填默认模型 | F6 |
| D9 | 能力徽标只渲染 supported / unknown，`unsupported` 不渲染；模型为 0 时给「获取模型」引导，不给空下拉 | F6 |
| D10 | 有未保存改动时，`Esc` / 取消 / 点遮罩均二次确认；关闭后焦点回还触发元素 | I85 §5.4 同口径 |

## 3 目标形态

```text
列表页
┌──────────────────────────────────────────────────────────────┐
│ ← Provider                              [搜索]     [+ 添加]   │
├──────────────────────────────────────────────────────────────┤
│ (Alert：仅重载失败时出现，可关闭，不遮挡下方列表)                │
│ OpenAI 兼容  2                                               │
│ ┌──────────────────────────────────────────────────────────┐ │
│ │ DeepSeek   [OpenAI]  api.deepseek.com  deepseek-chat  12  │ │
│ │                                    [编辑] [删除]          │ │
│ └──────────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────┘

编辑 Drawer（width 520）
┌─ Provider ───────────────────────────────────┐
│ [OpenAI]   名称 [DeepSeek             ]      │
│            端点 [https://…/v1         ]      │
│            密钥 [sk-****abcd] [更换密钥]      │
│            模型 [deepseek-chat     v] [获取]  │
│            ┌ 模型预览（点击回填）──────────┐  │
│            │ deepseek-chat  vision          │  │
│            └───────────────────────────────┘  │
│ ▸ 高级：Provider ID / 手动填写模型清单         │
│                         [取消]   [保存]（extra）│
└──────────────────────────────────────────────┘
```

## 4 清单

### B1 列表页

- [x] B1-1 行整行可点进入编辑（`Enter` 可触发），行尾固定「编辑 / 删除」icon 按钮并带 `aria-label`；删除不再依赖 Dropdown。验收：仅键盘可完成编辑与删除
- [x] B1-2 行内信息分层：名称（主）/ 格式 Tag / 端点主机（次要）/ 默认模型 / 模型数（右对齐）；密钥只以 Tag 展示「已配置 / 未配置」。验收：列表不出现掩码半截密钥
- [x] B1-3 搜索覆盖名称 + 端点主机 + 默认模型 + 格式文案；命中 0 渲染专用空态并带「清除搜索」。验收：输入 `zzz` 出现空态而非空白页
- [ ] B1-4 状态矩阵：首屏骨架 ≥3 行；无数据用 `Empty` + 添加引导；有数据时重载失败用可关闭 `Alert` 且列表保留。验收：断网后重载，列表不消失、不清空（代码已实现，待手工断网验证）

### B2 编辑 Drawer

- [x] B2-1 新增 `ProviderDrawer`（antd `Drawer`，width 520），保存按钮放 `extra`。验收：壳结构与 `McpServerSettings` / `agentMode` 一致，无第二套布局写法
- [x] B2-2 删除 `ConnectDialog/**` 并把字段迁入 `ProviderDrawer/sections.tsx`；`AddProviderDialog` 保留为「选择预设」Modal。验收：全仓无 `ConnectDialog` 引用（`ProviderManager.tsx` 同步改）
- [ ] B2-3 保存真实异步：`onSubmit: (input) => Promise<void>`，`await` 后关闭；保存中按钮 loading + 字段 disabled + `maskClosable={false}`；失败留在 Drawer 顶部展示后端 message。验收：制造 401 保存失败，Drawer 不关且有原因（代码已实现，待手工 401 验证）
- [ ] B2-4 脏检查与焦点回还：有改动时 `Esc` / 取消 / 遮罩二次确认，关闭后焦点回到原行按钮。验收：`Esc` 两次才关闭，焦点落回原处（代码已实现，待手工验证）

### B3 字段交互

- [x] B3-1 编辑态密钥只读掩码 + 「更换密钥」；未更换时提交 `apiKey: ""` 且 `apiKeyChanged: false`；删除 `keepIfEmpty` 双写。验收：不点更换直接保存，原密钥不变
- [x] B3-2 默认模型 Select 可搜索（`showSearch` + `optionFilterProp="label"`）；「获取模型」成功回填并展开预览，点预览项回填默认模型。验收：12 个模型时可输入过滤
- [x] B3-3 能力徽标只渲染 supported / unknown；模型为 0 时给「获取模型」引导。验收：模型空态有可点引导而非空下拉
- [x] B3-4 新增文案键（`empty_search` / `api_key.configured` / `api_key.change` / `row.models_count` / `drawer.save_failed` / `field.models_empty` 等）同时进 `zh-CN` 与 `en-US`。验收：`npm run check` 的文案阶段通过

## 5 不做

| 编号 | 不做项 | 理由 |
|---|---|---|
| X1 | 不改 `providerStore` 的加载与事件链路（双触发重载、缺单飞） | 属 store / 事件层，另立 quicktask |
| X2 | 不收敛 `providerLookup` 与两套注册表的类型 | 属类型与目录结构，另立 quicktask |
| X3 | 不改聊天侧 `src/chat/selectors/**`（模型选择器搜索等） | 跨目录，避免本文超适用条件 |
| X4 | 不新增后端「测试连接」命令 | 复用 `providerService.previewModels` 即可覆盖 |

## 6 验收

- `npm run check`（格式 / 类型 / 规则 / 吞没 / 文案 / 契约）全绿。
- 手工矩阵按 §4 各条「验收」逐项过一遍；其中 B1-4、B2-3 必须实际制造失败态验证。
- 本轮不新增测试文件：`src/settings/provider/` 无既有测试基建，`npm run test` 仅在改动触及已有测试覆盖模块时执行。