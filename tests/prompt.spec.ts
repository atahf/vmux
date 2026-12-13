import { expect, test } from "@playwright/test";

import { expectAction, NETFLIX, openHub, pushState } from "./hub";

const resume = { platformId: NETFLIX.id, label: "Stranger Things" };

test("offers to go back to where the platform was left", async ({ page }) => {
  await openHub(page, "/prompt", { state: { activeId: NETFLIX.id, resume } });
  const prompt = page.getByRole("dialog", { name: "Go back to where you left off?" });
  await expect(prompt).toContainText("Stranger Things");
  await expect(prompt).toContainText("N");
  await prompt.getByRole("button", { name: "Go back" }).click();
  await expectAction(page, { type: "answerResume", accept: true });
});

test("can be dismissed", async ({ page }) => {
  await openHub(page, "/prompt", { state: { activeId: NETFLIX.id, resume } });
  await page.getByRole("button", { name: "Dismiss" }).click();
  await expectAction(page, { type: "answerResume", accept: false });
});

test("shows the platform's icon", async ({ page }) => {
  const icon = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1 1'/%3E";
  await openHub(page, "/prompt", {
    state: { activeId: NETFLIX.id, resume },
    icons: { [NETFLIX.id]: icon },
  });
  await expect(page.getByRole("img", { name: "Netflix" })).toHaveAttribute("src", icon);
});

test("appears and goes with the hub's state", async ({ page }) => {
  await openHub(page, "/prompt");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await pushState(page, { activeId: NETFLIX.id, resume });
  await expect(page.getByRole("dialog")).toBeVisible();
  await pushState(page, { activeId: NETFLIX.id, resume: null });
  await expect(page.getByRole("dialog")).toHaveCount(0);
});
