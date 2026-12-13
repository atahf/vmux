import { expect, type Page, test } from "@playwright/test";

import { expectAction, expectNoAction, NETFLIX, openHub, TWITCH, YOUTUBE } from "./hub";

const search = (page: Page) => page.getByRole("combobox", { name: "Search platforms" });
const results = (page: Page) =>
  page.getByRole("listbox", { name: "Platforms" }).getByRole("option");

async function expectResults(page: Page, names: string[]): Promise<void> {
  await expect(results(page)).toHaveCount(names.length);
  for (const [index, name] of names.entries()) {
    await expect(results(page).nth(index)).toHaveAccessibleName(name);
  }
}

test("lists the shown platforms and focuses the search", async ({ page }) => {
  await openHub(page, "/overlay/launchpad", { state: { hiddenPlatformIds: [TWITCH.id] } });
  await expect(page.getByRole("dialog", { name: "Launchpad" })).toBeVisible();
  await expectResults(page, ["Netflix", "YouTube"]);
  await expect(search(page)).toBeFocused();
});

test("finds platforms by name, forgiving typos", async ({ page }) => {
  await openHub(page, "/overlay/launchpad");
  await search(page).fill("twich");
  await expectResults(page, ["Twitch"]);
});

test("finds platforms by ID", async ({ page }) => {
  const work = { id: "work-youtube", name: "Videos", home: "https://www.youtube.com/" };
  await openHub(page, "/overlay/launchpad", { state: { platforms: [NETFLIX, work] } });
  await search(page).fill("work");
  await expectResults(page, ["Videos"]);
});

test("says when nothing matches", async ({ page }) => {
  await openHub(page, "/overlay/launchpad");
  await search(page).fill("zzzz");
  await expect(page.getByRole("status")).toHaveText("No platform matches “zzzz”");
});

test("opens the first match with Enter", async ({ page }) => {
  await openHub(page, "/overlay/launchpad");
  await search(page).fill("you");
  await search(page).press("Enter");
  await expectAction(page, { type: "select", id: YOUTUBE.id });
});

test("moves the highlight with the arrow keys", async ({ page }) => {
  await openHub(page, "/overlay/launchpad");
  await expect(results(page).first()).toHaveAttribute("aria-selected", "true");
  await search(page).press("ArrowRight");
  await search(page).press("ArrowRight");
  await search(page).press("ArrowLeft");
  await expect(results(page).nth(1)).toHaveAttribute("aria-selected", "true");
  await search(page).press("Enter");
  await expectAction(page, { type: "select", id: YOUTUBE.id });
});

test("opens a platform when it is clicked", async ({ page }) => {
  await openHub(page, "/overlay/launchpad");
  await results(page).filter({ hasText: "Twitch" }).click();
  await expectAction(page, { type: "select", id: TWITCH.id });
});

test("clears the search with Escape before closing", async ({ page }) => {
  await openHub(page, "/overlay/launchpad");
  await search(page).fill("net");
  await search(page).press("Escape");
  await expect(search(page)).toHaveValue("");
  await expect(results(page)).toHaveCount(3);
  await expectNoAction(page, "closeOverlay");
  await search(page).press("Escape");
  await expectAction(page, { type: "closeOverlay" });
});

test("closes with its close button", async ({ page }) => {
  await openHub(page, "/overlay/launchpad");
  await page.getByRole("button", { name: "Close launchpad" }).click();
  await expectAction(page, { type: "closeOverlay" });
});

test("explains an empty Launchpad when there are no platforms", async ({ page }) => {
  await openHub(page, "/overlay/launchpad", { state: { platforms: [] } });
  await expect(page.getByText("No platforms yet.")).toBeVisible();
});

test("points to Settings when every platform is hidden", async ({ page }) => {
  await openHub(page, "/overlay/launchpad", {
    state: { hiddenPlatformIds: [NETFLIX.id, YOUTUBE.id, TWITCH.id] },
  });
  await expect(page.getByText("Every platform is hidden.")).toBeVisible();
  await page.getByRole("button", { name: "Manage platforms in Settings" }).click();
  await expectAction(page, { type: "select", id: "settings" });
});
