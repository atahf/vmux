import { type MouseEvent, type PointerEvent, useEffect, useRef, useState } from "react";

import { commands } from "@/lib/bindings.gen";
import { tell } from "@/lib/hub";
import type { ShownPlatform } from "@/lib/platforms";

const DRAG_STARTS_AFTER_PX = 4;
const EDGE_THAT_SCROLLS_PX = 32;
const FASTEST_SCROLL_PX_PER_FRAME = 12;

type Draft = {
  basedOn: string;
  order: string[];
};

export type TileDragProps = {
  "data-platform-id": string;
  onPointerDown: (event: PointerEvent) => void;
  onClickCapture: (event: MouseEvent) => void;
};

function movedOnto(order: string[], moving: string, target: string): string[] {
  const from = order.indexOf(moving);
  const to = order.indexOf(target);
  if (from < 0 || to < 0 || from === to) return order;
  const next = order.filter((id) => id !== moving);
  next.splice(to, 0, moving);
  return next;
}

function platformUnder(x: number, y: number): string | undefined {
  const tile = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-platform-id]");
  return tile?.dataset.platformId;
}

function scrollSpeedNearTheEdges(scroller: HTMLElement, y: number): number {
  const { top, bottom } = scroller.getBoundingClientRect();
  const intoTop = top + EDGE_THAT_SCROLLS_PX - y;
  const intoBottom = y - (bottom - EDGE_THAT_SCROLLS_PX);
  const depth = (into: number) => Math.min(into, EDGE_THAT_SCROLLS_PX) / EDGE_THAT_SCROLLS_PX;
  if (intoTop > 0) return -FASTEST_SCROLL_PX_PER_FRAME * depth(intoTop);
  if (intoBottom > 0) return FASTEST_SCROLL_PX_PER_FRAME * depth(intoBottom);
  return 0;
}

export function useDragToReorder(platforms: ShownPlatform[], scroller: HTMLElement | null) {
  const ids = platforms.map(({ id }) => id);
  const saved = ids.join("\n");
  const [dragged, setDragged] = useState<string | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const endPress = useRef<(() => void) | null>(null);
  const clickEndsADrag = useRef(false);

  useEffect(() => () => endPress.current?.(), []);

  const draftStillApplies = draft !== null && draft.basedOn === saved;
  const byId = new Map(platforms.map((platform) => [platform.id, platform]));
  const shown = draftStillApplies ? draft.order.flatMap((id) => byId.get(id) ?? []) : platforms;

  const startPress = (id: string, pressed: PointerEvent) => {
    endPress.current?.();
    clickEndsADrag.current = false;
    const start = { x: pressed.clientX, y: pressed.clientY };
    const pointer = { ...start };
    let order: string[] | null = null;
    let scrolling = 0;

    const moveOnto = () => {
      if (!order) return;
      const target = platformUnder(pointer.x, pointer.y);
      if (!target || target === id) return;
      const next = movedOnto(order, id, target);
      if (next === order) return;
      order = next;
      setDraft({ basedOn: saved, order });
    };

    const scrollWhileNearAnEdge = () => {
      const speed = scroller ? scrollSpeedNearTheEdges(scroller, pointer.y) : 0;
      if (!scroller || speed === 0) {
        scrolling = 0;
        return;
      }
      scroller.scrollBy(0, speed);
      moveOnto();
      scrolling = requestAnimationFrame(scrollWhileNearAnEdge);
    };

    const onMove = (moved: globalThis.PointerEvent) => {
      if (moved.pointerId !== pressed.pointerId) return;
      pointer.x = moved.clientX;
      pointer.y = moved.clientY;
      if (!order) {
        const distance = Math.hypot(pointer.x - start.x, pointer.y - start.y);
        if (distance < DRAG_STARTS_AFTER_PX) return;
        order = ids;
        setDragged(id);
        setDraft({ basedOn: saved, order });
      }
      moveOnto();
      if (!scrolling) scrolling = requestAnimationFrame(scrollWhileNearAnEdge);
    };

    const finish = (keep: boolean) => {
      endPress.current?.();
      if (!order) return;
      clickEndsADrag.current = true;
      setDragged(null);
      if (keep && order.join("\n") !== saved) tell(commands.setPlatformOrder(order));
      else setDraft(null);
    };

    const onUp = (released: globalThis.PointerEvent) => {
      if (released.pointerId === pressed.pointerId) finish(true);
    };
    const onCancel = (cancelled: globalThis.PointerEvent) => {
      if (cancelled.pointerId === pressed.pointerId) finish(false);
    };
    const onKey = (key: KeyboardEvent) => {
      if (key.key === "Escape" && order) finish(false);
    };

    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onCancel);
    window.addEventListener("keydown", onKey);
    endPress.current = () => {
      cancelAnimationFrame(scrolling);
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onCancel);
      window.removeEventListener("keydown", onKey);
      endPress.current = null;
    };
  };

  const tileDragProps = (id: string): TileDragProps => ({
    "data-platform-id": id,
    onPointerDown: (event) => {
      if (event.button === 0 && event.isPrimary) startPress(id, event);
    },
    onClickCapture: (event) => {
      if (!clickEndsADrag.current) return;
      clickEndsADrag.current = false;
      event.preventDefault();
      event.stopPropagation();
    },
  });

  return { shown, dragged, tileDragProps };
}
