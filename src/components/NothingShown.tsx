import { ActionButton } from "@/components/ActionButton";
import { Icon } from "@/components/Icon";
import { SETTINGS_VIEW_ID } from "@/lib/ipc";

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
        onClick={() => window.hub.select(SETTINGS_VIEW_ID)}
      >
        <Icon id="settings" />
        Manage platforms in Settings
      </ActionButton>
    </div>
  );
}
