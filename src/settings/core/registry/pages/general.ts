import { SettingOutlined } from "@ant-design/icons";
import { definePage } from "../definePage";

export default definePage({
  id: "general",
  categoryId: "general",
  label: "common.navigation.general.title",
  keywords: ["language", "launch", "tray", "top", "startup"],
  icon: SettingOutlined,
  order: 10,
  load: () =>
    import("../../../pages/GeneralSettings").then((m) => ({
      default: m.GeneralSettings,
    })),
});
