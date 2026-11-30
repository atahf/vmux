import { createFileRoute } from "@tanstack/react-router";

import { AddPlatformDialog } from "@/components/add-platform/AddPlatformDialog";

export const Route = createFileRoute("/overlay/add-platform")({ component: AddPlatformDialog });
