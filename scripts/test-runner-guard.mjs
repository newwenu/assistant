// 测试统一用 vitest（`npm run test` / `npx vitest run <文件>`）。
// 误用 `node --test` 时，vitest 在顶层求值就抛
// "Cannot read properties of undefined (reading 'config')"，看不出真实原因。
// 本文件必须在测试文件的首个 import，先于 vitest 求值，给出正确指引。
if (process.env.NODE_TEST_CONTEXT) {
  throw new Error(
    "本仓库测试基于 vitest，不支持 `node --test`。请改用 `npx vitest run <文件>` 或 `npm run test`。",
  );
}
