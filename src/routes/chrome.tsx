import { createFileRoute } from "@tanstack/react-router";
import type { CSSProperties } from "react";

import { NoPlatformOpen } from "@/components/chrome/NoPlatformOpen";
import { Titlebar } from "@/components/chrome/Titlebar";
import { Sidebar } from "@/components/sidebar/Sidebar";
import { useHubState } from "@/hooks/useHubState";
import { EDGE_GAP, SIDEBAR_TILE_CORNER_RADIUS, SIDEBAR_WIDTH } from "@/lib/chrome-size";

export const Route = createFileRoute("/chrome")({ component: Chrome });

function Chrome() {
  const state = useHubState();
  const sizes = {
    "--titlebar-height": `${state.window.titlebarHeight}px`,
    "--sidebar-width": `${SIDEBAR_WIDTH}px`,
    "--edge-gap": `${EDGE_GAP}px`,
    "--content-corner-radius": `${SIDEBAR_TILE_CORNER_RADIUS}px`,
  };

  return (
    <div
      className="grid h-full bg-bg grid-cols-[var(--sidebar-width)_minmax(0,1fr)] grid-rows-[var(--titlebar-height)_minmax(0,1fr)]"
      style={sizes as CSSProperties}
    >
      <title>vmux</title>
      <div className="col-span-full min-w-0 overflow-hidden">
        <Titlebar />
      </div>
      <div className="col-1 row-2 min-h-0">
        <Sidebar />
      </div>
      {state.activeId === null && (
        <main className="col-2 row-2 my-(--edge-gap) mr-(--edge-gap) grid min-h-0 min-w-0 place-items-center rounded-(--content-corner-radius) bg-panel p-6">
          <NoPlatformOpen />
        </main>
      )}
    </div>
  );
}
