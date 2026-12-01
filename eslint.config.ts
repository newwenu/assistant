import js from "@eslint/js";
import globals from "globals";
import tseslint from "typescript-eslint";
import reactHooks from "eslint-plugin-react-hooks";
import prettierConfig from "eslint-config-prettier";
import { defineConfig } from "eslint/config";
import type { Linter } from "eslint";

const BARREL_DOMAINS = ["history", "mascot", "vault"];

const MODULE_REFERENCE_SELECTOR =
  ":matches(ImportDeclaration, ExportNamedDeclaration, ExportAllDeclaration)";

const EXPLICIT_INDEX_SELECTOR =
  MODULE_REFERENCE_SELECTOR + "[source.value=/\\/index(\\.tsx?)?$/]";

const selfBarrelSelector = (domain: string) =>
  MODULE_REFERENCE_SELECTOR +
  `[source.value=/^(@\\/${domain}|\\.\\.(\\/\\.\\.)*)$/]`;

const EXPLICIT_INDEX_MESSAGE =
  "禁止显式引用 index 文件：相对路径直连具体模块，跨域用 `<domain>` 目录写法。";

const selfBarrelMessage = (domain: string) =>
  `域内文件禁止经自身 barrel 引用（${domain}/index）：直连具体模块，避免 barrel 回环。`;

const SWALLOW_MESSAGE =
  "禁止静默吞没：至少 `log.warn`，或写明 `// best-effort:` 理由";

const SWALLOW_SELECTORS: { selector: string; message: string }[] = [
  {
    selector:
      "CallExpression[callee.property.name='catch'] > ArrowFunctionExpression[body.type='BlockStatement'][body.body.length=0]",
    message: SWALLOW_MESSAGE,
  },
  {
    selector:
      "CallExpression[callee.property.name='catch'] > ArrowFunctionExpression[body.type='Literal'][body.raw='null']",
    message: SWALLOW_MESSAGE,
  },
];

const INDEX_FILE_GUARD: Linter.Config = {
  files: ["src/**/index.ts", "src/**/index.tsx"],
  rules: {
    "no-restricted-syntax": [
      "error",
      { selector: EXPLICIT_INDEX_SELECTOR, message: EXPLICIT_INDEX_MESSAGE },
      {
        selector: "ExportAllDeclaration",
        message: "barrel 禁止 export *：逐项列出导出面，避免隐式扩大公开 API。",
      },
      ...SWALLOW_SELECTORS,
    ],
  },
};

const MODULE_BUILDER_SELECTOR =
  "TSTypeReference[typeName.name='FeatureModule']";

const MODULE_BUILDER_MESSAGE =
  "特性模块必须经 defineFeatureModule() 构造：跨槽位引用校验在构造期完成，禁止用对象字面量直接标注 FeatureModule。";

const FEATURE_MODULE_GUARD: Linter.Config = {
  files: ["src/features/*/module.ts"],
  rules: {
    "no-restricted-syntax": [
      "error",
      { selector: EXPLICIT_INDEX_SELECTOR, message: EXPLICIT_INDEX_MESSAGE },
      ...SWALLOW_SELECTORS,
      { selector: MODULE_BUILDER_SELECTOR, message: MODULE_BUILDER_MESSAGE },
    ],
  },
};

type Ban = [pattern: string, message: string];

const dependencyDirectionZone = (
  files: string[],
  ignores: string[],
  patterns: string[],
  message: string,
  callBans: Ban[] = [],
): Linter.Config => ({
  files,
  ignores,
  rules: {
    "no-restricted-imports": [
      "error",
      { patterns: patterns.map((regex) => ({ regex, message })) },
    ],
    "no-restricted-syntax": [
      "error",
      { selector: EXPLICIT_INDEX_SELECTOR, message: EXPLICIT_INDEX_MESSAGE },
      ...SWALLOW_SELECTORS,
      ...callBans.map(([selector, text]) => ({ selector, message: text })),
    ],
  },
});

const TESTS = ["**/__tests__/**"];

const CONTROL_PATH_FILES = [
  "src/services/stream/**",
  "src/services/chat/chatStreamEvents.ts",
  "src/stores/chat/**",
];

const OBSERVATION_PATTERNS = [
  "(^|/)(stores/chat|services/stream|services/chat|features)(/|$)",
  "(?:\\.\\./)+chat(/|$)",
  "^(react|react-dom|antd)(/|$)",
  "(^|/)i18n(/|$)",
];

