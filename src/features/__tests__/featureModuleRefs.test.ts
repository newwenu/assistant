import { describe, expect, it } from "vitest";
import { SettingOutlined } from "@ant-design/icons";
import { defineFeatureModule } from "@/features/types";
import type { FeatureModule } from "@/features/types";

const FULL_SLOT_MODULE: FeatureModule = {
  id: "full-slot",
  ipc: { namespace: "vault" },
  routes: [
    {
      path: "/full-slot",
      load: () => Promise.resolve({ default: () => null }),
      boundary: "full-slot",
      navParent: "full-slot-nav",
    },
  ],
  sidebar: [
    {
      key: "full-slot-nav",
      label: "full-slot",
      icon: SettingOutlined,
      slot: "after-tools",
    },
  ],
  categories: [{ id: "full-slot-category", label: "full-slot", order: 1 }],
  settings: {
    pages: [
      {
        id: "full-slot",
        categoryId: "full-slot-category",
        navParent: "full-slot-nav",
        label: "full-slot",
        keywords: [],
        icon: SettingOutlined,
        order: 1,
        load: () => Promise.resolve({ default: () => null }),
      },
    ],
    sections: [
      { id: "full-slot-section", pageId: "full-slot", title: "full-slot" },
    ],
    fields: [
      {
        key: "fullSlotFlag",
        group: "orb",
        section: "full-slot-section",
        type: "boolean",
        default: false,
        label: "full-slot",
      },
    ],
  },
  confs: [{ group: "orb", invoke: "get_orb_conf", pageId: "full-slot" }],
};

describe("defineFeatureModule 构造期校验", () => {
  it("跨槽位引用指向未声明项时构造即抛错，并逐条列出", () => {
    const broken: FeatureModule = {
      id: "broken",
      ipc: { namespace: "vault" },
      routes: [
        {
          path: "/broken",
          load: () => Promise.resolve({ default: () => null }),
          boundary: "broken",
          navParent: "broken-sidebar",
        },
      ],
      sidebar: [
        {
          key: "broken-sidebar",
          label: "broken",
          icon: SettingOutlined,
          slot: "after-tools",
        },
      ],
      categories: [{ id: "broken-category", label: "broken" }],
      settings: {
        pages: [
          {
            id: "broken",
            categoryId: "ghost-category",
            navParent: "ghost-sidebar",
            label: "broken",
            keywords: [],
            icon: SettingOutlined,
            order: 1,
            load: () => Promise.resolve({ default: () => null }),
          },
        ],
        sections: [
          { id: "broken-section", pageId: "ghost-page", title: "broken" },
        ],
        fields: [
          {
            key: "brokenFlag",
            group: "app",
            section: "ghost-section",
            type: "boolean",
            default: false,
            label: "broken",
          },
        ],
      },
      confs: [{ group: "orb", invoke: "get_orb_conf", pageId: "ghost" }],
    };

    expect(() => defineFeatureModule(broken)).toThrow(
      [
        '特性模块 "broken" 的跨槽位引用不自洽：',
        'page "broken" 的 categoryId 指向未声明项 "ghost-category"',
        'page "broken" 的 navParent 指向未声明项 "ghost-sidebar"',
        'section "broken-section" 的 pageId 指向未声明项 "ghost-page"',
        'setting "brokenFlag" 的 group 指向未声明项 "app"',
        'setting "brokenFlag" 的 section 指向未声明项 "ghost-section"',
        'conf group "orb" 的 pageId 指向未声明项 "ghost"',
      ].join("\n"),
    );
  });

  it("sidebar 键未被任何 route 或 page 引用时构造即抛错", () => {
    const orphan: FeatureModule = {
      id: "orphan",
      routes: [
        {
          path: "/orphan",
          load: () => Promise.resolve({ default: () => null }),
          boundary: "orphan",
        },
      ],
      sidebar: [
        {
          key: "orphan-sidebar",
          label: "orphan",
          icon: SettingOutlined,
          slot: "after-tools",
        },
      ],
    };

    expect(() => defineFeatureModule(orphan)).toThrow(
      'sidebar key "orphan-sidebar" 未被任何 route 或 page 的 navParent 引用',
    );
  });

  it("八类槽位齐备且自洽的模块原样返回", () => {
    const module = defineFeatureModule(FULL_SLOT_MODULE);

    expect(module).toBe(FULL_SLOT_MODULE);
    expect(module.routes).toHaveLength(1);
    expect(module.sidebar).toHaveLength(1);
    expect(module.categories).toHaveLength(1);
    expect(module.settings?.pages).toHaveLength(1);
    expect(module.settings?.sections).toHaveLength(1);
    expect(module.settings?.fields).toHaveLength(1);
    expect(module.confs).toHaveLength(1);
    expect(module.ipc?.namespace).toBe("vault");
  });
});
