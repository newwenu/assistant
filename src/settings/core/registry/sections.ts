import type { SettingSectionDef } from "../field/fieldRegistry";

export const BUILTIN_SECTIONS: readonly SettingSectionDef[] = [
  {
    id: "general-main",
    pageId: "general",
    title: "settings.general.main.title",
  },
  {
    id: "agent-main",
    pageId: "general",
    title: "settings.general.agent_tools.title",
    description: "settings.general.agent_tools.description",
    keywords: ["workspace", "工作区", "审批", "approval", "超时"],
  },
  {
    id: "theme",
    pageId: "appearance",
    title: "settings.appearance.theme.title",
    keywords: ["dark", "light", "system", "暗色", "亮色"],
  },
  {
    id: "orb-ball",
    pageId: "appearance",
    title: "settings.appearance.orb_ball.title",
    description: "settings.appearance.orb_ball.description",
    keywords: ["orb", "ball", "透明度", "缩放", "吉祥物", "助手形象"],
  },
  {
    id: "orb-panel",
    pageId: "appearance",
    title: "settings.appearance.orb_panel.title",
    keywords: ["panel", "置顶"],
  },
  {
    id: "shortcuts-main",
    pageId: "shortcuts",
    title: "settings.shortcuts.main.title",
    keywords: ["keyboard", "hotkey", "热键"],
  },
  {
    id: "about-main",
    pageId: "about",
    title: "settings.about.main.title",
    keywords: ["version", "版本"],
  },
];
