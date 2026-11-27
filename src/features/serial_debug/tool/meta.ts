import { ApiOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "@/tools/framework/defineTool";

export default defineTool({
  id: "serial-debug",
  order: 240,
  name: "tools.serial_debug.name",
  description: "tools.serial_debug.description",
  icon: ApiOutlined,
  keywords: ["serial", "uart", "baud", "com-port", "串口"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "full",
});
