import { SwapOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "base64-string-converter",
  order: 30,
  name: "tools.base64_string_converter.name",
  description: "tools.base64_string_converter.description",
  icon: SwapOutlined,
  keywords: ["base64", "encode", "decode", "convert"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
