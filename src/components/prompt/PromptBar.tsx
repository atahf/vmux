import type { ShownPlatformUnlessTheHubDroppedIt } from "@/lib/platforms";

const BRIGHTER_OVER_A_PLATFORM_PAGE =
  "[--color-line:var(--color-line-over-a-platform-page)] [--color-muted:var(--color-muted-over-a-platform-page)]";

type Props = {
  platform: ShownPlatformUnlessTheHubDroppedIt;
  title: string;
  detail: string;
  action?: { label: string; run: () => void };
  onDismiss: () => void;
};

export function PromptBar({ platform, title, detail, action, onDismiss }: Props) {
  return (
    <div
      className={`flex h-full items-center gap-3 overflow-hidden rounded-[14px] border border-line bg-tile pr-2.5 pl-3.5 font-sans text-[13px]/[1.3] font-normal select-none ${BRIGHTER_OVER_A_PLATFORM_PAGE}`}
      role="dialog"
      aria-labelledby="prompt-title"
    >
      <title>{title}</title>
      <span className="grid size-6 flex-none place-items-center font-bold">
        {platform?.icon ? (
          <img
            className="size-6 rounded-[5px] object-contain"
            src={platform.icon}
            alt={platform.name}
          />
        ) : (
          (platform?.short ?? "")
        )}
      </span>
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="truncate font-semibold" id="prompt-title">
          {title}
        </span>
        <span className="truncate text-muted" title={detail}>
          {detail}
        </span>
      </span>
      {action && (
        <button
          type="button"
          className="h-8 flex-none cursor-pointer rounded-lg bg-text px-3.5 font-semibold text-bg"
          onClick={action.run}
        >
          {action.label}
        </button>
      )}
      <button
        type="button"
        className="size-8 flex-none cursor-pointer rounded-lg text-muted hover:bg-tile-hover hover:text-text"
        title="Dismiss"
        aria-label="Dismiss"
        onClick={onDismiss}
      >
        ✕
      </button>
    </div>
  );
}
