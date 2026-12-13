import { type CSSProperties, useState } from "react";

import { TILE } from "@/components/sidebar/tiles";
import type { TileDragProps } from "@/hooks/useDragToReorder";
import { commands } from "@/lib/bindings.gen";
import { classes } from "@/lib/classes";
import { tell } from "@/lib/hub";
import type { ShownPlatform } from "@/lib/platforms";

const MARKER =
  "before:absolute before:top-1/2 before:-left-2.5 before:h-0 before:w-1 before:-translate-y-1/2 before:rounded-r-sm before:bg-[var(--accent,var(--color-muted))] before:transition-[height] before:duration-120 before:ease-[ease] hover:before:h-3.5 aria-current:before:h-7";

type Props = {
  platform: ShownPlatform;
  current: boolean;
  inPictureInPicture: boolean;
  dragging: boolean;
  dragProps: TileDragProps;
};

export function PlatformTile({
  platform,
  current,
  inPictureInPicture,
  dragging,
  dragProps,
}: Props) {
  const [brokenIcon, setBrokenIcon] = useState<string | null>(null);
  const icon = platform.icon !== brokenIcon ? platform.icon : null;

  return (
    <button
      type="button"
      className={classes("group bg-tile", TILE, MARKER, dragging && "opacity-40")}
      title={platform.distinctName}
      aria-label={platform.distinctName}
      aria-current={current}
      style={{ "--accent": platform.color } as CSSProperties}
      onClick={() => tell(commands.select(platform.id))}
      {...dragProps}
    >
      {icon ? (
        <img
          className="pointer-events-none size-[26px] rounded-[5px] object-contain opacity-80 transition-opacity duration-120 ease-[ease] group-hover:opacity-100 group-aria-current:opacity-100"
          src={icon}
          alt=""
          draggable={false}
          onError={() => setBrokenIcon(icon)}
        />
      ) : (
        platform.short
      )}
      {inPictureInPicture && (
        <span
          className="absolute -right-0.5 -bottom-0.5 size-2.5 rounded-full border-2 border-bg bg-[var(--accent,var(--color-text))]"
          title="Playing in picture in picture"
        />
      )}
    </button>
  );
}
