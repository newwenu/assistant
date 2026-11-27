import { PictureOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "image-compressor",
  order: 210,
  name: "tools.image_compressor.name",
  description: "tools.image_compressor.description",
  icon: PictureOutlined,
  keywords: [
    "image",
    "compress",
    "resize",
    "quality",
    "optimize",
    "jpg",
    "png",
  ],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "full",
  capabilities: { fileDrop: { accept: "image/*" } },
});
