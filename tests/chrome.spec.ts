import { expect, type Page, test } from "@playwright/test";

import {
  expectAction,
  expectCall,
  expectNoAction,
  NETFLIX,
  openHub,
  pushState,
  TWITCH,
  YOUTUBE,
} from "./hub";

const sidebar = (page: Page) => page.getByRole("navigation", { name: "Platforms" });
const tile = (page: Page, name: string) => sidebar(page).getByRole("button", { name, exact: true });

async function tileOrder(page: Page): Promise<string[]> {
  const names = await sidebar(page)
    .locator("[data-platform-id]")
    .evaluateAll((tiles) => tiles.map((each) => each.getAttribute("aria-label") ?? ""));
  return names;
}

async function dragTile(page: Page, from: string, onto: string): Promise<void> {
  const start = await tile(page, from).boundingBox();
  const end = await tile(page, onto).boundingBox();
  if (!start || !end) throw new Error("tile not on screen");
  const x = start.x + start.width / 2;
  await page.mouse.move(x, start.y + start.height / 2);
  await page.mouse.down();
  const steps = 10;
  for (let step = 1; step <= steps; step++) {
    const y = start.y + start.height / 2 + ((end.y - start.y) * step) / steps;
    await page.mouse.move(x, y);
  }
}

test.describe("sidebar", () => {
  test("shows the shown platforms in order and leaves hidden ones out", async ({ page }) => {
    await openHub(page, "/chrome", { state: { hiddenPlatformIds: [YOUTUBE.id] } });
    await expect(tile(page, "Netflix")).toBeVisible();
    expect(await tileOrder(page)).toEqual(["Netflix", "Twitch"]);
  });

  test("selects a platform when its tile is clicked", async ({ page }) => {
    await openHub(page, "/chrome");
    await tile(page, "YouTube").click();
    await expectAction(page, { type: "select", id: YOUTUBE.id });
  });

  test("marks the platform that is open", async ({ page }) => {
    await openHub(page, "/chrome", { state: { activeId: TWITCH.id } });
    await expect(tile(page, "Twitch")).toHaveAttribute("aria-current", "true");
    await expect(tile(page, "Netflix")).toHaveAttribute("aria-current", "false");
  });

  test("tells two platforms with the same name apart by their ID", async ({ page }) => {
    const second = { ...NETFLIX, id: "netflix-2" };
    await openHub(page, "/chrome", { state: { platforms: [NETFLIX, second] } });
    await expect(tile(page, "Netflix (netflix)")).toBeVisible();
    await expect(tile(page, "Netflix (netflix-2)")).toBeVisible();
  });

  test("shows a platform's icon once the hub has one", async ({ page }) => {
    const icon =
      "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1 1'/%3E";
    await openHub(page, "/chrome", { icons: { [NETFLIX.id]: icon } });
    await expect(tile(page, "Netflix").locator("img")).toHaveAttribute("src", icon);
    await expect(tile(page, "YouTube")).toHaveText("Y");
  });

  test("follows the state the hub pushes", async ({ page }) => {
    await openHub(page, "/chrome", { state: { platforms: [NETFLIX] } });
    await expect(tile(page, "Netflix")).toBeVisible();
    await pushState(page, { platforms: [NETFLIX, TWITCH], activeId: TWITCH.id });
    await expect(tile(page, "Twitch")).toHaveAttribute("aria-current", "true");
  });

  test("reorders platforms by dragging a tile onto another", async ({ page }) => {
    await openHub(page, "/chrome");
    await dragTile(page, "Netflix", "Twitch");
    expect(await tileOrder(page)).toEqual(["YouTube", "Twitch", "Netflix"]);
    await page.mouse.up();
    await expectAction(page, {
      type: "setPlatformOrder",
      order: ["youtube", "twitch", "netflix"],
    });
    await expectNoAction(page, "select");
  });

  test("cancels a drag with Escape", async ({ page }) => {
    await openHub(page, "/chrome");
    await dragTile(page, "Twitch", "Netflix");
    await page.keyboard.press("Escape");
    await page.mouse.up();
    expect(await tileOrder(page)).toEqual(["Netflix", "YouTube", "Twitch"]);
    await expectNoAction(page, "setPlatformOrder");
    await expectNoAction(page, "select");
  });

  test("treats a tiny movement as a click, not a drag", async ({ page }) => {
    await openHub(page, "/chrome");
    const box = await tile(page, "YouTube").boundingBox();
    if (!box) throw new Error("tile not on screen");
    await page.mouse.move(box.x + 20, box.y + 20);
    await page.mouse.down();
    await page.mouse.move(box.x + 22, box.y + 21);
    await page.mouse.up();
    await expectAction(page, { type: "select", id: YOUTUBE.id });
    await expectNoAction(page, "setPlatformOrder");
  });

  test("navigates the open platform", async ({ page }) => {
    await openHub(page, "/chrome", {
      state: { activeId: NETFLIX.id, canGoBack: true, canGoForward: false },
    });
    await expect(page.getByRole("button", { name: "Forward" })).toBeDisabled();
    for (const [label, action] of [
      ["Back", "back"],
      ["Reload", "reload"],
      ["Platform home", "home"],
    ] as const) {
      await page.getByRole("button", { name: label, exact: true }).click();
      await expectAction(page, { type: "navigate", action });
    }
  });

  test("disables navigation when no platform is open", async ({ page }) => {
    await openHub(page, "/chrome");
    for (const label of ["Back", "Forward", "Reload", "Platform home"]) {
      await expect(page.getByRole("button", { name: label, exact: true })).toBeDisabled();
    }
  });

  test("offers picture in picture only while a video can use it", async ({ page }) => {
    await openHub(page, "/chrome", { state: { activeId: NETFLIX.id } });
    const pictureInPicture = page.getByRole("button", { name: "Picture in picture" });
    await expect(pictureInPicture).toBeDisabled();
    await pushState(page, { activeId: NETFLIX.id, activePlatformShowsAVideo: true });
    await pictureInPicture.click();
    await expectAction(page, { type: "togglePictureInPicture" });
  });

  test("marks the platform playing in picture in picture", async ({ page }) => {
    await openHub(page, "/chrome", { state: { pictureInPictureId: YOUTUBE.id } });
    await expect(tile(page, "YouTube").getByTitle("Playing in picture in picture")).toBeVisible();
    await expect(page.getByRole("button", { name: "Picture in picture" })).toBeEnabled();
  });

  test("opens Launchpad, Settings and Add platform", async ({ page }) => {
    await openHub(page, "/chrome");
    for (const [label, id] of [
      ["Launchpad", "launchpad"],
      ["Settings", "settings"],
      ["Add platform", "add-platform"],
    ] as const) {
      await sidebar(page).locator("..").getByRole("button", { name: label, exact: true }).click();
      await expectAction(page, { type: "select", id });
    }
  });

  test("shows Windows shortcuts in the tooltips on Windows", async ({ page }) => {
    await openHub(page, "/chrome", { state: { window: { os: "windows" } } });
    await expect(page.getByRole("button", { name: "Launchpad" })).toHaveAttribute(
      "title",
      "Launchpad (Ctrl+L)",
    );
  });

  test("shows Mac shortcuts in the tooltips on macOS", async ({ page }) => {
    await openHub(page, "/chrome", { state: { window: { os: "mac" } } });
    await expect(page.getByRole("button", { name: "Launchpad" })).toHaveAttribute(
      "title",
      "Launchpad (⌘L)",
    );
    await expect(page.getByRole("button", { name: "Settings" })).toHaveAttribute(
      "title",
      "Settings (⌘,)",
    );
  });
});

