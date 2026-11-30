import { copyFileSync, mkdirSync, readdirSync } from "node:fs";
import { join } from "node:path";

const [platform, version] = process.argv.slice(2);
const RELEASE_FOLDER = "release";

const bundles: Record<string, { folder: string; installers: [RegExp, string][] }> = {
  windows: {
    folder: "target/x86_64-pc-windows-msvc/release/bundle/nsis",
    installers: [
      [/_x64-setup\.exe$/, `vmux-${version}-windows-x64-setup.exe`],
      [/_x64-setup\.exe\.sig$/, `vmux-${version}-windows-x64-setup.exe.sig`],
    ],
  },
  macos: {
    folder: "target/aarch64-apple-darwin/release/bundle",
    installers: [
      [/dmg\/.*_aarch64\.dmg$/, `vmux-${version}-macos-arm64.dmg`],
      [/macos\/vmux\.app\.tar\.gz$/, `vmux-${version}-macos-arm64.app.tar.gz`],
      [/macos\/vmux\.app\.tar\.gz\.sig$/, `vmux-${version}-macos-arm64.app.tar.gz.sig`],
    ],
  },
};

const bundle = platform ? bundles[platform] : undefined;
if (!bundle || !version) {
  throw new Error("Usage: bun scripts/collect-installers.ts <windows|macos> <version>");
}

const built = readdirSync(bundle.folder, { recursive: true }).map((file) =>
  String(file).replaceAll("\\", "/"),
);
mkdirSync(RELEASE_FOLDER, { recursive: true });
for (const [pattern, name] of bundle.installers) {
  const file = built.find((path) => pattern.test(path));
  if (file) copyFileSync(join(bundle.folder, file), join(RELEASE_FOLDER, name));
}
