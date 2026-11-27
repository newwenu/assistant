import { CalculatorOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "calculator",
  order: 170,
  name: "tools.calculator.name",
  description: "tools.calculator.description",
  icon: CalculatorOutlined,
  keywords: ["calculator", "math", "evaluate", "expression", "compute"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
