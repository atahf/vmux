import { expect, test } from "@playwright/test";

import { actionsSent, expectAction, expectCall, openHub, pushRoute } from "./hub";

test("closes when the backdrop is clicked", async ({ page }) => {
  await openHub(page, "/overlay/launchpad");
  const dialog = page.getByRole("dialog", { name: "Launchpad" });
  const box = await dialog.boundingBox();
  if (!box) throw new Error("dialog not on screen");
  await page.mouse.click(box.x + box.width / 2, box.y + box.height + 20);
  await expectAction(page, { type: "closeOverlay" });
});

test("stays open when a press inside the dialog ends on the backdrop", async ({ page }) => {
  await openHub(page, "/overlay/launchpad");
  const dialog = page.getByRole("dialog", { name: "Launchpad" });
  const box = await dialog.boundingBox();
  if (!box) throw new Error("dialog not on screen");
  await page.mouse.move(box.x + box.width / 2, box.y + box.height - 10);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height + 40);
  await page.mouse.up();
  await page.waitForTimeout(300);
  expect(await actionsSent(page, "closeOverlay")).toEqual([]);
});

test("closes with Escape", async ({ page }) => {
  await openHub(page, "/overlay/settings");
  await expect(page.getByRole("dialog", { name: "Settings" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expectAction(page, { type: "closeOverlay" });
});

test("closes only the dialog on top with Escape", async ({ page }) => {
  await openHub(page, "/overlay/settings/add-platform");
  await expect(page.getByRole("dialog", { name: "Add a platform" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expectAction(page, { type: "closeOverlay" });
  await page.waitForTimeout(300);
  expect(await actionsSent(page, "closeOverlay")).toHaveLength(1);
});

test("shows the page the hub routes it to and reports the route", async ({ page }) => {
  await openHub(page, "/overlay");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await pushRoute(page, "/overlay/launchpad");
  await expect(page.getByRole("dialog", { name: "Launchpad" })).toBeVisible();
  await expectAction(page, { type: "routeChanged", route: "/overlay/launchpad" });
  await pushRoute(page, "/overlay/settings?tab=about");
  await expect(page.getByRole("tab", { name: "About" })).toHaveAttribute("aria-selected", "true");
});

test("has window buttons on Windows", async ({ page }) => {
  await openHub(page, "/overlay/launchpad", { state: { window: { os: "windows" } } });
  await page.getByRole("button", { name: "Minimize" }).click();
  await expectCall(page, "plugin:window|minimize", { label: "main" });
});

test("leaves the window buttons to macOS", async ({ page }) => {
  await openHub(page, "/overlay/launchpad", { state: { window: { os: "mac" } } });
  await expect(page.getByRole("dialog", { name: "Launchpad" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Minimize" })).toHaveCount(0);
});
