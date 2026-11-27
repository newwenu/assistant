import { FileTextOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "text-statistics",
  order: 150,
  name: "tools.text_statistics.name",
  description: "tools.text_statistics.description",
  icon: FileTextOutlined,
  keywords: [
    "text",
    "statistics",
    "count",
    "character",
    "word",
    "line",
    "byte",
  ],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
