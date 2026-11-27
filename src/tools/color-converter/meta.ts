import { BgColorsOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "color-converter",
  order: 40,
  name: "tools.color_converter.name",
  description: "tools.color_converter.description",
  icon: BgColorsOutlined,
  keywords: ["color", "hex", "rgb", "hsl", "rgba", "picker", "converter"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
