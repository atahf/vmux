import { AddPlatformForm } from "@/components/add-platform/AddPlatformForm";
import { CloseButton } from "@/components/CloseButton";
import { Overlay, useOverlay } from "@/components/Overlay";
import { commands } from "@/lib/bindings.gen";
import { tell } from "@/lib/hub";

export function AddPlatformDialog({ overSettings = false }: { overSettings?: boolean }) {
  const overlay = useOverlay();
  const { close } = overlay;

  const added = (platformId: string): void => {
    if (overSettings) close();
    else tell(commands.select(platformId));
  };

  return (
    <Overlay overlay={overlay} label="Add a platform" dialogClassName="max-w-[520px] flex-col">
      <title>Add a platform — vmux</title>
      <header className="flex h-[52px] flex-none items-center gap-3 border-b border-line pr-2 pl-6">
        <h1 className="flex-1 text-[15px] font-medium">Add a platform</h1>
        <CloseButton label="Close" onClick={close} />
      </header>
      <AddPlatformForm onAdded={added} onCancel={close} />
    </Overlay>
  );
}
