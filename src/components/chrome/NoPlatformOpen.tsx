import { ActionButton } from "@/components/ActionButton";
import { Icon } from "@/components/Icon";
import { NothingShown } from "@/components/NothingShown";
import { useEveryPlatform, useShownPlatforms } from "@/hooks/useShownPlatforms";
import { commands } from "@/lib/bindings.gen";
import { tell } from "@/lib/hub";
import { ADD_PLATFORM_VIEW_ID } from "@/lib/overlay";

const CONTENT = "flex max-w-[360px] flex-col items-center text-center text-muted";

export function NoPlatformOpen() {
  const every = useEveryPlatform();
  const shown = useShownPlatforms();

  if (every.length > 0 && shown.length === 0) {
    return <NothingShown className={CONTENT} message="Every platform is hidden." />;
  }
  if (every.length > 0) {
    return (
      <p className={CONTENT} role="status">
        Pick a platform in the sidebar.
      </p>
    );
  }
  return (
    <div className={CONTENT} role="status">
      <h1 className="mb-2 text-[17px] font-semibold text-text">No platforms yet</h1>
      <p className="mb-[18px] leading-[1.5]">
        Add a streaming site you use. vmux opens it in its own tab and keeps you signed in.
      </p>
      <ActionButton
        className="text-text"
        onClick={() => tell(commands.select(ADD_PLATFORM_VIEW_ID))}
      >
        <Icon id="add" />
        Add platform
      </ActionButton>
    </div>
  );
}
