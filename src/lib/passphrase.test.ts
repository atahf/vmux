import { describe, expect, test } from "bun:test";

import { checkPassphrase } from "@/lib/passphrase";

describe("passphrases for exports and imports", () => {
  test("an export needs at least 8 characters, typed the same twice", () => {
    expect(checkPassphrase("export", "short", "short")).toEqual({
      ready: false,
      problem: "At least 8 characters.",
    });
    expect(checkPassphrase("export", "long enough", "long enougj")).toEqual({
      ready: false,
      problem: "The passphrases don't match.",
    });
    expect(checkPassphrase("export", "long enough", "long enough")).toEqual({ ready: true });
  });

  test("counts characters, not UTF-16 units", () => {
    expect(checkPassphrase("export", "🔒🔒🔒🔒", "🔒🔒🔒🔒").ready).toBe(false);
  });

  test("an import needs only a passphrase", () => {
    expect(checkPassphrase("import", "", "")).toEqual({ ready: false, problem: null });
    expect(checkPassphrase("import", "x", "")).toEqual({ ready: true });
  });
});
