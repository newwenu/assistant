import { ApiOutlined } from "@ant-design/icons";
import { definePage } from "../definePage";

export default definePage({
  id: "providers",
  categoryId: "provider",
  label: "common.navigation.providers.title",
  keywords: ["provider", "api", "model", "openai", "preset"],
  icon: ApiOutlined,
  order: 40,
  emptyPage: true,
  load: () =>
    import("../../../provider/ProviderManager").then((m) => ({
      default: m.ProviderManager,
    })),
});
