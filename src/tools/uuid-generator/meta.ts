import { IdcardOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "uuid-generator",
  order: 20,
  name: "tools.uuid_generator.name",
  description: "tools.uuid_generator.description",
  icon: IdcardOutlined,
  keywords: ["uuid", "v4", "v1", "random", "id", "unique"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
