import { describe, expect, test } from "bun:test";

import { lockfileAt, manifestAt } from "@scripts/cargo-version";

describe("the release copies package.json's version into Cargo", () => {
  test("changes only the package's own version in Cargo.toml", () => {
    const manifest = [
      "[package]",
      'name = "vmux"',
      'version = "0.0.3"',
      'edition = "2024"',
      "",
      "[dependencies]",
      'tauri = { version = "2.12.7" }',
      "",
    ].join("\n");
    expect(manifestAt(manifest, "0.0.4")).toBe(
      manifest.replace('version = "0.0.3"', 'version = "0.0.4"'),
    );
  });

  test("changes only vmux's entry in Cargo.lock", () => {
    const lockfile = [
      "[[package]]",
      'name = "uuid"',
      'version = "1.29.3"',
      "",
      "[[package]]",
      'name = "vmux"',
      'version = "0.0.3"',
      "dependencies = [",
      ' "uuid",',
      "]",
      "",
      "[[package]]",
      'name = "vmux-helper"',
      'version = "0.0.3"',
      "",
    ].join("\n");
    expect(lockfileAt(lockfile, "0.0.4")).toBe(
      lockfile.replace('name = "vmux"\nversion = "0.0.3"', 'name = "vmux"\nversion = "0.0.4"'),
    );
  });

  test("refuses a file without vmux in it", () => {
    expect(() => lockfileAt('[[package]]\nname = "uuid"\nversion = "1.0.0"\n', "0.0.4")).toThrow();
  });
});
