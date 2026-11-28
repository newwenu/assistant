import { DatabaseOutlined } from "@ant-design/icons";
import { definePage } from "../definePage";

export default definePage({
  id: "resource",
  categoryId: "general",
  label: "common.navigation.resource.title",
  keywords: [
    "storage",
    "attachment",
    "orphan",
    "disk",
    "存储",
    "附件",
    "孤儿",
    "resource",
    "process",
    "cpu",
    "memory",
    "资源",
    "进程",
  ],
  icon: DatabaseOutlined,
  order: 60,
  emptyPage: true,
  load: () =>
    import("../../../pages/StorageSettings").then((m) => ({
      default: m.StorageSettings,
    })),
});
