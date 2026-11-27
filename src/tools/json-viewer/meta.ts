import { CodeOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "json-viewer",
  order: 80,
  name: "tools.json_viewer.name",
  description: "tools.json_viewer.description",
  icon: CodeOutlined,
  keywords: ["json", "format", "prettify", "minify", "validate", "viewer"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "wide",
});
