import { SwapOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "@/tools/framework/defineTool";

export default defineTool({
  id: "model-convert",
  order: 250,
  name: "tools.model_convert.name",
  description: "tools.model_convert.description",
  icon: SwapOutlined,
  keywords: ["safetensors", "gguf", "converter", "transform", "weight", "模型"],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "full",
});
