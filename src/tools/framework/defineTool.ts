import { isAfter, subWeeks } from "date-fns";
import { classifyKeywords } from "./categories";
import type { ToolDefinition } from "./types";

export type ToolInput = Omit<ToolDefinition, "category" | "isNew"> & {
  category?: never;
  isNew?: boolean;
};

export function defineTool(tool: ToolInput): ToolDefinition {
  const category = classifyKeywords(tool.keywords);
  const isNew = tool.createdAt
    ? isAfter(tool.createdAt, subWeeks(new Date(), 2))
    : false;
  return { ...tool, category, isNew };
}
