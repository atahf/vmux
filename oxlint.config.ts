import { defineConfig } from "oxlint";

export default defineConfig({
  options: { typeAware: true },
  ignorePatterns: [
    "src/lib/bindings.gen.ts",
    "src/routeTree.gen.ts",
    "src-tauri/gen/**",
    "target/**",
  ],
  overrides: [
    {
      files: ["src/**"],
      rules: {
        "no-restricted-imports": ["error", { patterns: ["./*", "../*"] }],
      },
    },
  ],
});
