import { useState } from "react";

import { Icon, type IconId } from "@/components/Icon";
import { PlatformTile } from "@/components/sidebar/PlatformTile";
import { TILE } from "@/components/sidebar/tiles";
import { VirtualList } from "@/components/VirtualList";
import { useDragToReorder } from "@/hooks/useDragToReorder";
import { useHubState } from "@/hooks/useHubState";
import { useShownPlatforms } from "@/hooks/useShownPlatforms";
import type { NavAction } from "@/lib/bindings";
import { SIDEBAR_TILE_SIZE } from "@/lib/chrome-size";
import { classes } from "@/lib/classes";
import { send } from "@/lib/hub";
import { ADD_PLATFORM_VIEW_ID, LAUNCHPAD_VIEW_ID, SETTINGS_VIEW_ID } from "@/lib/overlay";
import { shortcutsFor, shortcutText } from "@/lib/shortcuts";

const TILE_GAP = 8;
const CONTROL =
  "grid h-8 w-9 cursor-pointer place-items-center rounded-lg text-muted transition-[background] duration-120 ease-[ease] [--icon-size:16px] enabled:hover:bg-tile enabled:hover:text-text disabled:cursor-default disabled:opacity-35 aria-current:bg-tile aria-current:text-text";

const CONTROLS: { action: NavAction; label: string; icon: IconId }[] = [
  { action: "back", label: "Back", icon: "arrow--left" },
  { action: "forward", label: "Forward", icon: "arrow--right" },
  { action: "reload", label: "Reload", icon: "restart" },
  { action: "home", label: "Platform home", icon: "home" },
];

export function Sidebar() {
  const state = useHubState();
  const unavailable: Record<NavAction, boolean> = {
    back: !state.canGoBack,
    forward: !state.canGoForward,
    reload: !state.activeId,
    home: !state.activeId,
  };
  const [platformsScroller, setPlatformsScroller] = useState<HTMLElement | null>(null);
  const { shown, dragged, tileDragProps } = useDragToReorder(
    useShownPlatforms(),
    platformsScroller,
  );
  const os = state.window.os;
  const shortcuts = shortcutsFor(os);
  const withShortcut = (label: string, accelerator: string) =>
    `${label} (${shortcutText(accelerator, os)})`;

  return (
    <div className="flex h-full flex-col items-center gap-1 overflow-hidden py-(--edge-gap) font-sans text-[15px]/none font-semibold select-none">
      <nav
        ref={setPlatformsScroller}
        className="min-h-0 w-full flex-1 overflow-y-auto py-1 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
        aria-label="Platforms"
      >
        <VirtualList
          items={shown}
          itemKey={({ id }) => id}
          estimatedItemHeight={SIDEBAR_TILE_SIZE}
          gap={TILE_GAP}
          scrollElement={platformsScroller}
          itemClassName="flex justify-center"
        >
          {(platform) => (
            <PlatformTile
              platform={platform}
              current={platform.id === state.activeId}
              inPictureInPicture={platform.id === state.pictureInPictureId}
              dragging={platform.id === dragged}
              dragProps={tileDragProps(platform.id)}
            />
          )}
        </VirtualList>
        <div className="flex justify-center" style={{ marginTop: shown.length > 0 ? TILE_GAP : 0 }}>
          <button
            type="button"
            className={classes(
              TILE,
              "text-muted shadow-[inset_0_0_0_1.5px_var(--color-tile-hover)] hover:text-text aria-current:text-text",
            )}
            title={withShortcut("Add platform", shortcuts.addPlatform)}
            aria-label="Add platform"
            aria-current={state.overlay === ADD_PLATFORM_VIEW_ID}
            onClick={() => send({ type: "select", id: ADD_PLATFORM_VIEW_ID })}
          >
            <Icon id="add" className="[--icon-size:20px]" />
          </button>
        </div>
      </nav>
      <div className="flex flex-col items-center gap-2" aria-label="Navigation">
        {CONTROLS.map(({ action, label, icon }) => (
          <button
            key={action}
            type="button"
            className={CONTROL}
            title={label}
            aria-label={label}
            disabled={unavailable[action]}
            onClick={() => send({ type: "navigate", action })}
          >
            <Icon id={icon} />
          </button>
        ))}
        <button
          type="button"
          className={CONTROL}
          title={withShortcut("Picture in picture", shortcuts.pictureInPicture)}
          aria-label="Picture in picture"
          aria-current={Boolean(state.pictureInPictureId)}
          disabled={!state.pictureInPictureId && !state.activePlatformShowsAVideo}
          onClick={() => send({ type: "togglePictureInPicture" })}
        >
          <Icon id="picture-in-picture" />
        </button>
        <button
          type="button"
          className={CONTROL}
          title={withShortcut("Launchpad", shortcuts.launchpad)}
          aria-label="Launchpad"
          aria-current={state.overlay === LAUNCHPAD_VIEW_ID}
          onClick={() => send({ type: "select", id: LAUNCHPAD_VIEW_ID })}
        >
          <Icon id="grid" />
        </button>
        <button
          type="button"
          className={CONTROL}
          title={withShortcut("Settings", shortcuts.settings)}
          aria-label="Settings"
          aria-current={state.overlay === SETTINGS_VIEW_ID}
          onClick={() => send({ type: "select", id: SETTINGS_VIEW_ID })}
        >
          <Icon id="settings" />
        </button>
      </div>
    </div>
  );
}
