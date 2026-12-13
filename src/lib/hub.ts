import { getCurrentWebview } from "@tauri-apps/api/webview";

import {
  commands,
  events,
  type HubAction,
  type HubIconsEvent,
  type HubState,
  type PlatformDataAction,
} from "@/lib/bindings";

export type PlatformIcons = HubIconsEvent;

const OVERLAY_PAGE = "overlay";

export function send(action: HubAction): void {
  commands.hubAction(action).catch((error: unknown) => {
    console.error(`[hub] ${action.type}:`, error);
  });
}

export const getState = (): Promise<HubState> => commands.getState();
export const getIcons = (): Promise<PlatformIcons> => commands.getIcons();
export const addPlatform = (home: string, id: string) => commands.addPlatform(home, id);
export const platformData = (action: PlatformDataAction) => commands.platformData(action);
export const setLockVmux = (locked: boolean) => commands.setLockVmux(locked);

export function onState(callback: (state: HubState) => void): () => void {
  const stopping = events.hubState(getCurrentWebview()).listen(({ payload }) => callback(payload));
  return () => {
    void stopping.then((stop) => stop());
  };
}

export function onIcons(callback: (icons: PlatformIcons) => void): () => void {
  const stopping = events.hubIcons(getCurrentWebview()).listen(({ payload }) => callback(payload));
  return () => {
    void stopping.then((stop) => stop());
  };
}

export async function connectOverlayRoute(): Promise<void> {
  const webview = getCurrentWebview();
  if (webview.label !== OVERLAY_PAGE) return;
  await events.hubRoute(webview).listen(({ payload }) => {
    if (location.hash.slice(1) !== payload) location.hash = payload;
  });
  window.addEventListener("hashchange", () =>
    send({ type: "routeChanged", route: location.hash.slice(1) }),
  );
}
