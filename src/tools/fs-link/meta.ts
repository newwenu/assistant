import { FolderOutlined } from "@ant-design/icons";
import { lazyWithRecovery } from "@/utils/lazyWithRecovery";
import { defineTool } from "../framework/defineTool";

export default defineTool({
  id: "fs-link",
  order: 230,
  name: "tools.fs_link.name",
  description: "tools.fs_link.description",
  icon: FolderOutlined,
  keywords: [
    "link",
    "symlink",
    "hardlink",
    "junction",
    "filesystem",
    "path",
    "shortcut",
  ],
  component: lazyWithRecovery(() => import("./index")),
  widthMode: "default",
});
