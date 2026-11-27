import { afterEach, describe, expect, it, vi } from "vitest";
import { formatBytes } from "@/utils/formatBytes";
import { translateKey } from "@/i18n";
import { entryDetailView, entryManageView, entryRowView } from "../entryView";
import { timeText } from "../format";
import { availabilityText, reasonText } from "../lexicon";
import { makeEntry, makePolicy, makeReclaim } from "./fixtures";

vi.mock("@/utils/formatBytes", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/utils/formatBytes")>();
  return { formatBytes: vi.fn(actual.formatBytes) };
});

afterEach(() => {
  vi.mocked(formatBytes).mockClear();
});

describe("条目行视图模型", () => {
  it("bytes 为 null 显示占位符且不调用 formatBytes", () => {
    const view = entryRowView(
      makeEntry({ bytes: null, count: null, availability: "unreadable" }),
    );
    expect(view.sizeText).toBe("—");
    expect(view.countText).toBeNull();
    expect(formatBytes).not.toHaveBeenCalled();
  });

  it("目录不存在且计 0 时显示 0 B，不显示未知", () => {
    const view = entryRowView(
      makeEntry({ bytes: 0, count: 0, availability: "missing" }),
    );
    expect(view.sizeText).toBe("0 B");
    expect(view.countText).toBeNull();
  });

  it("条数为 null 时不产生次行", () => {
    const view = entryRowView(makeEntry({ count: null }));
    expect(view.sizeText).toBe("1.0 KB");
    expect(view.countText).toBeNull();
  });

  it("条数非 null 时次行为「N 项」", () => {
    const view = entryRowView(makeEntry({ count: 3 }));
    expect(view.countText).not.toBeNull();
    expect(view.countText ?? "").toContain("3");
  });

  it("清理按钮：不可清理时禁用且带原因文案", () => {
    const cases = [
      { eligibility: "notEligible", reason: "orphan" },
      { eligibility: "locked", reason: "locked" },
    ] as const;

    for (const item of cases) {
      const view = entryManageView(
        makeEntry({
          reclaim: makeReclaim({
            action: "deleteOrphans",
            eligibility: item.eligibility,
            reason: item.reason,
          }),
        }),
      );
      expect(view.cleanup.kind).toBe("button");
      if (view.cleanup.kind !== "button") throw new Error("unreachable");
      expect(view.cleanup.disabled).toBe(true);
      expect(view.cleanup.reason).toBe(reasonText(item.reason));
    }

    const notImplemented = entryManageView(
      makeEntry({
        reclaim: makeReclaim({
          action: "sweepExpired",
          eligibility: "notImplemented",
          reason: "noReclaimApi",
          note: "暂未提供清理入口",
        }),
      }),
    );
    expect(notImplemented.cleanup.kind).toBe("button");
    if (notImplemented.cleanup.kind !== "button")
      throw new Error("unreachable");
    expect(notImplemented.cleanup.disabled).toBe(true);
    expect(notImplemented.cleanup.reason).toBe("暂未提供清理入口");
    expect(notImplemented.detail.note).toBeNull();
  });

  it("note 未被按钮占用时仍在详情「补充说明」展示", () => {
    const view = entryManageView(
      makeEntry({
        reclaim: makeReclaim({
          action: "deleteOrphans",
          eligibility: "eligible",
          note: "部分文件正在写入",
        }),
      }),
    );
    expect(view.cleanup.kind).toBe("button");
    expect(view.detail.note).toBe("部分文件正在写入");
  });

  it("ownerManaged 无清理按钮，改为原因说明一行", () => {
    const view = entryManageView(
      makeEntry({
        reclaim: makeReclaim({
          action: "rotate",
          eligibility: "ownerManaged",
          reason: "externalOwner",
        }),
      }),
    );
    expect(view.cleanup.kind).toBe("none");
    expect(view.cleanupHint).not.toBeNull();
    expect(view.cleanupHint ?? "").toContain(
      translateKey("settings.storage.entries.eligibility.ownerManaged"),
    );
  });

  it("canOpenDir 由弹窗视图原样透传，组件层不再读原始 DTO", () => {
    expect(entryManageView(makeEntry({ canOpenDir: true })).canOpenDir).toBe(
      true,
    );
    expect(entryManageView(makeEntry({ canOpenDir: false })).canOpenDir).toBe(
      false,
    );
  });

  it("action 为 none 时既无清理按钮也无原因说明", () => {
    const view = entryManageView(
      makeEntry({
        reclaim: makeReclaim({ action: "none", eligibility: "notEligible" }),
      }),
    );
    expect(view.cleanup.kind).toBe("none");
    expect(view.cleanupHint).toBeNull();
  });

  it("eligible 但 action 为 none 时降级为无入口并告警", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const view = entryManageView(
      makeEntry({
        reclaim: makeReclaim({ action: "none", eligibility: "eligible" }),
      }),
    );
    expect(view.cleanup.kind).toBe("none");
    expect(warn).toHaveBeenCalledTimes(1);
    warn.mockRestore();
  });

  it("strongConfirm 只标记强确认，不影响可点性", () => {
    const view = entryManageView(
      makeEntry({
        reclaim: makeReclaim({
          action: "deleteOrphans",
          eligibility: "eligible",
          confirmation: "strongConfirm",
        }),
      }),
    );
    expect(view.cleanup.kind).toBe("button");
    if (view.cleanup.kind !== "button") throw new Error("unreachable");
    expect(view.cleanup.disabled).toBe(false);
    expect(view.cleanup.strongConfirm).toBe(true);
  });

  it("可用性只在异常时出现角标，missing 与 available 不加角标", () => {
    expect(
      entryRowView(makeEntry({ availability: "available" })).availabilityBadge,
    ).toBeNull();
    expect(
      entryRowView(makeEntry({ availability: "missing" })).availabilityBadge,
    ).toBeNull();

    const locked = entryRowView(makeEntry({ availability: "locked" }));
    expect(locked.availabilityBadge?.tone).toBe("warning");
    expect(locked.availabilityBadge?.reason).toBe(availabilityText("locked"));

    const unreadable = entryRowView(makeEntry({ availability: "unreadable" }));
    expect(unreadable.availabilityBadge?.tone).toBe("error");

    const notImplemented = entryRowView(
      makeEntry({ availability: "notImplemented" }),
    );
    expect(notImplemented.availabilityBadge?.tone).toBe("neutral");
  });

  it("统计中与过期报告都有角标且文案互不相同", () => {
    const measuring = entryRowView(
      makeEntry({ availability: "noReportYet", bytes: null, count: null }),
    );
    expect(measuring.availabilityBadge?.tone).toBe("neutral");
    expect(measuring.availabilityBadge?.reason).toBe(
      availabilityText("noReportYet"),
    );

    const stale = entryRowView(makeEntry({ availability: "staleReport" }));
    expect(stale.availabilityBadge?.tone).toBe("warning");
    expect(stale.availabilityBadge?.reason).toBe(
      availabilityText("staleReport"),
    );
    expect(availabilityText("noReportYet")).not.toBe(
      availabilityText("staleReport"),
    );
  });

  it("策略 chip 不因保留策略禁用而误显示天数", () => {
    const view = entryRowView(
      makeEntry({
        reclaim: makeReclaim({
          policy: makePolicy({ source: "config", retentionDays: 0 }),
        }),
      }),
    );
    expect(view.policyChips.length).toBe(2);
    expect(view.policyChips[1]).not.toContain("0");
  });
});

