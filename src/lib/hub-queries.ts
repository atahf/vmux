import { type QueryClient, queryOptions } from "@tanstack/react-query";

import type { HubState, PlatformIcons } from "@/lib/ipc";

const HUB_STATE_KEY = ["hub-state"] as const;
const ICONS_KEY = ["platform-icons"] as const;
const NO_ICONS: PlatformIcons = {};

const ASKED_ONCE_THEN_KEPT_CURRENT_BY_PUSHES = {
  staleTime: Number.POSITIVE_INFINITY,
  gcTime: Number.POSITIVE_INFINITY,
};

export const hubStateQuery = queryOptions({
  queryKey: HUB_STATE_KEY,
  queryFn: async ({ client }): Promise<HubState> => {
    const asked = await window.hub.getState();
    const pushedWhileAsking = client.getQueryData<HubState>(HUB_STATE_KEY);
    const state = pushedWhileAsking ?? asked;
    if (!state) throw new Error("the main process did not recognise this page as a hub page");
    return state;
  },
  ...ASKED_ONCE_THEN_KEPT_CURRENT_BY_PUSHES,
});

export const platformIconsQuery = queryOptions({
  queryKey: ICONS_KEY,
  queryFn: async ({ client }): Promise<PlatformIcons> => {
    const asked = await window.hub.getIcons();
    const pushedWhileAsking = client.getQueryData<PlatformIcons>(ICONS_KEY);
    return pushedWhileAsking ?? asked ?? NO_ICONS;
  },
  ...ASKED_ONCE_THEN_KEPT_CURRENT_BY_PUSHES,
});

export function keepHubQueriesUpToDate(queryClient: QueryClient): void {
  window.hub.onState((state) => queryClient.setQueryData(HUB_STATE_KEY, state));
  window.hub.onIcons((icons) => queryClient.setQueryData(ICONS_KEY, icons));
}
