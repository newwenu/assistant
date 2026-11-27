import { LinkOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "url-encoder",
  order: 70,
  name: "tools.url_encoder.name",
  description: "tools.url_encoder.description",
  icon: LinkOutlined,
  keywords: ["url", "encode", "decode", "uri", "component"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
