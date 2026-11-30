import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/overlay/")({ component: NothingOpen });

function NothingOpen() {
  return null;
}