test.describe("main area", () => {
  test("invites adding a first platform", async ({ page }) => {
    await openHub(page, "/chrome", { state: { platforms: [] } });
    await expect(page.getByRole("heading", { name: "No platforms yet" })).toBeVisible();
    await page.getByRole("main").getByRole("button", { name: "Add platform" }).click();
    await expectAction(page, { type: "select", id: "add-platform" });
  });

  test("asks to pick a platform when none is open", async ({ page }) => {
    await openHub(page, "/chrome");
    await expect(page.getByText("Pick a platform in the sidebar.")).toBeVisible();
  });

  test("points to Settings when every platform is hidden", async ({ page }) => {
    await openHub(page, "/chrome", {
      state: { hiddenPlatformIds: [NETFLIX.id, YOUTUBE.id, TWITCH.id] },
    });
    await expect(page.getByText("Every platform is hidden.")).toBeVisible();
    await page.getByRole("button", { name: "Manage platforms in Settings" }).click();
    await expectAction(page, { type: "select", id: "settings" });
  });

  test("leaves the area to the platform page while one is open", async ({ page }) => {
    await openHub(page, "/chrome", { state: { activeId: NETFLIX.id } });
    await expect(tile(page, "Netflix")).toBeVisible();
    await expect(page.getByRole("main")).toHaveCount(0);
  });
});

test.describe("title bar", () => {
  const titleBar = (page: Page) => page.getByRole("banner", { name: "vmux title bar" });

  test("shows the open platform and the page's address", async ({ page }) => {
    await openHub(page, "/chrome", {
      state: { activeId: NETFLIX.id, activePageAddress: { host: "www.netflix.com", secure: true } },
    });
    await expect(titleBar(page)).toContainText("Netflix");
    await expect(titleBar(page)).toContainText("www.netflix.com");
  });

  test("warns when the page isn't secure", async ({ page }) => {
    await openHub(page, "/chrome", {
      state: { activeId: TWITCH.id, activePageAddress: { host: "twitch.tv", secure: false } },
    });
    await expect(titleBar(page)).toContainText("Not secure: twitch.tv");
  });

  test("is empty when no platform is open", async ({ page }) => {
    await openHub(page, "/chrome");
    await expect(titleBar(page)).toHaveText("");
  });

  test("has window buttons on Windows that control the window", async ({ page }) => {
    await openHub(page, "/chrome", { state: { window: { os: "windows" } } });
    const buttons = titleBar(page).locator("..");
    for (const [label, cmd] of [
      ["Minimize", "plugin:window|minimize"],
      ["Maximize", "plugin:window|toggle_maximize"],
      ["Close", "plugin:window|close"],
    ] as const) {
      await buttons.getByRole("button", { name: label, exact: true }).click();
      await expectCall(page, cmd, { label: "main" });
    }
  });

  test("offers Restore while the window is maximized", async ({ page }) => {
    await openHub(page, "/chrome", { state: { window: { os: "windows", maximized: true } } });
    await expect(page.getByRole("button", { name: "Restore" })).toBeVisible();
  });

  test("leaves the window buttons to macOS", async ({ page }) => {
    await openHub(page, "/chrome", { state: { window: { os: "mac" } } });
    await expect(titleBar(page)).toBeVisible();
    await expect(page.getByRole("button", { name: "Minimize" })).toHaveCount(0);
  });
});
