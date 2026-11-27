import { FieldTimeOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "cron-parser",
  order: 120,
  name: "tools.cron_parser.name",
  description: "tools.cron_parser.description",
  icon: FieldTimeOutlined,
  keywords: ["cron", "crontab", "schedule", "parse", "timer"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
