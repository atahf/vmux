import { isOverlayPage, type PlatformId } from "@/lib/ipc";

export type Platform = {
  readonly id: PlatformId;
  readonly name: string;
  readonly home: string;
};

export const MAX_PLATFORM_ID_LENGTH = 40;
export const MAX_PLATFORM_NAME_LENGTH = 60;

const LOWERCASE_LETTERS_DIGITS_AND_INNER_DASHES = /^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$/;

export function platformIdProblem(id: string, takenIds: readonly string[]): string | undefined {
  if (id === "") return "Enter an id.";
  if (id.length > MAX_PLATFORM_ID_LENGTH) {
    return `Keep the id to ${MAX_PLATFORM_ID_LENGTH} characters.`;
  }
  if (!LOWERCASE_LETTERS_DIGITS_AND_INNER_DASHES.test(id)) {
    return "Use lowercase letters, digits and dashes, starting and ending with a letter or digit.";
  }
  if (isOverlayPage(id)) return `“${id}” is taken by vmux itself.`;
  if (takenIds.includes(id)) return `Another platform already uses “${id}”.`;
  return undefined;
}

const HOSTS_VMUX_SERVES_ITS_OWN_PAGES_ON = new Set(["tauri.localhost", "ipc.localhost"]);

function isOneOfVmuxsOwnAddresses(url: URL): boolean {
  return HOSTS_VMUX_SERVES_ITS_OWN_PAGES_ON.has(url.hostname.replace(/\.$/, ""));
}

export function homeUrlFrom(typed: string): string | undefined {
  const trimmed = typed.trim();
  if (trimmed === "") return undefined;
  const hasScheme = /^[a-z][a-z\d+.-]*:/i.test(trimmed);
  let parsed: URL;
  try {
    parsed = new URL(hasScheme ? trimmed : `https://${trimmed}`);
  } catch {
    return undefined;
  }
  const isWebPage = parsed.protocol === "https:" || parsed.protocol === "http:";
  const hasAHostThatCanBeReached = parsed.hostname.includes(".") || parsed.hostname === "localhost";
  if (
    !isWebPage ||
    !hasAHostThatCanBeReached ||
    parsed.username ||
    parsed.password ||
    isOneOfVmuxsOwnAddresses(parsed)
  ) {
    return undefined;
  }
  parsed.hash = "";
  return parsed.href;
}

const SECOND_LEVEL_LABELS_UNDER_A_COUNTRY = new Set(["co", "com", "net", "org", "gov", "ac"]);

function siteLabelOf(url: string): string | undefined {
  let hostname: string;
  try {
    hostname = new URL(url).hostname;
  } catch {
    return undefined;
  }
  const labels = hostname.split(".").filter(Boolean);
  if (labels.length <= 1) return labels[0];
  const secondToLast = labels.at(-2) ?? "";
  const isUnderACountrysSecondLevel =
    labels.length >= 3 &&
    (labels.at(-1)?.length ?? 0) === 2 &&
    SECOND_LEVEL_LABELS_UNDER_A_COUNTRY.has(secondToLast);
  return isUnderACountrysSecondLevel ? labels.at(-3) : secondToLast;
}

function asIdPart(text: string): string {
  return text
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, MAX_PLATFORM_ID_LENGTH - 3)
    .replace(/-+$/, "");
}

export function suggestedPlatformId(url: string, takenIds: readonly string[]): string {
  const base = asIdPart(siteLabelOf(url) ?? "") || "platform";
  const isFree = (id: string) => platformIdProblem(id, takenIds) === undefined;
  if (isFree(base)) return base;
  for (let copy = 2; ; copy++) {
    const id = `${base}-${copy}`;
    if (isFree(id)) return id;
  }
}

export function platformInitial(platform: Pick<Platform, "name">): string {
  const [first] = new Intl.Segmenter().segment(platform.name.trim());
  return first?.segment.toUpperCase() ?? "?";
}

const HUES_THAT_STAY_READABLE_ON_DARK_TILES = 360;

export function siteAccent(home: string): string {
  const label = siteLabelOf(home) ?? home;
  let hash = 0;
  for (const char of label) hash = (hash * 31 + (char.codePointAt(0) ?? 0)) >>> 0;
  return `hsl(${hash % HUES_THAT_STAY_READABLE_ON_DARK_TILES} 70% 55%)`;
}

export function distinctPlatformName(platform: Platform, every: readonly Platform[]): string {
  const sharesItsName = every.some(
    (other) => other.id !== platform.id && other.name === platform.name,
  );
  return sharesItsName ? `${platform.name} (${platform.id})` : platform.name;
}
