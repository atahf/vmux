import { describe, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { asUtf16, holds, isSiteStorage, leaksOf } from "@scripts/leaks";

const TOKEN = "0123456789abcdef0123456789abcdef";

describe("holds", () => {
  test("finds the token as UTF-8 and as UTF-16", () => {
    expect(holds(Buffer.from(`before ${TOKEN} after`), TOKEN)).toBe(true);
    expect(holds(Buffer.concat([Buffer.from([0, 1]), asUtf16(TOKEN)]), TOKEN)).toBe(true);
    expect(holds(Buffer.from("nothing here"), TOKEN)).toBe(false);
  });
});

describe("isSiteStorage", () => {
  test("counts cookies, local storage and IndexedDB as sign-in", () => {
    expect(isSiteStorage("webview/EBWebView/WV2Profile_1/Network/Cookies")).toBe(true);
    expect(
      isSiteStorage(String.raw`webview\EBWebView\WV2Profile_1\Local Storage\leveldb\3.log`),
    ).toBe(true);
    expect(
      isSiteStorage(
        "webview/EBWebView/WV2Profile_1/IndexedDB/http_127.0.0.1_1.indexeddb.leveldb/000003.log",
      ),
    ).toBe(true);
    expect(isSiteStorage("webview/EBWebView/WV2Profile_1/Cache/Cache_Data/data_1")).toBe(false);
    expect(isSiteStorage("webview/EBWebView/WV2Profile_1/History")).toBe(false);
    expect(isSiteStorage("hub-state.json")).toBe(false);
  });

  test("knows WebKit's cookies, local storage and IndexedDB on macOS", () => {
    const store = "~/Library/WebKit/WebsiteDataStore/1A2B";
    expect(isSiteStorage(`${store}/Cookies/Cookies.binarycookies`)).toBe(true);
    expect(isSiteStorage(`${store}/Origins/ab/cd/LocalStorage/localstorage.sqlite3`)).toBe(true);
    expect(isSiteStorage(`${store}/Origins/ab/cd/IndexedDB/1/IndexedDB.sqlite3`)).toBe(true);
    expect(isSiteStorage(`${store}/Origins/ab/cd/CacheStorage/records/1`)).toBe(false);
    expect(isSiteStorage("~/Library/Caches/WebKit/NetworkCache/Version 17/Records/1")).toBe(false);
  });
});

describe("leaksOf", () => {
  test("sorts files holding the token into site storage and everything else", () => {
    const folder = mkdtempSync(join(tmpdir(), "vmux-leaks-test-"));
    try {
      mkdirSync(join(folder, "Local Storage", "leveldb"), { recursive: true });
      writeFileSync(join(folder, "Local Storage", "leveldb", "000003.log"), asUtf16(TOKEN));
      writeFileSync(join(folder, "History"), `visited ${TOKEN}`);
      writeFileSync(join(folder, "hub-state.json"), "{}");
      expect(leaksOf(TOKEN, { "": folder })).toEqual({
        filesScanned: 3,
        inSiteStorage: ["Local Storage/leveldb/000003.log"],
        elsewhere: ["History"],
      });
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });

  test("names files in other folders by their folder's label and skips missing folders", () => {
    const folder = mkdtempSync(join(tmpdir(), "vmux-leaks-test-"));
    try {
      mkdirSync(join(folder, "NetworkCache"));
      writeFileSync(join(folder, "NetworkCache", "1"), TOKEN);
      expect(
        leaksOf(TOKEN, { "~/Library/Caches": folder, missing: join(folder, "nowhere") }),
      ).toEqual({
        filesScanned: 1,
        inSiteStorage: [],
        elsewhere: ["~/Library/Caches/NetworkCache/1"],
      });
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });
});
