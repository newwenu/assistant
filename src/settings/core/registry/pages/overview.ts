import { SettingOutlined } from "@ant-design/icons";
import { definePage } from "../definePage";
import type { SettingsPageId } from "../../types/pageTypes";

export const DEFAULT_SETTINGS_PAGE_ID: SettingsPageId = "overview";

export default definePage({
  id: DEFAULT_SETTINGS_PAGE_ID,
  categoryId: "general",
  label: "common.navigation.settings",
  keywords: ["overview", "dashboard", "总览", "仪表盘"],
  icon: SettingOutlined,
  order: 0,
  load: () =>
    import("../../../overview/SettingsOverview").then((m) => ({
      default: m.SettingsOverview,
    })),
});