describe("条目详情视图模型", () => {
  it("详情首项为 key 原文，且按观测时刻存在与否增删一行", () => {
    const observed = entryDetailView(makeEntry({ key: "tool-results" }));
    expect(observed.items).toHaveLength(7);
    expect(observed.items[0].value).toBe("tool-results");
    expect(observed.items[0].mono).toBe(true);

    const pending = entryDetailView(
      makeEntry({ key: "tool-results", observedAt: null }),
    );
    expect(pending.items).toHaveLength(6);
  });

  it("observedAt 非空时统计时刻行与 sampledAt 口径分开表述", () => {
    const detail = entryDetailView(makeEntry({ observedAt: 100 }));
    const label = translateKey("settings.storage.entries.facts.observed_at");
    const row = detail.items.find((item) => item.label === label);
    expect(row?.value).toBe(timeText(100));
  });

  it("详情每一行都带标签，标签与值分离", () => {
    const detail = entryDetailView(makeEntry());
    for (const item of detail.items) expect(item.label).toBeTruthy();
    const ownerLabel = translateKey("settings.storage.entries.facts.owner");
    const ownerRow = detail.items.find((item) => item.label === ownerLabel);
    expect(ownerRow?.value).toBe("AttachmentStore");
  });

  it("时间与可清理为空时显示占位符", () => {
    const detail = entryDetailView(
      makeEntry({ oldestAt: null, newestAt: null, observedAt: null }),
    );
    expect(detail.items[3].value).toBe("—");
    expect(detail.items[4].value).toBe("—");
  });

  it("口径标记只在真值时出现", () => {
    expect(entryDetailView(makeEntry()).chips).toEqual([]);
    expect(
      entryDetailView(
        makeEntry({ includesDerived: true, countsSelfLogs: true }),
      ).chips,
    ).toHaveLength(2);
  });

  it("诊断原文原样透传，不做翻译", () => {
    const detail = entryDetailView(
      makeEntry({ reclaim: makeReclaim({ note: "owner offline" }) }),
    );
    expect(detail.note).toBe("owner offline");
  });

  it("failClosed 不参与详情与策略 chip", () => {
    const detail = entryDetailView(
      makeEntry({
        reclaim: makeReclaim({ policy: makePolicy({ failClosed: true }) }),
      }),
    );
    expect(detail.chips).toEqual([]);
    const texts = detail.items.map((item) => item.value);
    expect(texts.join("")).not.toContain("failClosed");
  });
});
