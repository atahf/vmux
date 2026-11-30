import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [tag, notesFile] = process.argv.slice(2);
if (!tag) throw new Error("Usage: bun scripts/updater-manifest.ts <tag> [notes file]");

const RELEASE_FOLDER = "release";
const version = tag.replace(/^v/, "");
const download = (file: string) => `https://github.com/atahf/vmux/releases/download/${tag}/${file}`;

const updates = {
  "windows-x86_64": `vmux-${version}-windows-x64-setup.exe`,
  "darwin-aarch64": `vmux-${version}-macos-arm64.app.tar.gz`,
};

const manifest = {
  version,
  notes: notesFile ? readFileSync(notesFile, "utf8") : "",
  pub_date: new Date().toISOString(),
  platforms: Object.fromEntries(
    Object.entries(updates).map(([platform, file]) => [
      platform,
      {
        url: download(file),
        signature: readFileSync(join(RELEASE_FOLDER, `${file}.sig`), "utf8").trim(),
      },
    ]),
  ),
};

writeFileSync(join(RELEASE_FOLDER, "latest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
