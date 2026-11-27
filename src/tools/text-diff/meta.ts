import { DiffOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "text-diff",
  order: 140,
  name: "tools.text_diff.name",
  description: "tools.text_diff.description",
  icon: DiffOutlined,
  keywords: ["diff", "compare", "text", "difference"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "wide",
  createdAt: new Date("2025-09-01"),
});
