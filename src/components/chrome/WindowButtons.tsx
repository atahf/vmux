import { getCurrentWindow } from "@tauri-apps/api/window";

import { useHubState } from "@/hooks/useHubState";
import { classes } from "@/lib/classes";

const GLYPHS = {
  minimize: "",
  maximize: "",
  restore: "",
  close: "",
} as const;

const BUTTON =
  "grid h-full w-[46px] place-items-center font-[Segoe_Fluent_Icons,Segoe_MDL2_Assets] text-[10px] text-text transition-colors duration-100 outline-none";

export function WindowButtons({ className }: { className?: string }) {
  const { os, focused, maximized } = useHubState().window;
  if (os !== "windows") return null;
  const window = getCurrentWindow();
  const report = (doing: Promise<void>) =>
    doing.catch((error: unknown) => console.error("[window]", error));

  return (
    <div className={classes("flex", !focused && "opacity-55", className)} aria-label="Window">
      <button
        type="button"
        className={classes(
          BUTTON,
          "hover:bg-[rgb(255_255_255/8%)] active:bg-[rgb(255_255_255/5%)]",
        )}
        aria-label="Minimize"
        tabIndex={-1}
        onClick={() => report(window.minimize())}
      >
        {GLYPHS.minimize}
      </button>
      <button
        type="button"
        className={classes(
          BUTTON,
          "hover:bg-[rgb(255_255_255/8%)] active:bg-[rgb(255_255_255/5%)]",
        )}
        aria-label={maximized ? "Restore" : "Maximize"}
        tabIndex={-1}
        onClick={() => report(window.toggleMaximize())}
      >
        {maximized ? GLYPHS.restore : GLYPHS.maximize}
      </button>
      <button
        type="button"
        className={classes(
          BUTTON,
          "hover:bg-[#c42b1c] hover:text-[#fff] active:bg-[#b0281a] active:text-[#fff]",
        )}
        aria-label="Close"
        tabIndex={-1}
        onClick={() => report(window.close())}
      >
        {GLYPHS.close}
      </button>
    </div>
  );
}
