import type { CSSProperties } from "react";

import add from "@/assets/icons/piccolo/add.svg";
import arrowLeft from "@/assets/icons/piccolo/arrow--left.svg";
import arrowRight from "@/assets/icons/piccolo/arrow--right.svg";
import chevronDown from "@/assets/icons/piccolo/chevron--down.svg";
import chevronRight from "@/assets/icons/piccolo/chevron--right.svg";
import chevronUp from "@/assets/icons/piccolo/chevron--up.svg";
import close from "@/assets/icons/piccolo/close.svg";
import grid from "@/assets/icons/piccolo/grid.svg";
import home from "@/assets/icons/piccolo/home.svg";
import information from "@/assets/icons/piccolo/information.svg";
import keyboard from "@/assets/icons/piccolo/keyboard.svg";
import launch from "@/assets/icons/piccolo/launch.svg";
import layers from "@/assets/icons/piccolo/layers.svg";
import mediaLibrary from "@/assets/icons/piccolo/media--library.svg";
import pictureInPicture from "@/assets/icons/piccolo/picture-in-picture.svg";
import playCircle from "@/assets/icons/piccolo/play--circle--outline.svg";
import playlist from "@/assets/icons/piccolo/playlist--menu.svg";
import recentlyViewed from "@/assets/icons/piccolo/recently-viewed.svg";
import record from "@/assets/icons/piccolo/record.svg";
import restart from "@/assets/icons/piccolo/restart.svg";
import search from "@/assets/icons/piccolo/search.svg";
import settings from "@/assets/icons/piccolo/settings.svg";
import film from "@/assets/icons/piccolo/skill--film.svg";
import user from "@/assets/icons/piccolo/user.svg";
import { classes } from "@/lib/classes";

const ICON_URLS = {
  add,
  "arrow--left": arrowLeft,
  "arrow--right": arrowRight,
  "chevron--down": chevronDown,
  "chevron--right": chevronRight,
  "chevron--up": chevronUp,
  close,
  grid,
  home,
  information,
  keyboard,
  launch,
  layers,
  "media--library": mediaLibrary,
  "picture-in-picture": pictureInPicture,
  "play--circle--outline": playCircle,
  "playlist--menu": playlist,
  "recently-viewed": recentlyViewed,
  record,
  restart,
  search,
  settings,
  "skill--film": film,
  user,
} as const;

export type IconId = keyof typeof ICON_URLS;

type Props = {
  id: IconId;
  className?: string;
};

const toCurrentColorMask = (url: string): CSSProperties => ({
  maskImage: `url("${url}")`,
  WebkitMaskImage: `url("${url}")`,
});

export function Icon({ id, className }: Props) {
  return (
    <span
      className={classes(
        "inline-block size-[var(--icon-size,18px)] flex-none bg-current align-middle mask-contain mask-center mask-no-repeat",
        className,
      )}
      style={toCurrentColorMask(ICON_URLS[id])}
      aria-hidden="true"
    />
  );
}
