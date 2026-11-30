import { useSuspenseQuery } from "@tanstack/react-query";

import { platformIconsQuery } from "@/lib/hub-queries";
import type { PlatformIcons } from "@/lib/ipc";

export function usePlatformIcons(): PlatformIcons {
  return useSuspenseQuery(platformIconsQuery).data;
}
