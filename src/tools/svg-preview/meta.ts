import { EditOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "svg-preview",
  order: 220,
  name: "tools.svg_preview.name",
  description: "tools.svg_preview.description",
  icon: EditOutlined,
  keywords: ["svg", "preview", "edit", "optimize", "vector", "download"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "full",
  capabilities: { fileDrop: { accept: ".svg,image/svg+xml" } },
});
