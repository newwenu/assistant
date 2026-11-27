import { EyeInvisibleOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "hash-text",
  order: 10,
  name: "tools.hash_text.name",
  description: "tools.hash_text.description",
  icon: EyeInvisibleOutlined,
  keywords: ["hash", "digest", "crypto", "SHA1", "SHA256", "SHA512"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
