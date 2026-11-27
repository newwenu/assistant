import { QrcodeOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "qrcode-generator",
  order: 160,
  name: "tools.qrcode_generator.name",
  description: "tools.qrcode_generator.description",
  icon: QrcodeOutlined,
  keywords: ["qrcode", "qr", "code", "generate", "url", "text"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
  createdAt: new Date("2025-09-15"),
});
