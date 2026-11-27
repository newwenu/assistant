import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import zhCN from "@/i18n/locales/zh-CN.json";
import enUS from "@/i18n/locales/en-US.json";
import i18n from "@/i18n";
import {
  actionText,
  availabilityText,
  cleanupErrorCodeText,
  eligibilityText,
  entryNameText,
  groupNameText,
  inventoryClassText,
  layerText,
  policyChips,
  policySourceText,
  reasonText,
} from "../lexicon";
import { makePolicy } from "./fixtures";

const ENTRY_KEYS = [
  "attachments",
  "attachments/derived",
  "tool-results",
  "tool-index",
  "tool-scratch",
  "mascot-assets",
  "assistant.db",
  "logs",
  "crashes",
  "EBWebView",
  "config.json",
  "orb-config.json",
  "mascot-config.json",
] as const;

const ENTRY_NAME_PATHS = [
  "attachments",
  "attachments_derived",
  "tool_results",
  "tool_index",
  "tool_scratch",
  "mascot_assets",
  "assistant_db",
  "security_security_db",
  "security_backups",
  "security_vault",
  "security_recovery",
  "logs",
  "crashes",
  "EBWebView",
  "config_json",
  "orb_config_json",
  "mascot_config_json",
] as const;

function localeHas(locale: unknown, key: string): boolean {
  let node: unknown = locale;
  for (const segment of key.split(".")) {
    if (typeof node !== "object" || node === null) return false;
    node = (node as Record<string, unknown>)[segment];
  }
  return typeof node === "string" && node.length > 0;
}

function localeString(locale: unknown, key: string): string {
  let node: unknown = locale;
  for (const segment of key.split(".")) {
    if (typeof node !== "object" || node === null) {
      throw new Error(`缺少文案键 ${key}`);
    }
    node = (node as Record<string, unknown>)[segment];
  }
  if (typeof node !== "string") throw new Error(`缺少文案键 ${key}`);
  return node;
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe("存储词表", () => {
  it("12 个核心条目 key 全部有本地化名称", () => {
    for (const key of ENTRY_KEYS) {
      const name = entryNameText(key);
      expect(name.length).toBeGreaterThan(0);
      expect(name).not.toBe(key);
    }
  });

  it("条目名称键在 zh-CN 与 en-US 都存在", () => {
    const missing: string[] = [];
    for (const name of ENTRY_NAME_PATHS) {
      const path = `settings.storage.entries.names.${name}`;
      if (!localeHas(zhCN, path)) missing.push(`zh-CN:${path}`);
      if (!localeHas(enUS, path)) missing.push(`en-US:${path}`);
    }
    expect(missing).toEqual([]);
  });

  it("分组名命中覆盖表时本地化，未命中静默回退原文", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    expect(groupNameText("security")).not.toBe("security");
    expect(groupNameText("future-group")).toBe("future-group");
    expect(warn).not.toHaveBeenCalled();
  });

  it("未知条目 key 静默回退原文", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    expect(entryNameText("future-root")).toBe("future-root");
    expect(warn).not.toHaveBeenCalled();
  });

  it("未知枚举值回退原文，不显示空白也不猜文案", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    expect(availabilityText("futureValue")).toBe("futureValue");
    expect(eligibilityText("futureValue")).toBe("futureValue");
    expect(reasonText("futureValue")).toBe("futureValue");
    expect(actionText("futureValue")).toBe("futureValue");
    expect(policySourceText("futureValue")).toBe("futureValue");
    expect(inventoryClassText("futureValue")).toBe("futureValue");
    expect(layerText("futureValue")).toBe("futureValue");
    expect(cleanupErrorCodeText("futureValue")).toBe("futureValue");
    expect(warn).toHaveBeenCalledTimes(8);
  });

  it("原型键不误命中词表", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    for (const prototypeKey of ["constructor", "toString", "__proto__"]) {
      expect(entryNameText(prototypeKey)).toBe(prototypeKey);
      expect(availabilityText(prototypeKey)).toBe(prototypeKey);
      expect(reasonText(prototypeKey)).toBe(prototypeKey);
      expect(cleanupErrorCodeText(prototypeKey)).toBe(prototypeKey);
    }
    expect(warn).toHaveBeenCalled();
  });

  it("已知值返回文案而不是键名或原串", () => {
    expect(availabilityText("available")).not.toBe("available");
    expect(eligibilityText("eligible")).not.toBe("eligible");
    expect(reasonText("orphan")).not.toBe("orphan");
    expect(actionText("deleteOrphans")).not.toBe("deleteOrphans");
    expect(policySourceText("config")).not.toBe("config");
    expect(inventoryClassText("unregistered")).not.toBe("unregistered");
    expect(layerText("local")).not.toBe("local");
    expect(cleanupErrorCodeText("io")).not.toBe("io");
  });

  it("策略 chip 顺序为来源在前、自动执行在末，保留天数 0 表示禁用", () => {
    expect(policyChips(makePolicy(), false)).toHaveLength(1);
    expect(policyChips(makePolicy({ retentionDays: 0 }), false).length).toBe(2);
    expect(policyChips(makePolicy({ retentionDays: 30 }), false).length).toBe(
      2,
    );
    expect(
      policyChips(
        makePolicy({ retentionDays: 30, keepCount: 5, maxBytes: 1024 }),
        false,
      ).length,
    ).toBe(4);
    expect(policyChips(makePolicy({ retentionDays: 30 }), true).length).toBe(3);
    expect(policyChips(makePolicy({ retentionDays: 0 }), false)[1]).not.toBe(
      policyChips(makePolicy({ retentionDays: 30 }), false)[1],
    );
  });

  it("同一语义只有一个文案键：规则来源与资格结论不撞词", () => {
    const ownerSource = "settings.storage.entries.policy.source.owner";
    const ownerManaged = "settings.storage.entries.eligibility.ownerManaged";
    const autoManaged = "settings.storage.entries.eligibility.auto_managed";

    for (const locale of [zhCN, enUS]) {
      expect(localeString(locale, ownerSource)).not.toBe(
        localeString(locale, ownerManaged),
      );
      expect(localeHas(locale, autoManaged)).toBe(false);
    }
  });

  it("自动生效文案是状态词，不与规则来源或资格结论同值", () => {
    const autoActive = localeString(
      zhCN,
      "settings.storage.entries.policy.auto_active",
    );
    expect(autoActive).not.toBe(
      localeString(zhCN, "settings.storage.entries.eligibility.ownerManaged"),
    );
    expect(autoActive).not.toBe(
      localeString(zhCN, "settings.storage.entries.policy.source.owner"),
    );
    expect(autoActive).toContain("开启");
  });

  it("保留期限为 0 的 chip 表达「不设期限」，不与自动生效撞词", () => {
    const retentionDisabled =
      "settings.storage.entries.policy.retention_disabled";
    const autoActive = "settings.storage.entries.policy.auto_active";
    for (const locale of [zhCN, enUS]) {
      expect(localeString(locale, retentionDisabled)).not.toBe(
        localeString(locale, autoActive),
      );
    }
    expect(localeString(zhCN, retentionDisabled)).not.toContain("关闭");
  });

  it("动作「无清理动作」不与资格结论「不可清理」撞词", () => {
    const actionNone = "settings.storage.entries.action.none";
    const notEligible = "settings.storage.entries.eligibility.notEligible";
    for (const locale of [zhCN, enUS]) {
      expect(localeString(locale, actionNone)).not.toBe(
        localeString(locale, notEligible),
      );
    }
  });

  it("规则关闭在「不可清理原因」与「失败原因」两处同值", () => {
    expect(
      localeString(zhCN, "settings.storage.entries.reason.policyDisabled"),
    ).toBe(
      localeString(zhCN, "settings.storage.cleanup.error_code.policyDisabled"),
    );
    expect(
      localeString(enUS, "settings.storage.entries.reason.policyDisabled"),
    ).toBe(
      localeString(enUS, "settings.storage.cleanup.error_code.policyDisabled"),
    );
  });

  it("区块提示用「点击【管理】」指称按钮，且无重复的孤儿附件提示键", () => {
    for (const locale of [zhCN, enUS]) {
      expect(
        localeHas(locale, "settings.storage.entries.attachment_orphans"),
      ).toBe(false);
    }
    expect(localeString(zhCN, "settings.storage.entries.hint")).toContain(
      "点击【管理】",
    );
  });
});

