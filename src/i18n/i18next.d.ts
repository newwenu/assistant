import "i18next";
import { zhCN } from "./locales/index.generated";

declare module "i18next" {
  interface CustomTypeOptions {
    returnNull: false;
    defaultNS: "translation";
    resources: {
      translation: typeof zhCN;
    };
  }
}
