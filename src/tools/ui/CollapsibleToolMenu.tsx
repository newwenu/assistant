import { useMemo } from "react";
import { HeartFilled, AppstoreOutlined } from "@ant-design/icons";
import type { MenuProps } from "antd";
import { translateKey } from "@/i18n";
import { useToolStore } from "@/stores/toolStore";
import { CATEGORY_MAP } from "../framework/categories";
import type { ToolDefinition } from "../framework/types";

type MenuItem = NonNullable<MenuProps["items"]>[number];

const FAVORITE_MENU_KEY_PREFIX = "favorite:";

export function favoriteMenuKey(toolId: string): string {
  return `${FAVORITE_MENU_KEY_PREFIX}/tools/${toolId}`;
}

export function resolveMenuKey(key: string): string {
  return key.startsWith(FAVORITE_MENU_KEY_PREFIX)
    ? key.slice(FAVORITE_MENU_KEY_PREFIX.length)
    : key;
}

export function useToolMenuItems(onToolboxTitleClick?: () => void): MenuItem[] {
  const favoriteToolIds = useToolStore((s) => s.favoriteToolIds);
  const allToolsByCategory = useToolStore((s) => s.toolsByCategory);
  const toolList = useToolStore((s) => s.tools);

  return useMemo(() => {
    const children: MenuItem[] = [];
    const toolMap = new Map(toolList.map((tool) => [tool.id, tool]));

    const favoriteTools = favoriteToolIds
      .map((id) => toolMap.get(id))
      .filter((t): t is ToolDefinition => Boolean(t));

    if (favoriteTools.length > 0) {
      children.push({
        key: "tool-favorites",
        icon: <HeartFilled style={{ color: "var(--color-error)" }} />,
        label: translateKey("tools.favorites"),
        children: favoriteTools.map((t) => ({
          key: favoriteMenuKey(t.id),
          label: translateKey(t.name),
        })),
      });
    }

    for (const group of allToolsByCategory) {
      const CategoryIcon = CATEGORY_MAP[group.category]?.icon;
      children.push({
        key: `tool-cat-${group.category}`,
        icon: CategoryIcon ? <CategoryIcon /> : undefined,
        label: translateKey(group.meta.label),
        children: group.tools.map((t) => ({
          key: `/tools/${t.id}`,
          label: translateKey(t.name),
        })),
      });
    }

    return [
      {
        key: "toolbox",
        icon: <AppstoreOutlined />,
        label: translateKey("tools.toolbox"),
        onTitleClick: onToolboxTitleClick
          ? () => onToolboxTitleClick()
          : undefined,
        children,
      },
    ];
  }, [favoriteToolIds, allToolsByCategory, toolList, onToolboxTitleClick]);
}
