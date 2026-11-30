import mdx from "@astrojs/mdx";
import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://vmux.atahf.dev",
  output: "static",
  integrations: [mdx()],
});
