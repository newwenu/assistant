import { RobotOutlined } from "@ant-design/icons";
import { definePage } from "../definePage";
import type { SettingsPageId } from "../../types/pageTypes";

/** 代理模式设置页 id：会话面板的「去设置编辑」按此跳转，避免两处各写一份字面量。 */
export const AGENT_SETTINGS_PAGE_ID: SettingsPageId = "agents";

export default definePage({
  id: AGENT_SETTINGS_PAGE_ID,
  categoryId: "provider",
  label: "common.navigation.agents.title",
  keywords: ["agent", "mode", "kind", "quick", "deep"],
  icon: RobotOutlined,
  order: 50,
  emptyPage: true,
  load: () =>
    import("../../../pages/agentMode").then((m) => ({
      default: m.AgentModeSettings,
    })),
});
