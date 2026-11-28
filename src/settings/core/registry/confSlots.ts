import type { ConfSlot } from "../types/confSlot";

export const BUILTIN_CONF_SLOTS: readonly ConfSlot[] = [
  { group: "app", invoke: "get_app_conf", pageId: "general" },
  { group: "orb", invoke: "get_orb_conf", pageId: "appearance" },
  { group: "mascot", invoke: "get_mascot_conf", pageId: "appearance" },
];
