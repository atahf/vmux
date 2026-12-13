import { createFileRoute } from "@tanstack/react-router";
import Fuse from "fuse.js";
import {
  type CSSProperties,
  type KeyboardEvent,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import { CloseButton } from "@/components/CloseButton";
import { Icon } from "@/components/Icon";
import { NothingShown } from "@/components/NothingShown";
import { Overlay, useOverlay } from "@/components/Overlay";
import { PlatformIcon } from "@/components/PlatformIcon";
import { useEveryPlatform, useShownPlatforms } from "@/hooks/useShownPlatforms";
import { commands } from "@/lib/bindings.gen";
import { tell } from "@/lib/hub";
import type { ShownPlatform } from "@/lib/platforms";

export const Route = createFileRoute("/overlay/launchpad")({ component: Launchpad });

const COLUMNS = 4;
const LOOSE_ENOUGH_TO_FORGIVE_TYPOS = 0.4;
const EMPTY = "px-4 py-10 text-center text-[13px] text-muted";

function stepOfEachArrowKey(key: string): number | undefined {
  const steps: Record<string, number | undefined> = {
    ArrowRight: 1,
    ArrowLeft: -1,
    ArrowDown: COLUMNS,
    ArrowUp: -COLUMNS,
  };
  return steps[key];
}

function searchIndexOf(platforms: ShownPlatform[]): Fuse<ShownPlatform> {
  return new Fuse(platforms, {
    keys: ["name", "id"],
    threshold: LOOSE_ENOUGH_TO_FORGIVE_TYPOS,
    ignoreLocation: true,
  });
}

function matching(
  platforms: ShownPlatform[],
  index: Fuse<ShownPlatform>,
  query: string,
): ShownPlatform[] {
  const typed = query.trim();
  if (typed === "") return platforms;
  return index.search(typed).map(({ item }) => item);
}

function Launchpad() {
  const overlay = useOverlay();
  const { open, close } = overlay;
  const [query, setQuery] = useState("");
  const [highlighted, setHighlighted] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const platforms = useShownPlatforms();
  const hasAddedAny = useEveryPlatform().length > 0;
  const index = useMemo(() => searchIndexOf(platforms), [platforms]);
  const results = useMemo(() => matching(platforms, index, query), [platforms, index, query]);
  const highlightedIndex = Math.min(highlighted, Math.max(results.length - 1, 0));

  useEffect(() => {
    if (open) input.current?.focus();
  }, [open]);

  const launch = (platform: ShownPlatform): void => tell(commands.select(platform.id));

  const navigateWithKeys = (event: KeyboardEvent<HTMLInputElement>): void => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Escape" && query !== "") {
      event.preventDefault();
      setQuery("");
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      const platform = results[highlightedIndex];
      if (platform) launch(platform);
      return;
    }
    const step = stepOfEachArrowKey(event.key);
    if (step === undefined || results.length === 0) return;
    event.preventDefault();
    const next = highlightedIndex + step;
    if (next >= 0 && next < results.length) setHighlighted(next);
  };

  return (
    <Overlay overlay={overlay} label="Launchpad" dialogClassName="max-w-[640px] flex-col">
      <title>vmux Launchpad</title>
      <header className="flex h-14 flex-none items-center gap-2.5 border-b border-line pr-2 pl-[18px]">
        <Icon id="search" className="text-muted" />
        <input
          ref={input}
          className="h-full min-w-0 flex-1 bg-transparent px-0.5 py-px text-[15px] outline-none placeholder:text-muted"
          type="text"
          placeholder="Search platforms"
          aria-label="Search platforms"
          aria-controls="launchpad-results"
          aria-activedescendant={
            results[highlightedIndex] ? `launchpad-${results[highlightedIndex].id}` : undefined
          }
          role="combobox"
          aria-expanded="true"
          autoComplete="off"
          spellCheck={false}
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            setHighlighted(0);
          }}
          onKeyDown={navigateWithKeys}
        />
        <CloseButton label="Close launchpad" onClick={close} />
      </header>
      {platforms.length === 0 ? (
        <NothingShown
          className={EMPTY}
          message={hasAddedAny ? "Every platform is hidden." : "No platforms yet."}
        />
      ) : results.length === 0 ? (
        <p className={EMPTY} role="status">
          No platform matches “{query.trim()}”
        </p>
      ) : (
        <ul
          id="launchpad-results"
          className="grid grid-cols-[repeat(var(--columns),minmax(0,1fr))] gap-2 overflow-y-auto p-4"
          role="listbox"
          aria-label="Platforms"
          style={{ "--columns": COLUMNS } as CSSProperties}
        >
          {results.map((platform, index) => (
            <li key={platform.id} role="presentation">
              <button
                id={`launchpad-${platform.id}`}
                type="button"
                role="option"
                tabIndex={-1}
                className="flex w-full cursor-pointer flex-col items-center gap-2.5 rounded-[14px] px-2 pt-4 pb-3 text-muted transition-[background-color,color] duration-120 ease-[ease] aria-selected:bg-tile aria-selected:text-text"
                aria-selected={index === highlightedIndex}
                style={{ "--accent": platform.color } as CSSProperties}
                onMouseMove={() => setHighlighted(index)}
                onClick={() => launch(platform)}
              >
                <span className="grid size-16 place-items-center rounded-[18px] bg-[color-mix(in_srgb,var(--accent)_18%,var(--color-tile))] text-[22px]">
                  <PlatformIcon platform={platform} size="large" decorative />
                </span>
                <span className="max-w-full truncate text-[13px]">{platform.name}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </Overlay>
  );
}
