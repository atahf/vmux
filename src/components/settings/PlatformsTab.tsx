import { useMemo, useState } from "react";

import { ActionButton } from "@/components/ActionButton";
import { Icon } from "@/components/Icon";
import { PlatformRow } from "@/components/settings/PlatformRow";
import { SettingsGroup, SettingsRow } from "@/components/settings/SettingsGroup";
import { Switch } from "@/components/Switch";
import { VirtualList } from "@/components/VirtualList";
import { useSettingsScroller } from "@/hooks/useSettingsScroller";
import {
  useEveryPlatform,
  useHiddenPlatformIds,
  useSignOutOnQuitPlatformIds,
} from "@/hooks/useShownPlatforms";
import type { HubState } from "@/lib/bindings";
import { send } from "@/lib/hub";
import { ADD_PLATFORM_VIEW_ID } from "@/lib/overlay";

const ROW_HEIGHT = 54;
const ROW_GAP = 8;

type Props = {
  state: HubState;
};

export function PlatformsTab({ state }: Props) {
  const scroller = useSettingsScroller();
  const platforms = useEveryPlatform();
  const hiddenIds = useHiddenPlatformIds();
  const signOutOnQuitIds = useSignOutOnQuitPlatformIds();
  const [expandedId, setExpandedId] = useState<string | null>(null);

  const positionAmongShown = useMemo(() => {
    const hidden = new Set(hiddenIds);
    const positions = new Map<string, number>();
    for (const { id } of platforms) {
      if (!hidden.has(id)) positions.set(id, positions.size + 1);
    }
    return positions;
  }, [platforms, hiddenIds]);

  const move = (from: number, to: number): void => {
    const order = platforms.map(({ id }) => id);
    const [moved] = order.splice(from, 1);
    if (moved === undefined) return;
    order.splice(to, 0, moved);
    send({ type: "setPlatformOrder", order });
  };

  return (
    <>
      <SettingsGroup>
        <SettingsRow
          title="Resume where you left off"
          description={
            state.resumesWhereLeftOff
              ? "vmux remembers the last page of each platform and offers to go back to it."
              : "vmux keeps no record of the pages you visit and always starts on the home page."
          }
          control={
            <Switch
              on={state.resumesWhereLeftOff}
              label="Resume where you left off"
              onChange={(resumes) => send({ type: "setResumeWhereLeftOff", resumes })}
            />
          }
        />
      </SettingsGroup>
      <SettingsGroup
        title="Order, visibility and sign-in"
        action={
          <ActionButton
            look="plain"
            onClick={() => send({ type: "select", id: ADD_PLATFORM_VIEW_ID })}
          >
            <Icon id="add" />
            Add platform
          </ActionButton>
        }
        description="The order here is the order in the sidebar, Launchpad and the shortcuts. You can also drag tiles in the sidebar. A hidden platform stays signed in and keeps its place. Open a platform to manage its sign-in."
        rowsAreTheirOwnCards
      >
        {platforms.length === 0 ? (
          <p className="px-1 py-4 text-[13px] text-muted">
            No platforms yet. Add one with Add platform.
          </p>
        ) : (
          <VirtualList
            items={platforms}
            itemKey={({ id }) => id}
            estimatedItemHeight={ROW_HEIGHT}
            gap={ROW_GAP}
            scrollElement={scroller}
            ordered
          >
            {(platform, index) => {
              const position = positionAmongShown.get(platform.id);
              return (
                <PlatformRow
                  platform={platform}
                  shortcutPosition={position}
                  shown={position !== undefined}
                  isFirst={index === 0}
                  isLast={index === platforms.length - 1}
                  os={state.window.os}
                  expanded={expandedId === platform.id}
                  onToggle={() => setExpandedId(expandedId === platform.id ? null : platform.id)}
                  onShownChange={(shown) =>
                    send({ type: "setPlatformShown", platformId: platform.id, shown })
                  }
                  signsOutOnQuit={signOutOnQuitIds.includes(platform.id)}
                  onSignsOutOnQuitChange={(signsOut) =>
                    send({ type: "setSignOutOnQuit", platformId: platform.id, signsOut })
                  }
                  onMoveUp={() => move(index, index - 1)}
                  onMoveDown={() => move(index, index + 1)}
                />
              );
            }}
          </VirtualList>
        )}
      </SettingsGroup>
    </>
  );
}
