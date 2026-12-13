import { LAST_POSITION_WITH_A_SHORTCUT, type Os, SHORTCUTS } from "@/lib/bindings.gen";

export type Accelerator = string;

export function shortcutsFor(os: Os) {
  return SHORTCUTS[os];
}

export function platformShortcut(position: number): Accelerator | undefined {
  const hasAShortcut = position >= 1 && position <= LAST_POSITION_WITH_A_SHORTCUT;
  return hasAShortcut ? `CmdOrCtrl+${position}` : undefined;
}

const KEY_NAMES_ON: Record<Os, Record<string, string | undefined>> = {
  mac: { CmdOrCtrl: "⌘", Cmd: "⌘", Ctrl: "⌃", Alt: "⌥", Shift: "⇧", Left: "←", Right: "→" },
  windows: { CmdOrCtrl: "Ctrl", Left: "←", Right: "→" },
};

export function keysOf(accelerator: Accelerator, os: Os): string[] {
  return accelerator.split("+").map((key) => KEY_NAMES_ON[os][key] ?? key);
}

export function shortcutText(accelerator: Accelerator, os: Os): string {
  return keysOf(accelerator, os).join(os === "mac" ? "" : "+");
}
