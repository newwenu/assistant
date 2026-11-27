import { SearchOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "regex-tester",
  order: 90,
  name: "tools.regex_tester.name",
  description: "tools.regex_tester.description",
  icon: SearchOutlined,
  keywords: ["regex", "regexp", "test", "match", "capture"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
