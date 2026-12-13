import type { Os } from "@/lib/bindings.gen";

export type Accelerator = string;

const LAST_POSITION_WITH_A_SHORTCUT = 9;

const OS_SPECIFIC: Record<
  Os,
  { back: Accelerator; forward: Accelerator; fullscreen: Accelerator; devTools: Accelerator }
> = {
  mac: { back: "Cmd+[", forward: "Cmd+]", fullscreen: "Ctrl+Cmd+F", devTools: "Cmd+Alt+I" },
  windows: { back: "Alt+Left", forward: "Alt+Right", fullscreen: "F11", devTools: "F12" },
};

export function shortcutsFor(os: Os) {
  return {
    addPlatform: "CmdOrCtrl+T",
    launchpad: "CmdOrCtrl+L",
    platformBelow: "Ctrl+Tab",
    platformAbove: "Ctrl+Shift+Tab",
    settings: "CmdOrCtrl+,",
    reload: "CmdOrCtrl+R",
    home: "CmdOrCtrl+Shift+H",
    pictureInPicture: "CmdOrCtrl+Shift+P",
    quit: "CmdOrCtrl+Q",
    ...OS_SPECIFIC[os],
  };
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
