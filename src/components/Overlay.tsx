import { type CSSProperties, type ReactNode, useEffect, useRef, useState } from "react";

import { WindowButtons } from "@/components/chrome/WindowButtons";
import { useHubState } from "@/hooks/useHubState";
import { commands } from "@/lib/bindings.gen";
import { classes } from "@/lib/classes";
import { tell } from "@/lib/hub";

const CLOSE_ANIMATION_MS = 150;

export type OverlayControl = {
  open: boolean;
  underAModal: boolean;
  close: () => void;
};

export function useOverlay({
  underAModal = false,
}: { underAModal?: boolean } = {}): OverlayControl {
  const [closing, setClosing] = useState(false);
  const [paintedClosedOnce, setPaintedClosedOnce] = useState(false);

  useEffect(() => {
    const frame = requestAnimationFrame(() => setPaintedClosedOnce(true));
    return () => cancelAnimationFrame(frame);
  }, []);

  const close = (): void => {
    if (closing) return;
    setClosing(true);
    setTimeout(() => tell(commands.closeOverlay()), CLOSE_ANIMATION_MS);
  };

  return { open: !closing && paintedClosedOnce, underAModal, close };
}

type Props = {
  overlay: OverlayControl;
  label: string;
  dialogClassName?: string;
  children: ReactNode;
};

export function Overlay({ overlay, label, dialogClassName, children }: Props) {
  const { open, underAModal, close } = overlay;
  const { titlebarHeight } = useHubState().window;
  const pressStartedOnBackdrop = useRef(false);

  useEffect(() => {
    const closeOnEscape = (event: KeyboardEvent): void => {
      if (underAModal || event.key !== "Escape" || event.defaultPrevented) return;
      event.preventDefault();
      close();
    };
    window.addEventListener("keydown", closeOnEscape);
    return () => window.removeEventListener("keydown", closeOnEscape);
  });

  const sizes = { "--titlebar-height": `${titlebarHeight}px` };

  return (
    <div
      className="group fixed inset-0 flex items-center justify-center bg-transparent px-10 pt-[max(24px,var(--titlebar-height))] pb-10 font-sans text-[14px]/[1.4] font-normal transition-[background-color] duration-150 ease-out data-[open=true]:bg-backdrop max-[860px]:px-4"
      data-open={open}
      inert={underAModal}
      style={sizes as CSSProperties}
      onPointerDown={(event) => {
        pressStartedOnBackdrop.current = event.target === event.currentTarget;
      }}
      onClick={(event) => {
        if (pressStartedOnBackdrop.current && event.target === event.currentTarget) close();
        pressStartedOnBackdrop.current = false;
      }}
    >
      <div
        className="absolute inset-x-0 top-0 h-(--titlebar-height)"
        data-tauri-drag-region="deep"
        aria-hidden="true"
      />
      <WindowButtons className="absolute top-0 right-0 h-(--titlebar-height)" />
      <div
        className={classes(
          "flex max-h-[min(100%,var(--dialog-max-height,100%))] w-full scale-[0.985] overflow-hidden rounded-2xl border border-line bg-bg opacity-0 shadow-[0_24px_64px_rgb(0_0_0/50%)] transition-[opacity,scale] duration-150 ease-out group-data-[open=true]:scale-100 group-data-[open=true]:opacity-100",
          dialogClassName,
        )}
        role="dialog"
        aria-modal="true"
        aria-label={label}
      >
        {children}
      </div>
    </div>
  );
}
