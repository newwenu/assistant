import { FieldTimeOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "@/tools/framework/defineTool";

export default defineTool({
  id: "timekeeper",
  order: 130,
  name: "tools.timekeeper.name",
  description: "tools.timekeeper.description",
  icon: FieldTimeOutlined,
  keywords: ["pomodoro", "focus", "countdown", "stopwatch", "session", "break"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
  miniFriendly: true,
});
