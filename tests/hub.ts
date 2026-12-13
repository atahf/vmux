import { expect, type Page } from "@playwright/test";

import type { HubState } from "@/lib/bindings.gen";
import type { PlatformIcons } from "@/lib/hub";
import type { Platform } from "@/lib/platform";

import { type HubPage, installFakeTauri } from "./fake-tauri";

export const NETFLIX: Platform = {
  id: "netflix",
  name: "Netflix",
  home: "https://www.netflix.com/",
};
export const YOUTUBE: Platform = {
  id: "youtube",
  name: "YouTube",
  home: "https://www.youtube.com/",
};
export const TWITCH: Platform = { id: "twitch", name: "Twitch", home: "https://www.twitch.tv/" };

type StateChanges = Partial<Omit<HubState, "window">> & { window?: Partial<HubState["window"]> };

export function hubState(changes: StateChanges = {}): HubState {
  const { window, ...rest } = changes;
  return {
    activeId: null,
    overlay: null,
    canGoBack: false,
    canGoForward: false,
    resume: null,
    activePlatformShowsAVideo: false,
    activePageAddress: null,
    pictureInPictureId: null,
    platforms: [NETFLIX, YOUTUBE, TWITCH],
    hiddenPlatformIds: [],
    resumesWhereLeftOff: true,
    signOutOnQuitPlatformIds: [],
    appVersion: "1.2.3",
    update: { status: "notCheckedYet", automatically: false },
    lockVmux: false,
    ...rest,
    window: { os: "windows", focused: true, maximized: false, titlebarHeight: 40, ...window },
  };
}

type Opening = {
  state?: StateChanges;
  icons?: PlatformIcons;
  replies?: Record<string, unknown>;
};

function pageOf(route: string): HubPage {
  const page = route.split(/[/?]/)[1];
  if (page === "chrome" || page === "overlay" || page === "prompt") return page;
  throw new Error(`${route} is not a hub page`);
}

export async function openHub(page: Page, route: string, opening: Opening = {}): Promise<void> {
  await page.addInitScript(installFakeTauri, {
    page: pageOf(route),
    state: hubState(opening.state),
    icons: opening.icons ?? {},
    replies: opening.replies ?? {},
  });
  await page.goto(`/#${route}`);
}

export async function pushState(page: Page, changes: StateChanges): Promise<void> {
  await page.evaluate((state) => window.fakeTauri.emit("hub:state", state), hubState(changes));
}

export async function pushRoute(page: Page, route: string): Promise<void> {
  await page.evaluate((payload) => window.fakeTauri.emit("hub:route", payload), route);
}

export async function reply(page: Page, cmd: string, value: unknown): Promise<void> {
  await page.evaluate(([name, answer]) => (window.fakeTauri.replies[name] = answer), [
    cmd,
    value,
  ] as const);
}

export function callsTo(page: Page, cmd: string): Promise<Record<string, unknown>[]> {
  return page.evaluate(
    (name) => window.fakeTauri.calls.filter((call) => call.cmd === name).map(({ args }) => args),
    cmd,
  );
}

export async function expectCall(
  page: Page,
  cmd: string,
  args: Record<string, unknown> = {},
): Promise<void> {
  await expect.poll(() => callsTo(page, cmd)).toContainEqual(args);
}

export async function expectNoCall(page: Page, cmd: string): Promise<void> {
  expect(await callsTo(page, cmd)).toEqual([]);
}
