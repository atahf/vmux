import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

import { z } from "astro/zod";
import { defineCollection } from "astro:content";

const VERSION_HEADING = /^## (\d+\.\d+\.\d+\S*)\s*$/gm;
const KIND_OF_CHANGE_HEADING = /^### (Major|Minor|Patch) Changes\s*$/gm;
const CHANGESET_COMMIT_PREFIX = /^- [0-9a-f]{7,40}: /gm;

type Section = { version: string; notes: string };

function sectionsOf(changelog: string): Section[] {
  const headings = [...changelog.matchAll(VERSION_HEADING)];
  return headings.map((heading, index) => {
    const start = heading.index + heading[0].length;
    const end = headings[index + 1]?.index ?? changelog.length;
    const notes = changelog
      .slice(start, end)
      .replace(KIND_OF_CHANGE_HEADING, "")
      .replace(CHANGESET_COMMIT_PREFIX, "- ")
      .trim();
    return { version: heading[1] ?? "", notes };
  });
}

const releases = defineCollection({
  loader: {
    name: "changelog",
    async load(context) {
      const { config, store, watcher } = context;
      const changelog = new URL("../CHANGELOG.md", config.root);
      watcher?.add(fileURLToPath(changelog));
      store.clear();
      const sections = sectionsOf(await readFile(changelog, "utf8"));
      for (const [order, { version, notes }] of sections.entries()) {
        store.set({
          id: version,
          data: { version, order },
          body: notes,
          rendered: await context.renderMarkdown(notes),
        });
      }
    },
  },
  schema: z.object({
    version: z.string(),
    order: z.number(),
  }),
});

export const collections = { releases };
