import type { ToolCategoryGroup, ToolDefinition } from "./types";
import { TOOL_CATEGORIES } from "./categories";

interface ToolMetaModule {
  default: ToolDefinition;
}

const coreMetaModules = import.meta.glob<ToolMetaModule>("../*/meta.ts", {
  eager: true,
});

function byOrder(a: ToolDefinition, b: ToolDefinition): number {
  const orderA = a.order ?? Number.MAX_SAFE_INTEGER;
  const orderB = b.order ?? Number.MAX_SAFE_INTEGER;
  if (orderA !== orderB) return orderA - orderB;
  return a.id.localeCompare(b.id);
}

function indexById(
  list: readonly ToolDefinition[],
): Record<string, ToolDefinition> {
  const map: Record<string, ToolDefinition> = {};
  for (const tool of list) map[tool.id] = tool;
  return map;
}

function groupByCategory(list: readonly ToolDefinition[]): ToolCategoryGroup[] {
  return TOOL_CATEGORIES.map((meta) => ({
    category: meta.key,
    meta,
    tools: list.filter((tool) => tool.category === meta.key),
  })).filter((group) => group.tools.length > 0);
}

const coreTools: readonly ToolDefinition[] = Object.values(coreMetaModules)
  .map((module) => module.default)
  .sort(byOrder);

let allTools: readonly ToolDefinition[] = coreTools;
let allToolsMap: Record<string, ToolDefinition> = indexById(coreTools);
let allToolsByCategory: ToolCategoryGroup[] = groupByCategory(coreTools);

/**
 * 特性工具由 `loadFeatures()` 收集后回填；关闭态下永不调用，核心 glob 根
 * 因此不含任何特性目录（G5 / G10）。
 */
export function setFeatureTools(featureTools: readonly ToolDefinition[]): void {
  allTools = [...coreTools, ...featureTools].sort(byOrder);
  allToolsMap = indexById(allTools);
  allToolsByCategory = groupByCategory(allTools);
}

export function getTools(): readonly ToolDefinition[] {
  return allTools;
}

export function getToolsMap(): Record<string, ToolDefinition> {
  return allToolsMap;
}

export function getToolsByCategory(): ToolCategoryGroup[] {
  return allToolsByCategory;
}
