import { expect, type Page, test } from "@playwright/test";

import {
  expectAction,
  expectNoAction,
  expectNoPlatformData,
  expectPlatformData,
  NETFLIX,
  openHub,
  pushState,
  reply,
  TWITCH,
  YOUTUBE,
} from "./hub";

const ROUTE = "/overlay/settings?tab=platforms";
const panel = (page: Page) => page.getByRole("tabpanel", { name: "Platforms" });
const rowToggle = (page: Page, id: string) =>
  panel(page).locator(`button[aria-controls="platform-details-${id}"]`);
const details = (page: Page, id: string) => panel(page).locator(`#platform-details-${id}`);

async function expand(page: Page, id: string): Promise<void> {
  await rowToggle(page, id).click();
  await expect(details(page, id)).toBeVisible();
}

test("turns resuming where you left off off and on", async ({ page }) => {
  await openHub(page, ROUTE, { state: { resumesWhereLeftOff: true } });
  const resume = panel(page).getByRole("switch", { name: "Resume where you left off" });
  await expect(resume).toHaveAttribute("aria-checked", "true");
  await resume.click();
  await expectAction(page, { type: "setResumeWhereLeftOff", resumes: false });
  await pushState(page, { resumesWhereLeftOff: false });
  await expect(resume).toHaveAttribute("aria-checked", "false");
  await expect(panel(page)).toContainText("vmux keeps no record of the pages you visit");
});

test("lists every platform in order with its shortcut", async ({ page }) => {
  await openHub(page, ROUTE, { state: { hiddenPlatformIds: [YOUTUBE.id] } });
  const rows = panel(page).getByRole("listitem");
  await expect(rows).toHaveCount(3);
  await expect(rows.nth(0)).toContainText("Netflix");
  await expect(rows.nth(1)).toContainText("YouTube");
  await expect(rows.nth(2)).toContainText("Twitch");
  await expect(rows.nth(0).locator('[aria-label="Ctrl 1"]')).toBeVisible();
  await expect(rows.nth(1).locator('[aria-label^="Ctrl"]')).toHaveCount(0);
  await expect(rows.nth(2).locator('[aria-label="Ctrl 2"]')).toBeVisible();
});

test("hides and shows a platform", async ({ page }) => {
  await openHub(page, ROUTE, { state: { hiddenPlatformIds: [TWITCH.id] } });
  const youtube = panel(page).getByRole("switch", { name: "Show YouTube" });
  const twitch = panel(page).getByRole("switch", { name: "Show Twitch" });
  await expect(youtube).toHaveAttribute("aria-checked", "true");
  await expect(twitch).toHaveAttribute("aria-checked", "false");
  await youtube.click();
  await expectAction(page, { type: "setPlatformShown", platformId: YOUTUBE.id, shown: false });
  await twitch.click();
  await expectAction(page, { type: "setPlatformShown", platformId: TWITCH.id, shown: true });
});

test("explains what hiding keeps", async ({ page }) => {
  await openHub(page, ROUTE, { state: { hiddenPlatformIds: [TWITCH.id] } });
  await expand(page, TWITCH.id);
  await expect(details(page, TWITCH.id)).toContainText("Hidden from the sidebar");
});

test("moves platforms up and down", async ({ page }) => {
  await openHub(page, ROUTE);
  await expect(panel(page).getByRole("button", { name: "Move Netflix up" })).toBeDisabled();
  await expect(panel(page).getByRole("button", { name: "Move Twitch down" })).toBeDisabled();
  await panel(page).getByRole("button", { name: "Move Netflix down" }).click();
  await expectAction(page, {
    type: "setPlatformOrder",
    order: ["youtube", "netflix", "twitch"],
  });
  await panel(page).getByRole("button", { name: "Move Twitch up" }).click();
  await expectAction(page, {
    type: "setPlatformOrder",
    order: ["netflix", "twitch", "youtube"],
  });
});

test("shows a platform's address and ID when expanded", async ({ page }) => {
  await openHub(page, ROUTE);
  await expect(rowToggle(page, NETFLIX.id)).toHaveAttribute("aria-expanded", "false");
  await expand(page, NETFLIX.id);
  await expect(rowToggle(page, NETFLIX.id)).toHaveAttribute("aria-expanded", "true");
  await expect(details(page, NETFLIX.id)).toContainText("netflix.com");
  await expect(details(page, NETFLIX.id)).toContainText(NETFLIX.id);
  await rowToggle(page, YOUTUBE.id).click();
  await expect(details(page, NETFLIX.id)).toHaveCount(0);
  await expect(details(page, YOUTUBE.id)).toBeVisible();
});

test("renames a platform", async ({ page }) => {
  await openHub(page, ROUTE);
  await expand(page, NETFLIX.id);
  const name = details(page, NETFLIX.id).getByRole("textbox", { name: "Name" });
  await name.fill("  Movies  ");
  await name.press("Enter");
  await expectAction(page, { type: "renamePlatform", platformId: NETFLIX.id, name: "Movies" });
});

test("keeps the name when the new one is empty or cancelled", async ({ page }) => {
  await openHub(page, ROUTE);
  await expand(page, NETFLIX.id);
  const name = details(page, NETFLIX.id).getByRole("textbox", { name: "Name" });
  await name.fill("   ");
  await name.press("Enter");
  await expect(name).toHaveValue("Netflix");
  await name.fill("Something else");
  await name.press("Escape");
  await expect(name).toHaveValue("Netflix");
  await name.blur();
  await expectNoAction(page, "renamePlatform");
});

