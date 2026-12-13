import { useSuspenseQuery } from "@tanstack/react-query";

import type { PlatformIcons } from "@/lib/hub";
import { platformIconsQuery } from "@/lib/hub-queries";

export function usePlatformIcons(): PlatformIcons {
  return useSuspenseQuery(platformIconsQuery).data;
}
