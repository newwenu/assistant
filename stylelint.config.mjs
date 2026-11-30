export default {
  rules: {},
  overrides: [
    {
      files: [
        "src/features/orchestration/**/*.css",
        "src/features/canvas/**/*.css",
      ],
      rules: {
        "color-no-hex": true,
        "function-disallowed-list": ["rgb", "rgba", "hsl", "hsla"],
      },
    },
  ],
};
