import { KeyOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "jwt-parser",
  order: 100,
  name: "tools.jwt_parser.name",
  description: "tools.jwt_parser.description",
  icon: KeyOutlined,
  keywords: ["jwt", "token", "decode", "parse", "header", "payload"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
