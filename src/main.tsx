import "@/styles.css";
import { QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { connectToTheHub } from "@/lib/hub";
import { keepHubQueriesUpToDate } from "@/lib/hub-queries";
import { queryClient } from "@/lib/queryClient";
import { router } from "@/router";

const root = document.getElementById("root");
if (!root) throw new Error("missing #root");

window.hub = await connectToTheHub();
keepHubQueriesUpToDate(queryClient);

createRoot(root).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  </StrictMode>,
);
