import { useVirtualizer } from "@tanstack/react-virtual";
import { type ReactNode, useLayoutEffect, useState } from "react";

import { classes } from "@/lib/classes";

const RENDER_EVERY_ROW_UP_TO = 50;

type Props<T> = {
  items: readonly T[];
  itemKey: (item: T) => string;
  estimatedItemHeight: number;
  gap: number;
  scrollElement: HTMLElement | null;
  ordered?: boolean;
  className?: string;
  itemClassName?: string;
  label?: string;
  children: (item: T, index: number) => ReactNode;
};

function distanceFromTheTopOfItsScroller(list: HTMLElement, scroller: HTMLElement): number {
  const listTop = list.getBoundingClientRect().top;
  const scrollerTop = scroller.getBoundingClientRect().top;
  return listTop - scrollerTop + scroller.scrollTop;
}

export function VirtualList<T>({
  items,
  itemKey,
  estimatedItemHeight,
  gap,
  scrollElement,
  ordered = false,
  className,
  itemClassName,
  label,
  children,
}: Props<T>) {
  const [list, setList] = useState<HTMLElement | null>(null);
  const [scrollMargin, setScrollMargin] = useState(0);

  useLayoutEffect(() => {
    if (!list || !scrollElement) return;
    setScrollMargin(distanceFromTheTopOfItsScroller(list, scrollElement));
  }, [list, scrollElement]);

  const isShortEnoughToKeepEveryRowFocusable = items.length <= RENDER_EVERY_ROW_UP_TO;
  const virtualizer = useVirtualizer({
    count: items.length,
    enabled: !isShortEnoughToKeepEveryRowFocusable,
    getScrollElement: () => scrollElement,
    estimateSize: () => estimatedItemHeight,
    gap,
    scrollMargin,
    getItemKey: (index) => {
      const item = items[index];
      return item === undefined ? index : itemKey(item);
    },
  });

  const List = ordered ? "ol" : "ul";

  if (isShortEnoughToKeepEveryRowFocusable) {
    return (
      <List
        className={classes("flex w-full flex-col", className)}
        aria-label={label}
        style={{ gap }}
      >
        {items.map((item, index) => (
          <li key={itemKey(item)} className={itemClassName}>
            {children(item, index)}
          </li>
        ))}
      </List>
    );
  }

  return (
    <List
      ref={setList}
      className={classes("relative w-full", className)}
      aria-label={label}
      style={{ height: virtualizer.getTotalSize() }}
    >
      {virtualizer.getVirtualItems().map((row) => {
        const item = items[row.index];
        if (item === undefined) return null;
        return (
          <li
            key={row.key}
            ref={virtualizer.measureElement}
            data-index={row.index}
            className={classes("absolute top-0 left-0 w-full", itemClassName)}
            style={{ transform: `translateY(${row.start - scrollMargin}px)` }}
          >
            {children(item, row.index)}
          </li>
        );
      })}
    </List>
  );
}
