import { createContext, useContext } from "react";

export const SettingsScrollerContext = createContext<HTMLElement | null>(null);

export function useSettingsScroller(): HTMLElement | null {
  return useContext(SettingsScrollerContext);
}
