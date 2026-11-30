import { useMemo } from "react";

import { useHubState } from "@/hooks/useHubState";
import { usePlatformIcons } from "@/hooks/usePlatformIcons";
import type { Platform } from "@/lib/platform";
import { visibleOnly } from "@/lib/platform-visibility";
import { type ShownPlatform, shownPlatforms } from "@/lib/platforms";

const SEPARATOR = "\n";

function idsOf(joined: string): string[] {
  return joined === "" ? [] : joined.split(SEPARATOR);
}

export function useEveryPlatform(): ShownPlatform[] {
  const asSent = JSON.stringify(useHubState().platforms);
  const icons = usePlatformIcons();
  return useMemo(() => {
    const platforms = JSON.parse(asSent) as Platform[];
    return shownPlatforms(platforms, icons);
  }, [asSent, icons]);
}

export function useHiddenPlatformIds(): string[] {
  const hidden = useHubState().hiddenPlatformIds.join(SEPARATOR);
  return useMemo(() => idsOf(hidden), [hidden]);
}

export function useSignOutOnQuitPlatformIds(): string[] {
  const signingOut = useHubState().signOutOnQuitPlatformIds.join(SEPARATOR);
  return useMemo(() => idsOf(signingOut), [signingOut]);
}

export function useShownPlatforms(): ShownPlatform[] {
  const every = useEveryPlatform();
  const hidden = useHiddenPlatformIds();
  return useMemo(() => visibleOnly(every, hidden), [every, hidden]);
}

export function usePlatformIds(): string[] {
  const ids = useHubState()
    .platforms.map(({ id }) => id)
    .join(SEPARATOR);
  return useMemo(() => idsOf(ids), [ids]);
}
