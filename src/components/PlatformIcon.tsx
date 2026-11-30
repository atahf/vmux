import { classes } from "@/lib/classes";
import type { ShownPlatformUnlessTheHubDroppedIt } from "@/lib/platforms";

type Size = "small" | "regular" | "large";

const SIZES: Record<Size, string> = {
  small: "size-4 rounded-[3px] text-[11px]",
  regular: "size-4.5 rounded-sm text-[11px]",
  large: "size-9 rounded-lg text-[22px]",
};

type Props = {
  platform: ShownPlatformUnlessTheHubDroppedIt;
  size?: Size;
  decorative?: boolean;
};

export function PlatformIcon({ platform, size = "regular", decorative = false }: Props) {
  const className = classes(
    "grid flex-none place-items-center object-contain font-bold",
    SIZES[size],
  );
  const name = platform?.name ?? "";
  if (platform?.icon) {
    return (
      <img
        className={className}
        src={platform.icon}
        alt={decorative ? "" : name}
        title={decorative ? undefined : name}
        aria-hidden={decorative || undefined}
      />
    );
  }
  return (
    <span
      className={className}
      title={decorative ? undefined : name}
      aria-hidden={decorative || undefined}
    >
      {platform?.short ?? "?"}
    </span>
  );
}
