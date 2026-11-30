import type { Platform } from "@/lib/platform";

export const SETTINGS_VIEW_ID = "settings";
export const LAUNCHPAD_VIEW_ID = "launchpad";
export const ADD_PLATFORM_VIEW_ID = "add-platform";

const overlayPages = [SETTINGS_VIEW_ID, LAUNCHPAD_VIEW_ID, ADD_PLATFORM_VIEW_ID] as const;
export type OverlayPage = (typeof overlayPages)[number];

export function isOverlayPage(id: string): id is OverlayPage {
  return overlayPages.includes(id as OverlayPage);
}

export type Os = "mac" | "windows";

export type NavAction = "back" | "forward" | "reload" | "home";

export type ResumePrompt = {
  platformId: string;
  label: string;
};

export type PlatformId = string;

export type PlatformIcons = Record<PlatformId, string>;

export type PlatformDataOutcome =
  | { status: "done"; note?: string }
  | { status: "cancelled" }
  | { status: "failed"; reason: string };

export type AddPlatformOutcome =
  | { status: "added"; platformId: PlatformId }
  | { status: "failed"; reason: string };

export type UnknownPlatform = null;

export type UpdateProgress =
  | { status: "unavailable" }
  | { status: "notCheckedYet" }
  | { status: "checking" }
  | { status: "upToDate" }
  | { status: "available"; version: string }
  | { status: "downloading"; version: string; percent: number }
  | { status: "ready"; version: string }
  | { status: "failed"; reason: string };

export type UpdateState = UpdateProgress & { automatically: boolean };

export type PageAddress = {
  host: string;
  secure: boolean;
};

export type HubState = {
  activeId: string | null;
  overlay: OverlayPage | null;
  canGoBack: boolean;
  canGoForward: boolean;
  resume: ResumePrompt | null;
  activePlatformShowsAVideo: boolean;
  activePageAddress: PageAddress | null;
  pictureInPictureId: PlatformId | null;
  platforms: Platform[];
  hiddenPlatformIds: PlatformId[];
  resumesWhereLeftOff: boolean;
  signOutOnQuitPlatformIds: PlatformId[];
  appVersion: string;
  update: UpdateState;
  lockVmux: boolean;
  window: {
    os: Os;
    focused: boolean;
    maximized: boolean;
    titlebarHeight: number;
  };
};

export type HubApi = {
  getState(): Promise<HubState>;
  getIcons(): Promise<PlatformIcons>;
  onIcons(callback: (icons: PlatformIcons) => void): () => void;
  select(id: string): void;
  navigate(action: NavAction): void;
  onState(callback: (state: HubState) => void): () => void;
  answerResume(accept: boolean): void;
  addPlatform(home: string, id: PlatformId): Promise<AddPlatformOutcome>;
  renamePlatform(platformId: PlatformId, name: string): void;
  removePlatform(platformId: PlatformId): Promise<PlatformDataOutcome | UnknownPlatform>;
  setPlatformOrder(order: PlatformId[]): void;
  setPlatformShown(platformId: PlatformId, shown: boolean): void;
  resetPlatformData(platformId: PlatformId): Promise<PlatformDataOutcome | UnknownPlatform>;
  exportPlatformData(
    platformId: PlatformId,
    passphrase: string,
  ): Promise<PlatformDataOutcome | UnknownPlatform>;
  importPlatformData(
    platformId: PlatformId,
    passphrase: string,
  ): Promise<PlatformDataOutcome | UnknownPlatform>;
  checkForUpdates(): void;
  downloadUpdate(): void;
  restartToUpdate(): void;
  setUpdateAutomatically(automatically: boolean): void;
  setResumeWhereLeftOff(resumes: boolean): void;
  setSignOutOnQuit(platformId: PlatformId, signsOut: boolean): void;
  setLockVmux(locked: boolean): Promise<string | null>;
  closeOverlay(): void;
  togglePictureInPicture(): void;
};
