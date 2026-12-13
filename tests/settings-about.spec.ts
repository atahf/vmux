import { expect, type Page, test } from "@playwright/test";

import type { HubAction, UpdateState } from "@/lib/bindings";

import { expectAction, expectCall, openHub, pushState, reply } from "./hub";

const ROUTE = "/overlay/settings?tab=about";
const panel = (page: Page) => page.getByRole("tabpanel", { name: "About" });
const updates = (page: Page) =>
  panel(page).getByText("Updates", { exact: true }).locator("xpath=../..");

test("shows the version", async ({ page }) => {
  await openHub(page, ROUTE, { state: { appVersion: "4.5.6" } });
  await expect(panel(page).getByRole("region", { name: "About vmux" })).toContainText(
    "Version 4.5.6",
  );
});

test("turns automatic updates on", async ({ page }) => {
  await openHub(page, ROUTE);
  const automatic = panel(page).getByRole("switch", { name: "Update automatically" });
  await expect(automatic).toHaveAttribute("aria-checked", "false");
  await expect(panel(page)).toContainText("vmux only checks when you ask");
  await automatic.click();
  await expectAction(page, { type: "setUpdateAutomatically", automatically: true });
  await pushState(page, { update: { status: "notCheckedYet", automatically: true } });
  await expect(automatic).toHaveAttribute("aria-checked", "true");
  await expect(panel(page)).toContainText("vmux checks every 6 hours");
});

const EVERY_UPDATE_STATE: {
  update: UpdateState;
  report: string;
  button: string;
  presses?: HubAction;
}[] = [
  {
    update: { status: "unavailable", automatically: false },
    report: "This build can't update itself.",
    button: "Check for updates",
  },
  {
    update: { status: "notCheckedYet", automatically: false },
    report: "",
    button: "Check for updates",
    presses: { type: "checkForUpdates" },
  },
  {
    update: { status: "checking", automatically: false },
    report: "Checking for updates…",
    button: "Check for updates",
  },
  {
    update: { status: "upToDate", automatically: false },
    report: "vmux is up to date.",
    button: "Check for updates",
    presses: { type: "checkForUpdates" },
  },
  {
    update: { status: "available", version: "2.0.0", automatically: false },
    report: "Version 2.0.0 is available.",
    button: "Download",
    presses: { type: "downloadUpdate" },
  },
  {
    update: { status: "downloading", version: "2.0.0", percent: 42, automatically: false },
    report: "Downloading version 2.0.0… 42%",
    button: "Check for updates",
  },
  {
    update: { status: "ready", version: "2.0.0", automatically: false },
    report: "Version 2.0.0 is ready to install.",
    button: "Restart to update",
    presses: { type: "restartToUpdate" },
  },
  {
    update: { status: "ready", version: "2.0.0", automatically: true },
    report: "Version 2.0.0 installs when vmux quits.",
    button: "Restart to update",
    presses: { type: "restartToUpdate" },
  },
  {
    update: { status: "failed", reason: "GitHub couldn't be reached.", automatically: false },
    report: "GitHub couldn't be reached.",
    button: "Try again",
    presses: { type: "checkForUpdates" },
  },
];

for (const { update, report, button, presses } of EVERY_UPDATE_STATE) {
  const name = `${update.status}${update.automatically ? " automatically" : ""}`;
  test(`shows the update state: ${name}`, async ({ page }) => {
    await openHub(page, ROUTE, { state: { update } });
    await expect(updates(page).getByRole("status")).toHaveText(report);
    const action = updates(page).getByRole("button", { name: button });
    if (presses) {
      await action.click();
      await expectAction(page, presses);
    } else {
      await expect(action).toBeDisabled();
    }
  });
}

test("locks vmux with Windows Hello on Windows", async ({ page }) => {
  await openHub(page, ROUTE, { state: { window: { os: "windows" } } });
  await expect(panel(page)).toContainText("Ask for Windows Hello each time vmux starts");
  await panel(page).getByRole("switch", { name: "Lock vmux" }).click();
  await expectCall(page, "set_lock_vmux", { locked: true });
});

test("locks vmux with Touch ID on macOS", async ({ page }) => {
  await openHub(page, ROUTE, { state: { window: { os: "mac" }, lockVmux: true } });
  await expect(panel(page)).toContainText(
    "vmux asks for Touch ID or your Mac password each time it starts",
  );
  await panel(page).getByRole("switch", { name: "Lock vmux" }).click();
  await expectCall(page, "set_lock_vmux", { locked: false });
});

test("explains why locking failed", async ({ page }) => {
  await openHub(page, ROUTE);
  await reply(page, "set_lock_vmux", "Windows Hello isn't set up on this computer.");
  await panel(page).getByRole("switch", { name: "Lock vmux" }).click();
  await expect(panel(page)).toContainText("Windows Hello isn't set up on this computer.");
});
