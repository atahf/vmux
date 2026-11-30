import type { HubApi } from "@/lib/ipc";

declare global {
  interface Window {
    hub: HubApi;
  }
}
