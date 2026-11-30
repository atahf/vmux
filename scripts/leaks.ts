import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";

const SITE_STORAGE = [
  /(^|\/)[^/]*cookies[^/]*(\/|$)/i,
  /(^|\/)Local ?Storage\//,
  /(^|\/)IndexedDB\//,
];

export type Leaks = {
  filesScanned: number;
  inSiteStorage: string[];
  elsewhere: string[];
};

export function asUtf16(text: string): Buffer {
  return Buffer.from(text, "utf16le");
}

export function holds(bytes: Buffer, token: string): boolean {
  return bytes.includes(Buffer.from(token, "utf8")) || bytes.includes(asUtf16(token));
}

export function isSiteStorage(path: string): boolean {
  const forwardSlashed = path.replaceAll("\\", "/");
  return SITE_STORAGE.some((pattern) => pattern.test(forwardSlashed));
}

function entriesOfReadable(folder: string) {
  try {
    return readdirSync(folder, { withFileTypes: true });
  } catch {
    return [];
  }
}

function everyFileIn(folder: string): string[] {
  return entriesOfReadable(folder).flatMap((entry) => {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) return everyFileIn(path);
    return entry.isFile() ? [path] : [];
  });
}

function readUnlessLocked(file: string): Buffer | undefined {
  try {
    return readFileSync(file);
  } catch {
    return undefined;
  }
}

function shownAs(label: string, folder: string, file: string): string {
  const inFolder = relative(folder, file).replaceAll("\\", "/");
  return label ? `${label}/${inFolder}` : inFolder;
}

export function leaksOf(token: string, folders: Record<string, string>): Leaks {
  let filesScanned = 0;
  const holding: string[] = [];
  for (const [label, folder] of Object.entries(folders)) {
    const files = everyFileIn(folder);
    filesScanned += files.length;
    for (const file of files) {
      const bytes = readUnlessLocked(file);
      if (bytes && holds(bytes, token)) holding.push(shownAs(label, folder, file));
    }
  }
  return {
    filesScanned,
    inSiteStorage: holding.filter(isSiteStorage),
    elsewhere: holding.filter((path) => !isSiteStorage(path)),
  };
}
