import { createFileRoute, Outlet, useChildMatches } from "@tanstack/react-router";
import { type ComponentType, type KeyboardEvent, useState } from "react";

import { CloseButton } from "@/components/CloseButton";
import { Icon, type IconId } from "@/components/Icon";
import { Overlay, useOverlay } from "@/components/Overlay";
import { AboutTab } from "@/components/settings/AboutTab";
import { PlatformsTab } from "@/components/settings/PlatformsTab";
import { ShortcutsTab } from "@/components/settings/ShortcutsTab";
import { useHubState } from "@/hooks/useHubState";
import { SettingsScrollerContext } from "@/hooks/useSettingsScroller";
import type { HubState } from "@/lib/bindings.gen";
import { isSettingsTab, type SettingsTab } from "@/lib/settings-tabs";

type SettingsSearch = { tab?: SettingsTab };

export const Route = createFileRoute("/overlay/settings")({
  validateSearch: ({ tab }: Record<string, unknown>): SettingsSearch =>
    isSettingsTab(tab) ? { tab } : {},
  component: Settings,
});

type Tab = {
  id: SettingsTab;
  label: string;
  icon: IconId;
  Panel: ComponentType<{ state: HubState }>;
};

const TABS = [
  { id: "platforms", label: "Platforms", icon: "layers", Panel: PlatformsTab },
  { id: "shortcuts", label: "Shortcuts", icon: "keyboard", Panel: ShortcutsTab },
  { id: "about", label: "About", icon: "information", Panel: AboutTab },
] as const satisfies readonly Tab[];

const STEP_OF_EACH_ARROW_KEY: Record<string, number | undefined> = {
  ArrowDown: 1,
  ArrowUp: -1,
};

const tabId = (id: string) => `settings-tab-${id}`;
const panelId = (id: string) => `settings-panel-${id}`;

function Settings() {
  const isUnderAModal = useChildMatches().length > 0;
  const overlay = useOverlay({ underAModal: isUnderAModal });
  const { close } = overlay;
  const state = useHubState();
  const { tab = "platforms" } = Route.useSearch();
  const navigate = Route.useNavigate();
  const [panel, setPanel] = useState<HTMLDivElement | null>(null);
  const shownIndex = Math.max(
    TABS.findIndex(({ id }) => id === tab),
    0,
  );
  const shown = TABS[shownIndex] ?? TABS[0];
  const setShownIndex = (index: number): void => {
    const next = TABS[index]?.id;
    if (next) void navigate({ search: { tab: next }, replace: true });
  };

  const moveWithArrowKeys = (event: KeyboardEvent): void => {
    const step = STEP_OF_EACH_ARROW_KEY[event.key];
    if (step === undefined) return;
    event.preventDefault();
    const next = (shownIndex + step + TABS.length) % TABS.length;
    setShownIndex(next);
    document.getElementById(tabId(TABS[next]?.id ?? ""))?.focus();
  };

  return (
    <>
      <Overlay
        overlay={overlay}
        label="Settings"
        dialogClassName="h-full max-w-[960px] [--dialog-max-height:680px]"
      >
        <title>vmux Settings</title>
        <nav
          className="flex w-[220px] flex-none flex-col border-r border-line bg-panel px-2.5 py-4 max-[860px]:w-[180px]"
          aria-label="Settings sections"
        >
          <h1 className="px-2.5 pt-1 pb-3 text-[12px] font-medium text-muted">Settings</h1>
          <div
            className="flex flex-col gap-0.5"
            role="tablist"
            aria-label="Settings"
            aria-orientation="vertical"
          >
            {TABS.map(({ id, label, icon }, index) => (
              <button
                key={id}
                id={tabId(id)}
                type="button"
                role="tab"
                className="flex h-8 cursor-pointer items-center gap-2.5 rounded-lg px-2.5 text-left text-[13px] text-muted transition-[background-color,color] duration-120 ease-[ease] [--icon-size:16px] hover:bg-tile hover:text-text aria-selected:bg-tile-hover aria-selected:font-medium aria-selected:text-text"
                aria-selected={index === shownIndex}
                aria-controls={panelId(id)}
                tabIndex={index === shownIndex ? 0 : -1}
                onClick={() => setShownIndex(index)}
                onKeyDown={moveWithArrowKeys}
              >
                <Icon id={icon} />
                <span>{label}</span>
              </button>
            ))}
          </div>
        </nav>
        <div className="flex min-w-0 flex-1 flex-col">
          <header className="flex h-12 flex-none items-center gap-3 border-b border-line pr-2 pl-6">
            <p className="flex min-w-0 items-center gap-1.5 text-[13px] text-muted">
              <span>Settings</span>
              <Icon id="chevron--right" className="[--icon-size:12px]" />
              <span className="font-medium text-text" aria-current="page">
                {shown.label}
              </span>
            </p>
            <CloseButton className="ml-auto" label="Close settings" onClick={close} />
          </header>
          <div
            ref={setPanel}
            id={panelId(shown.id)}
            className="flex-1 overflow-y-auto px-8 pt-7 pb-10 max-[860px]:px-5 max-[860px]:pt-6 max-[860px]:pb-8"
            role="tabpanel"
            aria-labelledby={tabId(shown.id)}
          >
            <SettingsScrollerContext value={panel}>
              <div className="mx-auto max-w-[640px]">
                <shown.Panel state={state} />
              </div>
            </SettingsScrollerContext>
          </div>
        </div>
      </Overlay>
      <Outlet />
    </>
  );
}
