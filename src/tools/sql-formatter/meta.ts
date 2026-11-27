import { DatabaseOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "sql-formatter",
  order: 110,
  name: "tools.sql_formatter.name",
  description: "tools.sql_formatter.description",
  icon: DatabaseOutlined,
  keywords: ["sql", "format", "prettify", "minify", "dialect", "query"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "wide",
});
