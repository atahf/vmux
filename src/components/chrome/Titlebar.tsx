import type { CSSProperties } from "react";

import { WindowButtons } from "@/components/chrome/WindowButtons";
import { useHubState } from "@/hooks/useHubState";
import type { Os, PageAddress } from "@/lib/bindings.gen";
import { classes } from "@/lib/classes";
import { distinctPlatformName } from "@/lib/platform";

const WINDOWS_CAPTION_BUTTONS_WIDTH_WHEN_UNREPORTED = "138px";

const CENTRED_AND_CLEAR_OF_THE_WINDOW_BUTTONS: Record<Os, string> = {
  mac: "px-[84px]",
  windows:
    "px-[max(calc(env(titlebar-area-x,0px)_+_12px),calc(100vw_-_env(titlebar-area-x,0px)_-_env(titlebar-area-width,calc(100vw_-_var(--caption-buttons-width)))_+_12px))]",
};

function addressShown({ host, secure }: PageAddress): string {
  return secure ? host : `Not secure: ${host}`;
}

export function Titlebar() {
  const state = useHubState();
  const active = state.platforms.find(({ id }) => id === state.activeId);
  const title = active ? distinctPlatformName(active, state.platforms) : "";
  const address = active ? state.activePageAddress : null;
  const sizes = { "--caption-buttons-width": WINDOWS_CAPTION_BUTTONS_WIDTH_WHEN_UNREPORTED };

  return (
    <div className="relative size-full">
      <header
        className={classes(
          "flex size-full items-center justify-center overflow-hidden font-sans text-[12px]/none font-medium select-none",
          CENTRED_AND_CLEAR_OF_THE_WINDOW_BUTTONS[state.window.os],
        )}
        style={sizes as CSSProperties}
        data-tauri-drag-region="deep"
        aria-label="vmux title bar"
      >
        <span
          className={classes(
            "flex min-w-0 items-center gap-1.5 text-muted transition-opacity duration-120 ease-[ease]",
            !state.window.focused && "opacity-55",
          )}
        >
          <span className="min-w-0 shrink-0 truncate" title={title}>
            {title}
          </span>
          {address && (
            <span
              className={classes("min-w-0 truncate", !address.secure && "text-warn")}
              title={addressShown(address)}
            >
              <span aria-hidden="true">· </span>
              {addressShown(address)}
            </span>
          )}
        </span>
      </header>
      <WindowButtons className="absolute inset-y-0 right-0" />
    </div>
  );
}
