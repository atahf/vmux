import { useState } from "react";

import { Icon } from "@/components/Icon";
import { Keys } from "@/components/Keys";
import { PlatformIcon } from "@/components/PlatformIcon";
import { PlatformDataActions } from "@/components/settings/PlatformDataActions";
import { Switch } from "@/components/Switch";
import type { Os } from "@/lib/bindings";
import { classes } from "@/lib/classes";
import { send } from "@/lib/hub";
import { MAX_PLATFORM_NAME_LENGTH } from "@/lib/platform";
import type { ShownPlatform } from "@/lib/platforms";
import { platformShortcut } from "@/lib/shortcuts";

const MOVE =
  "grid size-[30px] flex-none cursor-pointer place-items-center rounded-lg text-muted transition-[background-color,color] duration-120 ease-[ease] enabled:hover:bg-tile-hover enabled:hover:text-text disabled:cursor-default disabled:opacity-30";

const HIDDEN_EXPLANATION =
  "Hidden from the sidebar, Launchpad and shortcuts. Its sign-in and saved pages stay, so showing it again picks up where you left off.";

type Props = {
  platform: ShownPlatform;
  shortcutPosition: number | undefined;
  shown: boolean;
  isFirst: boolean;
  isLast: boolean;
  os: Os;
  expanded: boolean;
  onToggle: () => void;
  onShownChange: (shown: boolean) => void;
  signsOutOnQuit: boolean;
  onSignsOutOnQuitChange: (signsOut: boolean) => void;
  onMoveUp: () => void;
  onMoveDown: () => void;
};

function addressShown(home: string): string {
  try {
    const url = new URL(home);
    const path = url.pathname === "/" ? "" : url.pathname;
    return `${url.host.replace(/^www\./, "")}${path}`;
  } catch {
    return home;
  }
}

export function PlatformRow({
  platform,
  shortcutPosition,
  shown,
  isFirst,
  isLast,
  os,
  expanded,
  onToggle,
  onShownChange,
  signsOutOnQuit,
  onSignsOutOnQuitChange,
  onMoveUp,
  onMoveDown,
}: Props) {
  const detailsId = `platform-details-${platform.id}`;
  const shortcut = shortcutPosition === undefined ? undefined : platformShortcut(shortcutPosition);

  return (
    <div
      className={classes(
        "rounded-xl border bg-panel transition-[border-color] duration-120 ease-[ease]",
        expanded ? "border-line-hover" : "border-line",
      )}
    >
      <div className="flex items-center gap-0.5 py-1.5 pr-2 pl-1.5">
        <button
          type="button"
          className="flex h-10 min-w-0 flex-1 cursor-pointer items-center gap-3 rounded-lg pr-2.5 pl-1.5 text-left transition-[background-color] duration-120 ease-[ease] hover:bg-tile"
          aria-expanded={expanded}
          aria-controls={detailsId}
          onClick={onToggle}
        >
          <span
            className={classes(
              "grid size-7 flex-none place-items-center rounded-lg bg-tile",
              !shown && "opacity-50",
            )}
          >
            <PlatformIcon platform={platform} decorative />
          </span>
          <span
            className={classes(
              "min-w-0 flex-1 truncate text-[13px] font-medium",
              !shown && "opacity-50",
            )}
          >
            {platform.name}
          </span>
          <span className="min-w-0 flex-[0_1_auto] truncate font-mono text-[11px] text-muted max-[760px]:hidden">
            {platform.id}
          </span>
          {shortcut && <Keys accelerator={shortcut} os={os} />}
          <Icon
            id="chevron--down"
            className={classes(
              "text-muted transition-[rotate] duration-150 ease-[ease] [--icon-size:14px]",
              expanded && "rotate-180",
            )}
          />
        </button>
        <Switch
          on={shown}
          className="mr-1.5 ml-1"
          title={shown ? "Shown in the sidebar" : "Hidden from the sidebar"}
          label={`Show ${platform.name}`}
          onChange={onShownChange}
        />
        <button
          type="button"
          className={MOVE}
          title="Move up"
          aria-label={`Move ${platform.name} up`}
          disabled={isFirst}
          onClick={onMoveUp}
        >
          <Icon id="chevron--up" />
        </button>
        <button
          type="button"
          className={MOVE}
          title="Move down"
          aria-label={`Move ${platform.name} down`}
          disabled={isLast}
          onClick={onMoveDown}
        >
          <Icon id="chevron--down" />
        </button>
      </div>
      {expanded && (
        <div
          id={detailsId}
          className="mx-2 mb-2 flex flex-col gap-3.5 border-t border-line px-3 pt-3.5 pb-1.5"
        >
          {!shown && <p className="text-[12px] text-muted">{HIDDEN_EXPLANATION}</p>}
          <dl className="flex flex-wrap gap-x-8 gap-y-2 text-[12px]">
            <div>
              <dt className="text-muted">Address</dt>
              <dd className="mt-0.5 wrap-anywhere" title={platform.home}>
                {addressShown(platform.home)}
              </dd>
            </div>
            <div>
              <dt className="text-muted">ID</dt>
              <dd className="mt-0.5 font-mono wrap-anywhere">{platform.id}</dd>
            </div>
          </dl>
          <NameField key={platform.name} platform={platform} />
          <div className="flex flex-col gap-2.5">
            <div>
              <h4 className="text-[13px] font-medium">Sign-in and data</h4>
              <p className="mt-0.5 text-[12px] text-muted">
                An exported file can sign in as you, so keep it private.
              </p>
            </div>
            <div className="flex items-center justify-between gap-4">
              <div>
                <p className="text-[13px]">Sign out when vmux quits</p>
                <p className="mt-0.5 text-[12px] text-muted">
                  {signsOutOnQuit
                    ? "Everything this platform saved is wiped when vmux quits, so you sign in again next time."
                    : "You stay signed in between sessions."}
                </p>
              </div>
              <Switch
                on={signsOutOnQuit}
                label={`Sign out of ${platform.name} when vmux quits`}
                onChange={onSignsOutOnQuitChange}
              />
            </div>
            <PlatformDataActions platform={platform} />
          </div>
        </div>
      )}
    </div>
  );
}

function NameField({ platform }: { platform: ShownPlatform }) {
  const [name, setName] = useState(platform.name);
  const inputId = `platform-name-${platform.id}`;

  const save = (): void => {
    const tidied = name.trim();
    if (tidied === "") setName(platform.name);
    else if (tidied !== platform.name) {
      send({ type: "renamePlatform", platformId: platform.id, name: tidied });
    }
  };

  return (
    <div className="flex max-w-[320px] flex-col gap-1.5 text-[12px]">
      <label className="text-muted" htmlFor={inputId}>
        Name
      </label>
      <input
        id={inputId}
        className="h-8 rounded-lg border border-line bg-tile px-2.5 text-[13px] outline-none focus-visible:border-focus"
        type="text"
        maxLength={MAX_PLATFORM_NAME_LENGTH}
        autoComplete="off"
        value={name}
        onChange={(event) => setName(event.target.value)}
        onBlur={save}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
          if (event.key === "Escape" && name !== platform.name) {
            event.preventDefault();
            setName(platform.name);
          }
        }}
      />
    </div>
  );
}
