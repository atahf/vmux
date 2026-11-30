import type { ComponentProps } from "react";

import { classes } from "@/lib/classes";

type Look = "filled" | "plain" | "danger";

type Props = ComponentProps<"button"> & {
  look?: Look;
};

const LOOKS: Record<Look, string> = {
  filled: "border-line bg-tile px-3 enabled:hover:border-line-strong enabled:hover:bg-tile-hover",
  plain: "border-line pr-2.5 pl-[9px] enabled:hover:border-line-strong enabled:hover:bg-tile-hover",
  danger:
    "border-danger-line bg-tile px-3 text-danger enabled:hover:border-danger enabled:hover:bg-danger-tile",
};

export function ActionButton({ look = "filled", className, ...button }: Props) {
  return (
    <button
      type="button"
      className={classes(
        "flex h-8 flex-none cursor-pointer items-center gap-2 rounded-lg border text-[13px] transition-[background-color,border-color] duration-120 ease-[ease] disabled:cursor-default disabled:opacity-45",
        LOOKS[look],
        className,
      )}
      {...button}
    />
  );
}
