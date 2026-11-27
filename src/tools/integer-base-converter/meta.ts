import { NumberOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "integer-base-converter",
  order: 60,
  name: "tools.integer_base_converter.name",
  description: "tools.integer_base_converter.description",
  icon: NumberOutlined,
  keywords: ["integer", "base", "binary", "octal", "decimal", "hex", "convert"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
