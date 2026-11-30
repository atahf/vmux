import { useSuspenseQuery } from "@tanstack/react-query";

import { hubStateQuery } from "@/lib/hub-queries";
import type { HubState } from "@/lib/ipc";

export function useHubState(): HubState {
  return useSuspenseQuery(hubStateQuery).data;
}
