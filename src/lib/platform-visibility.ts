import type { Platform } from "@/lib/platform";

export function visibleOnly<P extends Pick<Platform, "id">>(
  inOrder: readonly P[],
  hiddenIds: readonly string[],
): P[] {
  const hidden = new Set(hiddenIds);
  return inOrder.filter(({ id }) => !hidden.has(id));
}
