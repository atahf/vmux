import type { PlatformIcons } from "@/lib/ipc";
import { distinctPlatformName, type Platform, platformInitial, siteAccent } from "@/lib/platform";

export type ShownPlatform = Platform & {
  readonly distinctName: string;
  readonly icon: string | null;
  readonly short: string;
  readonly color: string;
};

export type ShownPlatformUnlessTheHubDroppedIt = ShownPlatform | undefined;

function shown(
  platform: Platform,
  icons: PlatformIcons,
  every: readonly Platform[],
): ShownPlatform {
  return {
    ...platform,
    distinctName: distinctPlatformName(platform, every),
    icon: icons[platform.id] ?? null,
    short: platformInitial(platform),
    color: siteAccent(platform.home),
  };
}

export function shownPlatforms(
  platforms: readonly Platform[],
  icons: PlatformIcons,
): ShownPlatform[] {
  return platforms.map((platform) => shown(platform, icons, platforms));
}

export function findShownPlatform(
  platforms: readonly Platform[],
  icons: PlatformIcons,
  id: string,
): ShownPlatformUnlessTheHubDroppedIt {
  const platform = platforms.find((each) => each.id === id);
  return platform && shown(platform, icons, platforms);
}
