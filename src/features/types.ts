import type { ComponentType } from "react";
import type {
  PageVisibility,
  SettingsPageDefinition,
} from "@/settings/core/types/pageTypes";
import type { ExtensionSettingDefinition } from "@/settings/core/types/extension";
import type { SettingSectionDef } from "@/settings/core/field/fieldRegistry";
import type { SidebarSlot } from "@/settings/core/types/snapshot";
import type { ConfSlot } from "@/settings/core/types/confSlot";
import type { ToolDefinition } from "@/tools/framework/types";
import type { FeatureId } from "@/types/features.contract";

export type { PageVisibility, SidebarSlot };

export interface FeatureRoute {
  path: string;
  load: () => Promise<{ default: ComponentType }>;
  boundary: string;
  order?: number;
  navParent?: string;
  visibility?: PageVisibility;
  keywords?: readonly string[];
}

export interface FeatureSidebarEntry {
  key: string;
  label: string;
  icon: ComponentType;
  slot: SidebarSlot;
  order?: number;
}

export interface FeatureCategory {
  id: string;
  label: string;
  order?: number;
}

export interface FeatureSettings {
  pages?: readonly SettingsPageDefinition[];
  sections?: readonly SettingSectionDef[];
  fields?: readonly ExtensionSettingDefinition[];
}

export interface FeatureIpc {
  namespace: FeatureId;
}

export interface FeatureModule {
  id: string;
  order?: number;
  routes?: readonly FeatureRoute[];
  sidebar?: readonly FeatureSidebarEntry[];
  categories?: readonly FeatureCategory[];
  settings?: FeatureSettings;
  confs?: readonly ConfSlot[];
  tools?: readonly ToolDefinition[];
  ipc?: FeatureIpc;
}

function collectRefProblems(module: FeatureModule): string[] {
  const problems: string[] = [];
  const sidebarKeys = new Set((module.sidebar ?? []).map((entry) => entry.key));
  const categoryIds = new Set(
    (module.categories ?? []).map((category) => category.id),
  );
  const pageIds = new Set(
    (module.settings?.pages ?? []).map((page) => page.id),
  );
  const sectionIds = new Set(
    (module.settings?.sections ?? []).map((section) => section.id),
  );
  const confGroups = new Set((module.confs ?? []).map((slot) => slot.group));

  const requireRef = (
    owner: string,
    field: string,
    ref: string | undefined,
    known: ReadonlySet<string>,
  ): void => {
    if (ref === undefined) return;
    if (!known.has(ref)) {
      problems.push(`${owner} 的 ${field} 指向未声明项 "${ref}"`);
    }
  };

  (module.routes ?? []).forEach((route) => {
    requireRef(
      `route "${route.path}"`,
      "navParent",
      route.navParent,
      sidebarKeys,
    );
  });

  (module.settings?.pages ?? []).forEach((page) => {
    requireRef(`page "${page.id}"`, "categoryId", page.categoryId, categoryIds);
    requireRef(`page "${page.id}"`, "navParent", page.navParent, sidebarKeys);
  });

  (module.settings?.sections ?? []).forEach((section) => {
    requireRef(`section "${section.id}"`, "pageId", section.pageId, pageIds);
  });

  (module.settings?.fields ?? []).forEach((field) => {
    requireRef(`setting "${field.key}"`, "group", field.group, confGroups);
    requireRef(`setting "${field.key}"`, "section", field.section, sectionIds);
  });

  (module.confs ?? []).forEach((slot) => {
    requireRef(`conf group "${slot.group}"`, "pageId", slot.pageId, pageIds);
  });

  const referencedSidebarKeys = new Set<string>();
  for (const route of module.routes ?? []) {
    if (route.navParent) referencedSidebarKeys.add(route.navParent);
  }
  for (const page of module.settings?.pages ?? []) {
    if (page.navParent) referencedSidebarKeys.add(page.navParent);
  }
  for (const key of sidebarKeys) {
    if (!referencedSidebarKeys.has(key)) {
      problems.push(
        `sidebar key "${key}" 未被任何 route 或 page 的 navParent 引用`,
      );
    }
  }

  return problems;
}

export function defineFeatureModule(module: FeatureModule): FeatureModule {
  const problems = collectRefProblems(module);
  if (problems.length > 0) {
    throw new Error(
      `特性模块 "${module.id}" 的跨槽位引用不自洽：\n${problems.join("\n")}`,
    );
  }
  return module;
}
