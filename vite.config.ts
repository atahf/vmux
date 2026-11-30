import { resolve } from "node:path";

import tailwindcss from "@tailwindcss/vite";
import { tanstackRouter } from "@tanstack/router-plugin/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  root: resolve("src"),
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
  },
  build: {
    outDir: resolve("dist"),
    emptyOutDir: true,
    minify: true,
    target: ["chrome120", "safari17"],
  },
  resolve: {
    alias: {
      "@": resolve("src"),
    },
  },
  plugins: [
    tanstackRouter({
      target: "react",
      routesDirectory: resolve("src/routes"),
      generatedRouteTree: resolve("src/routeTree.gen.ts"),
      enableRouteTreeFormatting: true,
      quoteStyle: "double",
      semicolons: true,
      autoCodeSplitting: true,
    }),
    react(),
    tailwindcss(),
  ],
});