const DEPENDENCY_DIRECTION_ZONES: Linter.Config[] = [
  dependencyDirectionZone(
    CONTROL_PATH_FILES,
    [...TESTS, "src/stores/chat/chatStorePorts.ts"],
    ["(^|/)agent/observation(/|$)"],
    "控制路径禁 import 观测层：只经 chatStorePorts 端口消费。",
    [
      [
        "CallExpression[callee.name='useObservationStore']",
        "控制路径禁直接调用观测 store。",
      ],
    ],
  ),
  dependencyDirectionZone(
    ["src/stores/agent/observation/**"],
    TESTS,
    OBSERVATION_PATTERNS,
    "观测层禁 import 控制 / 渲染层与 React / i18n：只依赖协议与自身纯函数。",
  ),
  dependencyDirectionZone(
    ["src/stores/chat/chatStorePorts.ts"],
    TESTS,
    ["(^|/)observation/(projections|schedule)(/|$)"],
    "组合层禁 import 投影 / 调度：接线只到 observation/store。",
  ),
  dependencyDirectionZone(
    ["src/features/observation/**"],
    TESTS,
    [
      "^@tauri-apps/api/(event|core)(/|$)",
      "(^|/)services/stream/transport(/|$)",
    ],
    "观测页面禁直连传输层：订阅走 schedule，命令走 service。",
    [
      [
        "CallExpression[callee.name=/^(invoke|listen)$/]",
        "观测页面禁直接调用传输层函数。",
      ],
    ],
  ),
  dependencyDirectionZone(
    ["src/stores/agent/observation/projections/**"],
    TESTS,
    [...OBSERVATION_PATTERNS, "(^|/)(store|schedule)(/|$)"],
    "投影禁读 store / schedule：只消费事实数据，不反向依赖。",
  ),
  dependencyDirectionZone(
    ["src/features/orchestration/**"],
    TESTS,
    [
      "(^|/)features/observation(/|$)",
      "(^|/)presets/(cardKinds|builtinAgentPreset|phaseAggregate|stagePhases)",
    ],
    "编排禁 import 观测内容层与画布示例表。",
  ),
  dependencyDirectionZone(
    ["src/features/canvas/**"],
    TESTS,
    ["(^|/)features/orchestration(/|$)"],
    "画布禁 import 编排：画布是底层，不得反向依赖。",
  ),
];

export default defineConfig(
  {
    ignores: [
      "dist",
      "src-tauri",
      "src/vault/core/contract",
      "src/types/protocol.contract.ts",
      "src/types/shortcutDefaults.generated.ts",
      "src/types/commands.contract.ts",
      "src/types/storage.contract.ts",
      "src/types/tools.contract.ts",
      "src/types/features.contract.ts",
      "src/featureFlags.generated.d.ts",
      "src/features/registry.features.generated.ts",
      "references",
      "temp-backup",
      "for_generate",
      "stylelint.config.mjs",
      ".dependency-cruiser.cjs",
    ],
  },
  js.configs.recommended,
  ...tseslint.configs.recommendedTypeChecked,
  prettierConfig,
  {
    languageOptions: {
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
    plugins: {
      "react-hooks": { rules: reactHooks.rules },
    },
    rules: {
      "react-hooks/rules-of-hooks": "error",
      "react-hooks/exhaustive-deps": "warn",
      "@typescript-eslint/no-unused-vars": [
        "error",
        { argsIgnorePattern: "^_" },
      ],
      "@typescript-eslint/no-explicit-any": "warn",
    },
  },
  {
    files: ["src/**/*.ts", "src/**/*.tsx"],
    ignores: ["**/__tests__/**"],
    rules: {
      "@typescript-eslint/no-deprecated": "warn",
    },
  },
  {
    files: ["scripts/**/*.mjs"],
    ...tseslint.configs.disableTypeChecked,
    languageOptions: {
      globals: globals.node,
    },
    rules: {
      ...tseslint.configs.disableTypeChecked.rules,
      "react-hooks/rules-of-hooks": "off",
      "react-hooks/exhaustive-deps": "off",
    },
  },
  {
    files: ["src/**/*.ts", "src/**/*.tsx"],
    rules: {
      "no-restricted-syntax": [
        "error",
        { selector: EXPLICIT_INDEX_SELECTOR, message: EXPLICIT_INDEX_MESSAGE },
        ...SWALLOW_SELECTORS,
      ],
    },
  },
  ...BARREL_DOMAINS.map((domain): Linter.Config => ({
    files: [`src/${domain}/**/*.ts`, `src/${domain}/**/*.tsx`],
    rules: {
      "no-restricted-syntax": [
        "error",
        { selector: EXPLICIT_INDEX_SELECTOR, message: EXPLICIT_INDEX_MESSAGE },
        {
          selector: selfBarrelSelector(domain),
          message: selfBarrelMessage(domain),
        },
        ...SWALLOW_SELECTORS,
      ],
    },
  })),
  INDEX_FILE_GUARD,
  FEATURE_MODULE_GUARD,
  ...DEPENDENCY_DIRECTION_ZONES,
  {
    files: ["src/**/*.ts", "src/**/*.tsx"],
    rules: {
      "no-console": "error",
    },
  },
  {
    files: ["src/services/system/logger.ts"],
    rules: {
      "no-console": "off",
    },
  },
);