test("signs a platform out when vmux quits", async ({ page }) => {
  await openHub(page, ROUTE);
  await expand(page, YOUTUBE.id);
  const signOut = details(page, YOUTUBE.id).getByRole("switch", {
    name: "Sign out of YouTube when vmux quits",
  });
  await expect(signOut).toHaveAttribute("aria-checked", "false");
  await signOut.click();
  await expectAction(page, {
    type: "setSignOutOnQuit",
    platformId: YOUTUBE.id,
    signsOut: true,
  });
});

test("exports a platform's data with a passphrase", async ({ page }) => {
  await openHub(page, ROUTE, { replies: { platform_data: { status: "done" } } });
  await expand(page, NETFLIX.id);
  const row = details(page, NETFLIX.id);
  await row.getByRole("button", { name: "Export Netflix data" }).click();
  const passphrase = row.getByLabel("Passphrase for Netflix data");
  const again = row.getByLabel("Passphrase again");
  const exportNow = row.getByRole("button", { name: "Export Netflix data now" });
  await expect(passphrase).toBeFocused();
  await passphrase.fill("short");
  await expect(row.getByRole("status")).toHaveText("At least 8 characters.");
  await expect(exportNow).toBeDisabled();
  await passphrase.fill("long enough");
  await again.fill("long enougH");
  await expect(row.getByRole("status")).toHaveText("The passphrases don't match.");
  await again.fill("long enough");
  await exportNow.click();
  await expectPlatformData(page, {
    type: "export",
    platformId: NETFLIX.id,
    passphrase: "long enough",
  });
  await expect(row.getByRole("status")).toHaveText("Saved to the file.");
});

test("imports a platform's data", async ({ page }) => {
  await openHub(page, ROUTE, {
    replies: { platform_data: { status: "done", note: "Signed in as you." } },
  });
  await expand(page, NETFLIX.id);
  const row = details(page, NETFLIX.id);
  await row.getByRole("button", { name: "Import Netflix data" }).click();
  await expect(row.getByLabel("Passphrase again")).toHaveCount(0);
  const importNow = row.getByRole("button", { name: "Import Netflix data now" });
  await expect(importNow).toBeDisabled();
  await row.getByLabel("Passphrase for Netflix data").fill("x");
  await importNow.click();
  await expectPlatformData(page, { type: "import", platformId: NETFLIX.id, passphrase: "x" });
  await expect(row.getByRole("status")).toHaveText("Signed in as you.");
});

test("reports a failed import and stays quiet when it is cancelled", async ({ page }) => {
  await openHub(page, ROUTE, {
    replies: { platform_data: { status: "failed", reason: "Wrong passphrase." } },
  });
  await expand(page, NETFLIX.id);
  const row = details(page, NETFLIX.id);
  await row.getByRole("button", { name: "Import Netflix data" }).click();
  await row.getByLabel("Passphrase for Netflix data").fill("nope");
  await row.getByRole("button", { name: "Import Netflix data now" }).click();
  await expect(row.getByRole("status")).toHaveText("Wrong passphrase.");
  await reply(page, "platform_data", { status: "cancelled" });
  await row.getByRole("button", { name: "Import Netflix data" }).click();
  await row.getByLabel("Passphrase for Netflix data").fill("again");
  await row.getByRole("button", { name: "Import Netflix data now" }).click();
  await expect(row.getByRole("status")).toHaveText("");
});

test("can back out of a passphrase", async ({ page }) => {
  await openHub(page, ROUTE);
  await expand(page, NETFLIX.id);
  const row = details(page, NETFLIX.id);
  await row.getByRole("button", { name: "Export Netflix data" }).click();
  await row.getByLabel("Passphrase for Netflix data").fill("long enough");
  await row.getByRole("button", { name: "Cancel" }).click();
  await expect(row.getByRole("button", { name: "Export Netflix data" })).toBeVisible();
  await expectNoPlatformData(page, "export");
});

test("asks before resetting a platform", async ({ page }) => {
  await openHub(page, ROUTE, { replies: { platform_data: { status: "done" } } });
  await expand(page, YOUTUBE.id);
  const row = details(page, YOUTUBE.id);
  await row.getByRole("button", { name: "Reset YouTube data" }).click();
  await expect(row).toContainText("Reset YouTube? You will be signed out of it in vmux");
  await row.getByRole("button", { name: "Cancel" }).click();
  await expectNoPlatformData(page, "reset");
  await row.getByRole("button", { name: "Reset YouTube data" }).click();
  await row.getByRole("button", { name: "Reset YouTube now" }).click();
  await expectPlatformData(page, { type: "reset", platformId: YOUTUBE.id });
  await expect(row.getByRole("status")).toHaveText("Reset. YouTube is signed out.");
});

test("asks before removing a platform", async ({ page }) => {
  await openHub(page, ROUTE, { replies: { platform_data: { status: "done" } } });
  await expand(page, TWITCH.id);
  const row = details(page, TWITCH.id);
  await row.getByRole("button", { name: "Remove Twitch", exact: true }).click();
  await expect(row).toContainText("Remove Twitch? You will be signed out of it");
  await row.getByRole("button", { name: "Remove Twitch now" }).click();
  await expectPlatformData(page, { type: "remove", platformId: TWITCH.id });
  await expect(row.getByRole("status")).toHaveText("Twitch is removed.");
});

test("adds a platform from Settings", async ({ page }) => {
  await openHub(page, ROUTE);
  await panel(page).getByRole("button", { name: "Add platform" }).click();
  await expectAction(page, { type: "select", id: "add-platform" });
});

test("says when there are no platforms yet", async ({ page }) => {
  await openHub(page, ROUTE, { state: { platforms: [] } });
  await expect(panel(page)).toContainText("No platforms yet. Add one with Add platform.");
});
