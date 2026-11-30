import { type DragEvent, useState } from "react";

import type { ShownPlatform } from "@/lib/platforms";

type Draft = {
  basedOn: string;
  order: string[];
};

export type TileDragProps = {
  draggable: true;
  onDragStart: (event: DragEvent) => void;
  onDragEnter: () => void;
  onDragEnd: (event: DragEvent) => void;
};

function movedOnto(order: string[], moving: string, target: string): string[] {
  const from = order.indexOf(moving);
  const to = order.indexOf(target);
  if (from < 0 || to < 0 || from === to) return order;
  const next = order.filter((id) => id !== moving);
  next.splice(to, 0, moving);
  return next;
}

export function useDragToReorder(platforms: ShownPlatform[]) {
  const ids = platforms.map(({ id }) => id);
  const saved = ids.join("\n");
  const [dragged, setDragged] = useState<string | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);

  const draftStillApplies = draft !== null && draft.basedOn === saved;
  const byId = new Map(platforms.map((platform) => [platform.id, platform]));
  const shown = draftStillApplies ? draft.order.flatMap((id) => byId.get(id) ?? []) : platforms;

  const tileDragProps = (id: string): TileDragProps => ({
    draggable: true,
    onDragStart: (event) => {
      event.dataTransfer.effectAllowed = "move";
      event.dataTransfer.setData("text/plain", id);
      setDragged(id);
      setDraft({ basedOn: saved, order: ids });
    },
    onDragEnter: () => {
      if (!dragged || dragged === id) return;
      setDraft(
        (current) => current && { ...current, order: movedOnto(current.order, dragged, id) },
      );
    },
    onDragEnd: (event) => {
      setDragged(null);
      const wasDropped = event.dataTransfer.dropEffect !== "none";
      const changed = draftStillApplies && draft.order.join("\n") !== saved;
      if (wasDropped && changed) window.hub.setPlatformOrder(draft.order);
      else setDraft(null);
    },
  });

  const listDropProps = {
    onDragOver: (event: DragEvent) => {
      if (!dragged) return;
      event.preventDefault();
      event.dataTransfer.dropEffect = "move";
    },
    onDrop: (event: DragEvent) => event.preventDefault(),
  };

  return { shown, dragged, tileDragProps, listDropProps };
}
