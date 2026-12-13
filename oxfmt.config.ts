import { defineConfig } from "oxfmt";

export default defineConfig({
  ignorePatterns: [
    "src/lib/bindings.gen.ts",
    "src/routeTree.gen.ts",
    "src-tauri/gen/**",
    "target/**",
  ],
  printWidth: 100,
  useTabs: false,
  tabWidth: 2,
  endOfLine: "lf",
  insertFinalNewline: true,
  jsxSingleQuote: false,
  singleQuote: false,
  semi: true,
  trailingComma: "all",
  sortImports: true,
  sortPackageJson: true,
});
