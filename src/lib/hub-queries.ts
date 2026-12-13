import { type QueryClient, queryOptions } from "@tanstack/react-query";

import { commands, type HubState } from "@/lib/bindings.gen";
import { onIcons, onState, type PlatformIcons } from "@/lib/hub";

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
    const asked = await commands.getState();
    const pushedWhileAsking = client.getQueryData<HubState>(HUB_STATE_KEY);
    const state = pushedWhileAsking ?? asked;
    if (!state) throw new Error("the hub did not recognise this page");
    return state;
  },
  ...ASKED_ONCE_THEN_KEPT_CURRENT_BY_PUSHES,
});

export const platformIconsQuery = queryOptions({
  queryKey: ICONS_KEY,
  queryFn: async ({ client }): Promise<PlatformIcons> => {
    const asked = await commands.getIcons();
    const pushedWhileAsking = client.getQueryData<PlatformIcons>(ICONS_KEY);
    return pushedWhileAsking ?? asked ?? NO_ICONS;
  },
  ...ASKED_ONCE_THEN_KEPT_CURRENT_BY_PUSHES,
});

export function keepHubQueriesUpToDate(queryClient: QueryClient): void {
  onState((state) => queryClient.setQueryData(HUB_STATE_KEY, state));
  onIcons((icons) => queryClient.setQueryData(ICONS_KEY, icons));
}
