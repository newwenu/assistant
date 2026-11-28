import { CloudServerOutlined } from "@ant-design/icons";
import { definePage } from "../definePage";

export default definePage({
  id: "mcp-servers",
  categoryId: "provider",
  label: "common.navigation.mcp.title",
  keywords: ["mcp", "server", "stdio", "tool", "外部工具", "服务"],
  icon: CloudServerOutlined,
  order: 55,
  emptyPage: true,
  load: () =>
    import("../../../mcp/McpServerSettings").then((m) => ({
      default: m.McpServerSettings,
    })),
});
