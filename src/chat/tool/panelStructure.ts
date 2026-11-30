import type { ToolDescriptorDto } from "../../types/protocol.contract";
import { isCompanionTool, isMetaTool } from "../core/toolConfig";

/** 面板条目的三种语义（I58 §3.6 / §10 G20）。 */
export type ToolRowKind = "companion" | "meta" | "tool";

/** 面板条目：伴随项带基工具 id，其余两种没有额外数据。 */
export type ToolRow =
  | { readonly kind: "companion"; readonly baseId: string }
  | { readonly kind: "meta" }
  | { readonly kind: "tool" };

/**
 * 判定面板条目的语义类别。
 *
 * 判定下沉为纯函数后，渲染层只按 `kind` 做映射（伴随项无勾选框、元工具带「申请入口」
 * 标签、普通工具是勾选项），面板结构的测试断言函数输出而不是 JSX 文本切片。
 */
export function toolRowOf(tool: ToolDescriptorDto): ToolRow {
  const companionOf = tool.companionOf;
  if (isCompanionTool(tool) && companionOf !== null) {
    return { kind: "companion", baseId: companionOf };
  }
  if (isMetaTool(tool)) return { kind: "meta" };
  return { kind: "tool" };
}

/** 条目语义类别，供断言与日志使用。 */
export const toolRowKind = (tool: ToolDescriptorDto): ToolRowKind =>
  toolRowOf(tool).kind;
