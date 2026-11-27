import { GlobalOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "ip-info",
  order: 200,
  name: "tools.ip_info.name",
  description: "tools.ip_info.description",
  icon: GlobalOutlined,
  keywords: ["ip", "address", "ipv4", "ipv6", "lookup", "geo"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
