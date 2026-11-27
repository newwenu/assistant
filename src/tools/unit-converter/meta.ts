import { SwapRightOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "unit-converter",
  order: 180,
  name: "tools.unit_converter.name",
  description: "tools.unit_converter.description",
  icon: SwapRightOutlined,
  keywords: [
    "unit",
    "convert",
    "length",
    "weight",
    "temperature",
    "area",
    "volume",
  ],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
