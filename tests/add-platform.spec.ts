import { expect, type Page, test } from "@playwright/test";

import { expectAction, expectCall, expectNoAction, expectNoCall, openHub, reply } from "./hub";

const dialog = (page: Page) => page.getByRole("dialog", { name: "Add a platform" });
const address = (page: Page) => dialog(page).getByRole("textbox", { name: "Address" });
const id = (page: Page) => dialog(page).getByRole("textbox", { name: "ID" });
const addButton = (page: Page) => dialog(page).getByRole("button", { name: "Add platform" });
const problem = (page: Page) => dialog(page).getByRole("status");

test("starts with the address focused", async ({ page }) => {
  await openHub(page, "/overlay/add-platform");
  await expect(dialog(page)).toBeVisible();
  await expect(address(page)).toBeFocused();
});

test("suggests an ID from the address", async ({ page }) => {
  await openHub(page, "/overlay/add-platform");
  await address(page).fill("crunchyroll.com");
  await expect(id(page)).toHaveValue("crunchyroll");
  await address(page).fill("https://www.bbc.co.uk/iplayer");
  await expect(id(page)).toHaveValue("bbc");
});

test("suggests a free ID when the site is already added", async ({ page }) => {
  await openHub(page, "/overlay/add-platform");
  await address(page).fill("netflix.com");
  await expect(id(page)).toHaveValue("netflix-2");
});

test("adds the platform and opens it", async ({ page }) => {
  await openHub(page, "/overlay/add-platform", {
    replies: { add_platform: { status: "added", platformId: "crunchyroll" } },
  });
  await address(page).fill("crunchyroll.com");
  await addButton(page).click();
  await expectCall(page, "add_platform", { home: "https://crunchyroll.com/", id: "crunchyroll" });
  await expectAction(page, { type: "select", id: "crunchyroll" });
});

test("adds with Enter and a chosen ID", async ({ page }) => {
  await openHub(page, "/overlay/add-platform", {
    replies: { add_platform: { status: "added", platformId: "second-netflix" } },
  });
  await address(page).fill("netflix.com");
  await id(page).fill("Second-Netflix");
  await expect(id(page)).toHaveValue("second-netflix");
  await id(page).press("Enter");
  await expectCall(page, "add_platform", {
    home: "https://netflix.com/",
    id: "second-netflix",
  });
});

test("asks for an address before adding", async ({ page }) => {
  await openHub(page, "/overlay/add-platform");
  await addButton(page).click();
  await expect(problem(page)).toHaveText("Enter a web address, such as example.com.");
  await expect(address(page)).toHaveAttribute("aria-invalid", "true");
  await expectNoCall(page, "add_platform");
});

test("refuses what isn't a web address", async ({ page }) => {
  await openHub(page, "/overlay/add-platform");
  for (const typed of ["not an address", "ftp://example.com", "tauri.localhost"]) {
    await address(page).fill(typed);
    await addButton(page).click();
    await expect(problem(page)).toHaveText("Enter a web address, such as example.com.");
  }
  await expectNoCall(page, "add_platform");
});

test("explains a bad ID", async ({ page }) => {
  await openHub(page, "/overlay/add-platform");
  await address(page).fill("example.com");
  for (const [typed, explanation] of [
    ["netflix", "Another platform already uses “netflix”."],
    ["settings", "“settings” is taken by vmux itself."],
    [
      "-dash",
      "Use lowercase letters, digits and dashes, starting and ending with a letter or digit.",
    ],
  ] as const) {
    await id(page).fill(typed);
    await expect(problem(page)).toHaveText(explanation);
  }
  await addButton(page).click();
  await expectNoCall(page, "add_platform");
});

test("shows why the hub couldn't add it", async ({ page }) => {
  await openHub(page, "/overlay/add-platform", {
    replies: { add_platform: { status: "failed", reason: "The site couldn't be reached." } },
  });
  await address(page).fill("example.com");
  await addButton(page).click();
  await expect(problem(page)).toHaveText("The site couldn't be reached.");
  await reply(page, "add_platform", { status: "added", platformId: "example" });
  await address(page).fill("example.org");
  await expect(problem(page)).toHaveText("");
  await addButton(page).click();
  await expectAction(page, { type: "select", id: "example" });
});

test("closes with Cancel", async ({ page }) => {
  await openHub(page, "/overlay/add-platform");
  await dialog(page).getByRole("button", { name: "Cancel" }).click();
  await expectAction(page, { type: "closeOverlay" });
});

test("goes back to Settings after adding from there", async ({ page }) => {
  await openHub(page, "/overlay/settings/add-platform", {
    replies: { add_platform: { status: "added", platformId: "crunchyroll" } },
  });
  await expect(page.getByRole("dialog", { name: "Settings" })).toBeAttached();
  await address(page).fill("crunchyroll.com");
  await addButton(page).click();
  await expectAction(page, { type: "closeOverlay" });
  await expectNoAction(page, "select");
});
