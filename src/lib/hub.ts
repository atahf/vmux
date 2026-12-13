import { getCurrentWebview } from "@tauri-apps/api/webview";

import { commands, events, type HubIconsEvent, type HubState } from "@/lib/bindings.gen";

export type PlatformIcons = HubIconsEvent;

const OVERLAY_PAGE = "overlay";

export function tell(call: Promise<void>): void {
  call.catch((error: unknown) => console.error("[hub]", error));
}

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
  window.addEventListener("hashchange", () => tell(commands.routeChanged(location.hash.slice(1))));
}
