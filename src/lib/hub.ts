import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";

import type { HubApi, HubState, PlatformIcons } from "@/lib/ipc";

const HUB_EVENTS = {
  state: "hub:state",
  icons: "hub:icons",
  route: "hub:route",
} as const;

const OVERLAY_PAGE = "overlay";

function tell(command: string, args?: Record<string, unknown>): void {
  invoke(command, args).catch((error: unknown) => console.error(`[hub] ${command}:`, error));
}

export async function connectToTheHub(): Promise<HubApi> {
  const webview = getCurrentWebview();
  const subscribe =
    <T>(event: string) =>
    (callback: (value: T) => void) => {
      const stopping = webview.listen<T>(event, ({ payload }) => callback(payload));
      return () => {
        void stopping.then((stop) => stop());
      };
    };

  if (webview.label === OVERLAY_PAGE) {
    await webview.listen<string>(HUB_EVENTS.route, ({ payload }) => {
      if (location.hash.slice(1) !== payload) location.hash = payload;
    });
    window.addEventListener("hashchange", () =>
      tell("route_changed", { route: location.hash.slice(1) }),
    );
  }

  return {
    getState: () => invoke<HubState>("get_state"),
    getIcons: () => invoke<PlatformIcons>("get_icons"),
    onState: subscribe<HubState>(HUB_EVENTS.state),
    onIcons: subscribe<PlatformIcons>(HUB_EVENTS.icons),
    select: (id) => tell("select", { id }),
    navigate: (action) => tell("navigate", { action }),
    answerResume: (accept) => tell("answer_resume", { accept }),
    addPlatform: (home, id) => invoke("add_platform", { home, id }),
    renamePlatform: (platformId, name) => tell("rename_platform", { platformId, name }),
    removePlatform: (platformId) => invoke("remove_platform", { platformId }),
    setPlatformOrder: (order) => tell("set_platform_order", { order }),
    setPlatformShown: (platformId, shown) => tell("set_platform_shown", { platformId, shown }),
    resetPlatformData: (platformId) => invoke("reset_platform_data", { platformId }),
    exportPlatformData: (platformId, passphrase) =>
      invoke("export_platform_data", { platformId, passphrase }),
    importPlatformData: (platformId, passphrase) =>
      invoke("import_platform_data", { platformId, passphrase }),
    checkForUpdates: () => tell("check_for_updates"),
    downloadUpdate: () => tell("download_update"),
    restartToUpdate: () => tell("restart_to_update"),
    setUpdateAutomatically: (automatically) => tell("set_update_automatically", { automatically }),
    setResumeWhereLeftOff: (resumes) => tell("set_resume_where_left_off", { resumes }),
    setSignOutOnQuit: (platformId, signsOut) =>
      tell("set_sign_out_on_quit", { platformId, signsOut }),
    setLockVmux: (locked) => invoke<string | null>("set_lock_vmux", { locked }),
    closeOverlay: () => tell("close_overlay"),
    togglePictureInPicture: () => tell("toggle_picture_in_picture"),
  };
}
