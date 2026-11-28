import { InfoCircleOutlined } from "@ant-design/icons";
import { definePage } from "../definePage";

export default definePage({
  id: "about",
  categoryId: "about",
  label: "common.navigation.about.title",
  keywords: ["version", "rustc", "build", "about"],
  icon: InfoCircleOutlined,
  order: 70,
  load: () =>
    import("../../../pages/AboutSettings").then((m) => ({
      default: m.AboutSettings,
    })),
});
