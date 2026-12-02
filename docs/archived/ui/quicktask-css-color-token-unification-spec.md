# CSS 颜色与变量统一

- 状态：已完成
- 日期：2026-12-01
- 范围：`src/**/*.css`、`src/**/*.ts`、`src/**/*.tsx`（含内联 style 与模板字符串）

## 1 判定

1. `var()` 只允许两种来源：本仓 CSS 声明的自定义属性，或以 `--ant-` 开头的 antd 运行时注入属性。
2. `var()` 一律不写回退值。回退会把「变量名写错」变成「静默取默认值」，这正是本次要消除的失效模式。
3. 缺失的语义优先映射到已声明 token；无对应 token 时在 `src/assets/styles/global.css` 的 `:root` 新增声明，取值沿用原回退值，保持视觉不变。

## 2 新增声明

| token | 浅色 | 深色 |
|---|---|---|
| `--color-bg-subtle` | `rgba(0, 0, 0, 0.02)` | `rgba(255, 255, 255, 0.04)` |
| `--color-primary-rgb` | `22, 119, 255` | `22, 104, 220` |
| `--color-error-rgb` | `255, 77, 79` | 继承浅色 |
| `--radius-sm` | `4px` | 继承浅色 |
| `--radius-md` | `8px` | 继承浅色 |
| `--orb-cursor-idle` / `--orb-cursor-active` / `--orb-cursor-menu` | `grab` / `grabbing` / `default` | 继承浅色 |
| `--orb-origin-x` / `--orb-origin-y` | `0%` | 继承浅色 |
| `--msg-avatar-size` | `20px` | 继承浅色 |
| `--message-bubble-max-width` | `min(294.84px, 82%)` | 继承浅色 |
| `--message-bubble-max-width-compact` | `92%` | 继承浅色 |

`--orb-cursor-*` 的取值同时是 `src/orb/orbCursor.ts` 覆盖前的默认值；`--orb-origin-*` 原先只在 `.orb-expand-*` 规则里按方向赋值，`0%` 是面板默认朝向的等价默认值。两者声明到 `:root` 后，CSS 侧不再需要回退。

## 3 死变量改名

| 原（未声明） | 改为（已声明） |
|---|---|
| `--color-bg-container` | `--color-bg-subtle` |
| `--color-bg-secondary` | `--color-bg-hover` |
| `--color-bg-warning-subtle` | `--color-warning-bg` |
| `--color-border-warning` | `--color-warning-border` |
| `--color-text-warning` | `--color-warning` |
| `--color-border-primary` | `--color-primary-hover` |
| `--color-text-primary` | `--color-primary`（CSS 里是 hover 文字色）；`--color-text`（`AppSidebar` 标题文字色） |
| `--text-tertiary` | `--color-text-tertiary` |
| `--color-fill-tertiary` | `--ant-color-fill-tertiary` |
| `--color-fill-quaternary` | `--ant-color-fill-quaternary` |

`--color-fill-*` 本就取自 antd 的填充色阶，只是漏了 `--ant-` 前缀，按 antd 运行时属性改名而不是再造本仓 token。

## 4 接受的视觉变化

原回退值与声明值不一致、或原本是裸引用（当前渲染为初始值）的三类，改名后按声明值渲染：

1. `src/chat/tool/ApprovalCard.module.css` 两处代码块底色：透明 → `--color-bg-subtle`。
2. `src/chat/message/ImageThumbnail.module.css` 重试按钮 hover 底色：透明 → `--color-bg-hover`。
3. `src/chat/blocks/RetryBanner.module.css` 的次级文字与次级边框：`#8c8c8c` / `#d9d9d9` → `--color-text-secondary` / `--color-border-secondary` 的声明值（浅色 `#666` / `#f0f0f0`，深色 `#a0a0a0` / `#262626`）。
4. `src/features/serial_debug/tool/ReceivePane.tsx` 日志面板底色：透明 → `--color-bg-subtle`。
5. `src/tools/ui/ToolBox.tsx` 最近工具胶囊底色：透明 → `--ant-color-fill-quaternary`，hover 为 `--ant-color-fill-tertiary`。

## 5 门禁

`scripts/check-css-vars.mjs` 用 postcss 解析全仓 `src/**/*.css`，逐条断言 §1 的两条判定；`.ts`/`.tsx` 用文本扫描同一口径（行号按文件内偏移换算）。违规打印 `文件:行 var(--x) 问题` 并退出 1；解析到的 CSS 文件数或声明数为 0 时同样退出 1（非空自检）。

## 6 清单

- [x] `src/assets/styles/global.css` 新增 §2 声明
- [x] 按 §3 改名死变量
- [x] 删除全仓 `var()` 回退值
- [x] `src/chat/message/MessageBubble.module.css` 紧凑态改用 `--message-bubble-max-width-compact`
- [x] 新增 `scripts/check-css-vars.mjs`
- [x] `package.json` 增加 `css:vars` 脚本
- [x] `scripts/check.mjs` 的 `style` 步纳入 `css:vars`
- [x] `.github/workflows/ci.yml` 前端 job 增加 `css:vars` 步骤
- [x] 反向验证：探针文件报 2 条、放过 2 条
- [x] `npm run check` 通过