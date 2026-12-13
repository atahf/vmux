import { expect, type Page, test } from "@playwright/test";

import { expectAction, openHub } from "./hub";

const tab = (page: Page, name: string) => page.getByRole("tab", { name });
const breadcrumb = (page: Page) => page.locator('[aria-current="page"]');

test("opens on Platforms", async ({ page }) => {
  await openHub(page, "/overlay/settings");
  await expect(tab(page, "Platforms")).toHaveAttribute("aria-selected", "true");
  await expect(breadcrumb(page)).toHaveText("Platforms");
  await expect(page.getByRole("tabpanel", { name: "Platforms" })).toBeVisible();
});

test("opens on the tab in the address", async ({ page }) => {
  await openHub(page, "/overlay/settings?tab=shortcuts");
  await expect(tab(page, "Shortcuts")).toHaveAttribute("aria-selected", "true");
});

test("falls back to Platforms for an unknown tab", async ({ page }) => {
  await openHub(page, "/overlay/settings?tab=nope");
  await expect(tab(page, "Platforms")).toHaveAttribute("aria-selected", "true");
});

test("switches tabs when clicked", async ({ page }) => {
  await openHub(page, "/overlay/settings");
  await tab(page, "About").click();
  await expect(breadcrumb(page)).toHaveText("About");
  await expect(page.getByRole("tabpanel", { name: "About" })).toContainText("Version 1.2.3");
});

test("moves between tabs with the arrow keys, wrapping around", async ({ page }) => {
  await openHub(page, "/overlay/settings");
  await tab(page, "Platforms").focus();
  await page.keyboard.press("ArrowDown");
  await expect(tab(page, "Shortcuts")).toBeFocused();
  await expect(tab(page, "Shortcuts")).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await expect(tab(page, "Platforms")).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(tab(page, "About")).toHaveAttribute("aria-selected", "true");
});

test("closes with its close button", async ({ page }) => {
  await openHub(page, "/overlay/settings");
  await page.getByRole("button", { name: "Close settings" }).click();
  await expectAction(page, { type: "closeOverlay" });
});

test.describe("Shortcuts", () => {
  const shortcut = (page: Page, action: string) =>
    page
      .getByRole("tabpanel")
      .getByText(action, { exact: true })
      .locator("xpath=ancestor::div[contains(@class,'min-h-[52px]')]")
      .locator("[aria-label]");

  test("shows the Windows keys on Windows", async ({ page }) => {
    await openHub(page, "/overlay/settings?tab=shortcuts", {
      state: { window: { os: "windows" } },
    });
    await expect(shortcut(page, "Launchpad")).toHaveAttribute("aria-label", "Ctrl L");
    await expect(shortcut(page, "Back")).toHaveAttribute("aria-label", "Alt ←");
    await expect(shortcut(page, "Full screen")).toHaveAttribute("aria-label", "F11");
    await expect(shortcut(page, "Open a platform").first()).toHaveAttribute("aria-label", "Ctrl 1");
    await expect(shortcut(page, "Open a platform").last()).toHaveAttribute("aria-label", "Ctrl 9");
  });

  test("shows the Mac keys on macOS", async ({ page }) => {
    await openHub(page, "/overlay/settings?tab=shortcuts", { state: { window: { os: "mac" } } });
    await expect(shortcut(page, "Launchpad")).toHaveAttribute("aria-label", "⌘ L");
    await expect(shortcut(page, "Back")).toHaveAttribute("aria-label", "⌘ [");
    await expect(shortcut(page, "Full screen")).toHaveAttribute("aria-label", "⌃ ⌘ F");
    await expect(shortcut(page, "Developer tools")).toHaveAttribute("aria-label", "⌘ ⌥ I");
  });
});
