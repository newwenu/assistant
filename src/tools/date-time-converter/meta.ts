import { ClockCircleOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "date-time-converter",
  order: 50,
  name: "tools.date_time_converter.name",
  description: "tools.date_time_converter.description",
  icon: ClockCircleOutlined,
  keywords: ["date", "time", "timestamp", "unix", "converter", "epoch"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
