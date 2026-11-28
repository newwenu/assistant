import { ThunderboltOutlined } from "@ant-design/icons";
import { definePage } from "../definePage";

export default definePage({
  id: "shortcuts",
  categoryId: "general",
  label: "common.navigation.shortcuts.title",
  keywords: ["keyboard", "shortcut", "keybinding", "hotkey"],
  icon: ThunderboltOutlined,
  order: 30,
  load: () =>
    import("../../../pages/ShortcutSettings").then((m) => ({
      default: m.ShortcutSettings,
    })),
});
