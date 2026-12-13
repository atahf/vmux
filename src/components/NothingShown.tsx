import { ActionButton } from "@/components/ActionButton";
import { Icon } from "@/components/Icon";
import { commands } from "@/lib/bindings.gen";
import { tell } from "@/lib/hub";
import { SETTINGS_VIEW_ID } from "@/lib/overlay";

type Props = {
  message: string;
  className?: string;
};

export function NothingShown({ message, className }: Props) {
  return (
    <div className={className} role="status">
      <p className="mb-3.5">{message}</p>
      <ActionButton
        className="mx-auto text-text"
        onClick={() => tell(commands.select(SETTINGS_VIEW_ID))}
      >
        <Icon id="settings" />
        Manage platforms in Settings
      </ActionButton>
    </div>
  );
}
