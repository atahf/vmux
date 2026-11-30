import { describe, expect, test } from "bun:test";

import { keysOf, shortcutsFor, shortcutText } from "@/lib/shortcuts";

describe("shortcuts as Settings shows them", () => {
  test("use the Mac's key symbols without separators", () => {
    expect(shortcutText("CmdOrCtrl+Shift+H", "mac")).toBe("⌘⇧H");
    expect(shortcutText(shortcutsFor("mac").fullscreen, "mac")).toBe("⌃⌘F");
    expect(keysOf(shortcutsFor("mac").back, "mac")).toEqual(["⌘", "["]);
  });

  test("spell out Windows keys joined with a plus", () => {
    expect(shortcutText("CmdOrCtrl+Shift+H", "windows")).toBe("Ctrl+Shift+H");
    expect(shortcutText(shortcutsFor("windows").back, "windows")).toBe("Alt+←");
    expect(shortcutText(shortcutsFor("windows").fullscreen, "windows")).toBe("F11");
  });

  test("quit with Command+Q on Mac and Control+Q on Windows", () => {
    expect(shortcutText(shortcutsFor("mac").quit, "mac")).toBe("⌘Q");
    expect(shortcutText(shortcutsFor("windows").quit, "windows")).toBe("Ctrl+Q");
  });
});
