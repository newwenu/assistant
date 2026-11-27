import { SafetyCertificateOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "password-generator",
  order: 190,
  name: "tools.password_generator.name",
  description: "tools.password_generator.description",
  icon: SafetyCertificateOutlined,
  keywords: ["password", "generator", "strength", "entropy", "crack", "secure"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
  createdAt: new Date("2025-09-15"),
});
