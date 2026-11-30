import type { QueryClient } from "@tanstack/react-query";
import { createRootRouteWithContext, Outlet } from "@tanstack/react-router";

import { hubStateQuery, platformIconsQuery } from "@/lib/hub-queries";

export const Route = createRootRouteWithContext<{ queryClient: QueryClient }>()({
  loader: ({ context: { queryClient } }) =>
    Promise.all([
      queryClient.ensureQueryData(hubStateQuery),
      queryClient.ensureQueryData(platformIconsQuery),
    ]),
  component: Outlet,
  notFoundComponent: () => null,
});
