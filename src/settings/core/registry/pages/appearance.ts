import { FormatPainterOutlined } from "@ant-design/icons";
import { definePage } from "../definePage";

export default definePage({
  id: "appearance",
  categoryId: "general",
  label: "common.navigation.appearance.title",
  keywords: ["mascot", "渲染", "颜色"],
  icon: FormatPainterOutlined,
  order: 20,
  load: () =>
    import("../../../pages/AppearanceSettings").then((m) => ({
      default: m.AppearanceSettings,
    })),
});
