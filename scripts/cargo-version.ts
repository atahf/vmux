import { readFileSync, writeFileSync } from "node:fs";

const MANIFEST = "src-tauri/Cargo.toml";
const LOCKFILE = "Cargo.lock";
const CRATE = "vmux";
const VERSION_LINE = /^version = "[^"]*"$/;

function withVersionInSectionStartingAt(
  text: string,
  isStart: (line: string) => boolean,
  version: string,
): string {
  const lines = text.split("\n");
  const start = lines.findIndex(isStart);
  if (start === -1) throw new Error(`no section for ${CRATE}`);
  const nextSection = lines.findIndex((line, index) => index > start && line.startsWith("["));
  const end = nextSection === -1 ? lines.length : nextSection;
  const at = lines.findIndex(
    (line, index) => index > start && index < end && VERSION_LINE.test(line),
  );
  if (at === -1) throw new Error(`no version line for ${CRATE}`);
  lines[at] = `version = "${version}"`;
  return lines.join("\n");
}

export function manifestAt(manifest: string, version: string): string {
  return withVersionInSectionStartingAt(manifest, (line) => line === "[package]", version);
}

export function lockfileAt(lockfile: string, version: string): string {
  return withVersionInSectionStartingAt(lockfile, (line) => line === `name = "${CRATE}"`, version);
}

if (import.meta.main) {
  const { version } = JSON.parse(readFileSync("package.json", "utf8")) as { version: string };
  writeFileSync(MANIFEST, manifestAt(readFileSync(MANIFEST, "utf8"), version));
  writeFileSync(LOCKFILE, lockfileAt(readFileSync(LOCKFILE, "utf8"), version));
}
