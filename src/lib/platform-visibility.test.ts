import { describe, expect, test } from "bun:test";

import { visibleOnly } from "@/lib/platform-visibility";
import { platformShortcut } from "@/lib/shortcuts";

const order = ["youtube", "netflix", "prime", "twitch"].map((id) => ({ id }));

describe("the platforms on show", () => {
  test("leave out hidden platforms and keep the order", () => {
    expect(visibleOnly(order, ["netflix", "twitch"]).map(({ id }) => id)).toEqual([
      "youtube",
      "prime",
    ]);
    expect(visibleOnly(order, [])).toEqual(order);
  });

  test("number their shortcuts by the position among the platforms on show", () => {
    const shown = visibleOnly(order, ["netflix", "twitch"]);
    const numbered = shown.map(({ id }, index) => [id, platformShortcut(index + 1)]);
    expect(numbered).toEqual([
      ["youtube", "CmdOrCtrl+1"],
      ["prime", "CmdOrCtrl+2"],
    ]);
    expect(platformShortcut(10)).toBeUndefined();
  });
});
