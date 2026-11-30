import { createHashHistory, createRouter } from "@tanstack/react-router";

import { queryClient } from "@/lib/queryClient";
import { routeTree } from "@/routeTree.gen";

const historyThatWorksFromAFileAndFromTheDevServer = createHashHistory();

export const router = createRouter({
  routeTree,
  history: historyThatWorksFromAFileAndFromTheDevServer,
  context: { queryClient },
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
