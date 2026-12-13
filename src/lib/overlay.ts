import type { OverlayPage } from "@/lib/bindings.gen";

export const SETTINGS_VIEW_ID: OverlayPage = "settings";
export const LAUNCHPAD_VIEW_ID: OverlayPage = "launchpad";
export const ADD_PLATFORM_VIEW_ID: OverlayPage = "add-platform";

const OVERLAY_PAGES = [
  SETTINGS_VIEW_ID,
  LAUNCHPAD_VIEW_ID,
  ADD_PLATFORM_VIEW_ID,
] as const satisfies readonly OverlayPage[];

export function isOverlayPage(id: string): id is OverlayPage {
  return (OVERLAY_PAGES as readonly string[]).includes(id);
}
