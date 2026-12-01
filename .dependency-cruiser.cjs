module.exports = {
  forbidden: [
    {
      name: "no-circular",
      severity: "error",
      comment: "静态 import 环零容忍：模块初始化期即可触发的回环必须打断。",
      from: {},
      to: {
        circular: true,
        viaOnly: { dependencyTypesNot: ["dynamic-import"] },
      },
    },
    {
      name: "no-circular-lazy",
      severity: "warn",
      comment:
        "仅由动态 import 构成回环：不参与初始化期求值，降级为警告以便观察。",
      from: {},
      to: {
        circular: true,
        via: { dependencyTypes: ["dynamic-import"] },
      },
    },
  ],
  options: {
    doNotFollow: { path: "node_modules" },
    tsConfig: { fileName: "tsconfig.json" },
    exclude: {
      path: "(^|/)(dist|src-tauri|references|temp-backup|node_modules)/",
    },
    combinedDependencies: false,
    reporterOptions: {
      text: { highlightFocused: true },
    },
  },
};
