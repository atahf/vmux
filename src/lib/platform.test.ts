import { describe, expect, test } from "bun:test";

import {
  distinctPlatformName,
  homeUrlFrom,
  platformIdProblem,
  suggestedPlatformId,
} from "@/lib/platform";

describe("the address the user types into the add-platform form", () => {
  test("adds https to a bare domain and keeps paths", () => {
    expect(homeUrlFrom("netflix.com")).toBe("https://netflix.com/");
    expect(homeUrlFrom("  www.primevideo.com/region/eu  ")).toBe(
      "https://www.primevideo.com/region/eu",
    );
    expect(homeUrlFrom("http://localhost:3000")).toBe("http://localhost:3000/");
  });

  test("drops the fragment", () => {
    expect(homeUrlFrom("https://www.youtube.com/#top")).toBe("https://www.youtube.com/");
  });

  test("refuses what is not a web page", () => {
    expect(homeUrlFrom("")).toBeUndefined();
    expect(homeUrlFrom("netflix")).toBeUndefined();
    expect(homeUrlFrom("file:///etc/passwd")).toBeUndefined();
    expect(homeUrlFrom("javascript:alert(1)")).toBeUndefined();
    expect(homeUrlFrom("https://user:secret@example.com/")).toBeUndefined();
    expect(homeUrlFrom("http://tauri.localhost/index.html")).toBeUndefined();
    expect(homeUrlFrom("ipc.localhost")).toBeUndefined();
  });
});

describe("the id the form suggests and checks", () => {
  test("accepts lowercase letters, digits and inner dashes", () => {
    expect(platformIdProblem("netflix-work-2", [])).toBeUndefined();
  });

  test("refuses ids that are empty, malformed, taken or vmux's own", () => {
    expect(platformIdProblem("", [])).toBeDefined();
    expect(platformIdProblem("Netflix", [])).toBeDefined();
    expect(platformIdProblem("-netflix", [])).toBeDefined();
    expect(platformIdProblem("netflix-", [])).toBeDefined();
    expect(platformIdProblem("net flix", [])).toBeDefined();
    expect(platformIdProblem("x".repeat(41), [])).toBeDefined();
    expect(platformIdProblem("netflix", ["netflix"])).toBeDefined();
    expect(platformIdProblem("settings", [])).toBeDefined();
    expect(platformIdProblem("launchpad", [])).toBeDefined();
    expect(platformIdProblem("add-platform", [])).toBeDefined();
  });

  test("suggests the site's name, then numbered copies for more accounts", () => {
    expect(suggestedPlatformId("https://www.netflix.com/", [])).toBe("netflix");
    expect(suggestedPlatformId("https://www.netflix.com/", ["netflix"])).toBe("netflix-2");
    expect(suggestedPlatformId("https://www.netflix.com/", ["netflix", "netflix-2"])).toBe(
      "netflix-3",
    );
    expect(suggestedPlatformId("https://www.bbc.co.uk/iplayer", [])).toBe("bbc");
    expect(suggestedPlatformId("https://tvplus.com.tr/", [])).toBe("tvplus");
    expect(suggestedPlatformId("not a url", [])).toBe("platform");
  });
});

describe("names in the sidebar", () => {
  test("tell platforms with the same name apart by their id", () => {
    const netflix = { id: "netflix", name: "Netflix", home: "https://www.netflix.com/" };
    const work = { ...netflix, id: "netflix-work" };
    expect(distinctPlatformName(work, [netflix, work])).toBe("Netflix (netflix-work)");
    expect(distinctPlatformName(netflix, [netflix])).toBe("Netflix");
  });
});
