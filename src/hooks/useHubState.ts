import { useSuspenseQuery } from "@tanstack/react-query";

import type { HubState } from "@/lib/bindings.gen";
import { hubStateQuery } from "@/lib/hub-queries";

export function useHubState(): HubState {
  return useSuspenseQuery(hubStateQuery).data;
}
