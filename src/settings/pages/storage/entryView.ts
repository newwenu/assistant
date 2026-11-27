import { translateKey } from "@/i18n";
import type { StorageEntryDto } from "@/types/protocol.contract";
import { createLogger } from "@/services/system/logger";
import { bytesOrDash, countText, timeText, type TagTone } from "./format";
import {
  availabilityText,
  eligibilityText,
  entryNameText,
  layerText,
  policyChips,
  reasonText,
} from "./lexicon";

export type { TagTone } from "./format";

const storageLog = createLogger("storage");

export type CleanupActionView =
  | {
      kind: "button";
      disabled: boolean;
      strongConfirm: boolean;
      reason: string | null;
    }
  | { kind: "none" };

export interface EntryAvailabilityBadge {
  tone: TagTone;
  reason: string;
}

export interface EntryRowView {
  key: string;
  name: string;
  sizeText: string;
  countText: string | null;
  availabilityBadge: EntryAvailabilityBadge | null;
  policyChips: string[];
}

export interface EntryDetailItem {
  label: string;
  value: string;
  mono: boolean;
}

export interface EntryDetailView {
  items: EntryDetailItem[];
  chips: string[];
  note: string | null;
}

export interface EntryManageView {
  key: string;
  name: string;
  detail: EntryDetailView;
  canOpenDir: boolean;
  cleanup: CleanupActionView;
  cleanupHint: string | null;
}

const ABNORMAL_AVAILABILITY_TONES = {
  locked: "warning",
  staleReport: "warning",
  unreadable: "error",
  unavailable: "error",
  notImplemented: "neutral",
  noReportYet: "neutral",
} as const satisfies Record<string, TagTone>;

function badgeTone(availability: string): TagTone | null {
  return Object.prototype.hasOwnProperty.call(
    ABNORMAL_AVAILABILITY_TONES,
    availability,
  )
    ? ABNORMAL_AVAILABILITY_TONES[
        availability as keyof typeof ABNORMAL_AVAILABILITY_TONES
      ]
    : null;
}

function availabilityBadge(
  entry: StorageEntryDto,
): EntryAvailabilityBadge | null {
  const tone = badgeTone(entry.availability);
  if (tone === null) return null;
  return {
    tone,
    reason: availabilityText(entry.availability),
  };
}

function cleanupView(entry: StorageEntryDto): CleanupActionView {
  const reclaim = entry.reclaim;

  if (reclaim.action === "none") {
    if (reclaim.eligibility === "eligible") {
      storageLog.warn(`entry "${entry.key}" is eligible but action is "none"`);
    }
    return { kind: "none" };
  }

  if (reclaim.eligibility === "ownerManaged") {
    return { kind: "none" };
  }

  if (reclaim.eligibility === "eligible") {
    return {
      kind: "button",
      disabled: false,
      strongConfirm: reclaim.confirmation === "strongConfirm",
      reason: null,
    };
  }

  const reason =
    reclaim.eligibility === "notImplemented" && reclaim.note !== null
      ? reclaim.note
      : reclaim.reason !== null
        ? reasonText(reclaim.reason)
        : eligibilityText(reclaim.eligibility);

  return {
    kind: "button",
    disabled: true,
    strongConfirm: false,
    reason,
  };
}

export function entryRowView(entry: StorageEntryDto): EntryRowView {
  return {
    key: entry.key,
    name: entryNameText(entry.key),
    sizeText: bytesOrDash(entry.bytes),
    countText: entry.bytes === null ? null : countText(entry.count),
    availabilityBadge: availabilityBadge(entry),
    policyChips: policyChips(entry.reclaim.policy, entry.reclaim.autoActive),
  };
}

function cleanupHintOf(
  entry: StorageEntryDto,
  cleanup: CleanupActionView,
): string | null {
  if (cleanup.kind !== "none") return null;
  if (entry.reclaim.action === "none") return null;
  return eligibilityText(entry.reclaim.eligibility);
}

export function entryManageView(entry: StorageEntryDto): EntryManageView {
  const cleanup = cleanupView(entry);
  const detail = entryDetailView(entry);
  const noteShownAsReason =
    cleanup.kind === "button" && cleanup.reason === entry.reclaim.note;
  return {
    key: entry.key,
    name: entryNameText(entry.key),
    detail: noteShownAsReason ? { ...detail, note: null } : detail,
    canOpenDir: entry.canOpenDir,
    cleanup,
    cleanupHint: cleanupHintOf(entry, cleanup),
  };
}

function reclaimableText(entry: StorageEntryDto): string {
  const { reclaimableCount, reclaimableBytes } = entry.reclaim;
  if (reclaimableCount === null || reclaimableBytes === null) {
    return bytesOrDash(null);
  }
  return translateKey("settings.storage.entries.facts.reclaimable_value", {
    count: reclaimableCount,
    size: bytesOrDash(reclaimableBytes),
  });
}

function timeRangeText(entry: StorageEntryDto): string {
  const parts: string[] = [];
  if (entry.oldestAt !== null) {
    parts.push(
      translateKey("settings.storage.entries.facts.oldest", {
        time: timeText(entry.oldestAt),
      }),
    );
  }
  if (entry.newestAt !== null) {
    parts.push(
      translateKey("settings.storage.entries.facts.newest", {
        time: timeText(entry.newestAt),
      }),
    );
  }
  return parts.length === 0 ? bytesOrDash(null) : parts.join(" · ");
}

function policyText(entry: StorageEntryDto): string {
  const policy = entry.reclaim.policy;
  const parts: string[] = policyChips(policy, entry.reclaim.autoActive);
  if (policy.effectiveSince !== null) {
    parts.push(
      translateKey("settings.storage.entries.facts.effective_since", {
        time: timeText(policy.effectiveSince),
      }),
    );
  }
  if (policy.mutable) {
    parts.push(translateKey("settings.storage.entries.facts.mutable"));
  }
  return parts.join(" · ");
}

export function entryDetailView(entry: StorageEntryDto): EntryDetailView {
  const items: EntryDetailItem[] = [
    {
      label: translateKey("settings.storage.entries.facts.key"),
      value: entry.key,
      mono: true,
    },
    {
      label: translateKey("settings.storage.entries.facts.layer"),
      value: layerText(entry.layer),
      mono: false,
    },
    {
      label: translateKey("settings.storage.entries.facts.owner"),
      value: entry.owner,
      mono: false,
    },
    {
      label: translateKey("settings.storage.entries.facts.time_range"),
      value: timeRangeText(entry),
      mono: false,
    },
  ];

  // `Deferred` 条目的数字可能来自缓存：`observedAt` 是**这一条**的观测时刻，
  // 与响应时刻 `sampledAt` 不同源（I79 §7.1）。尚未算完（`null`）时不显示该行。
  if (entry.observedAt !== null) {
    items.push({
      label: translateKey("settings.storage.entries.facts.observed_at"),
      value: timeText(entry.observedAt),
      mono: false,
    });
  }

  items.push(
    {
      label: translateKey("settings.storage.entries.facts.reclaimable"),
      value: reclaimableText(entry),
      mono: false,
    },
    {
      label: translateKey("settings.storage.entries.facts.cleanup_rule"),
      value: policyText(entry),
      mono: false,
    },
  );

  const chips: string[] = [];
  if (entry.includesDerived) {
    chips.push(translateKey("settings.storage.entries.facts.includes_derived"));
  }
  if (entry.countsSelfLogs) {
    chips.push(translateKey("settings.storage.entries.facts.counts_self_logs"));
  }

  return {
    items,
    chips,
    note: entry.reclaim.note,
  };
}