describe("存储条目统计文案", () => {
  // `translateKey` 读的是全局 i18n 当前语言（由浏览器语言探测决定），
  // 单测里必须钉死，否则跑在 en-US 环境的 CI 上会拿到英文文案。
  let previousLanguage: string | undefined;
  beforeEach(async () => {
    previousLanguage = i18n.language;
    await i18n.changeLanguage("zh-CN");
  });
  afterEach(async () => {
    await i18n.changeLanguage(previousLanguage ?? "zh-CN");
  });

  it("noReportYet 表达「统计中」，与 staleReport「已过期」区分", () => {
    expect(
      localeHas(zhCN, "settings.storage.entries.availability.noReportYet"),
    ).toBe(true);
    expect(
      localeHas(enUS, "settings.storage.entries.availability.noReportYet"),
    ).toBe(true);

    expect(availabilityText("noReportYet")).toContain("统计中");
    expect(availabilityText("staleReport")).toContain("过期");
    expect(availabilityText("noReportYet")).not.toBe(
      availabilityText("staleReport"),
    );
  });

  it("sampledAt 与 observedAt 用不同措辞，避免两个时间口径混淆", () => {
    const sampled = localeString(zhCN, "settings.storage.toolbar.sampled_at");
    const observed = localeString(
      zhCN,
      "settings.storage.entries.facts.observed_at",
    );
    expect(sampled).toContain("快照于");
    expect(observed).toContain("统计");
    expect(sampled).not.toBe(observed);

    expect(localeString(enUS, "settings.storage.toolbar.sampled_at")).toContain(
      "Snapshot",
    );
    expect(
      localeString(enUS, "settings.storage.entries.facts.observed_at"),
    ).toContain("Measured");
  });
});
