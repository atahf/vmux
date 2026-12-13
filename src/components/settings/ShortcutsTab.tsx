import { Keys } from "@/components/Keys";
import { SettingsGroup, SettingsRow } from "@/components/settings/SettingsGroup";
import { type HubState, LAST_POSITION_WITH_A_SHORTCUT } from "@/lib/bindings.gen";
import { type Accelerator, platformShortcut, shortcutsFor } from "@/lib/shortcuts";

type Props = {
  state: HubState;
};

type Shortcut = {
  label: string;
  accelerator: Accelerator;
};

export function ShortcutsTab({ state }: Props) {
  const { os } = state.window;
  const shortcuts = shortcutsFor(os);
  const firstPlatform = platformShortcut(1);
  const lastPlatform = platformShortcut(LAST_POSITION_WITH_A_SHORTCUT);

  const getAround: Shortcut[] = [
    { label: "Add platform", accelerator: shortcuts.addPlatform },
    { label: "Launchpad", accelerator: shortcuts.launchpad },
    { label: "Settings", accelerator: shortcuts.settings },
    { label: "Platform above", accelerator: shortcuts.platformAbove },
    { label: "Platform below", accelerator: shortcuts.platformBelow },
  ];
  const onAPlatform: Shortcut[] = [
    { label: "Back", accelerator: shortcuts.back },
    { label: "Forward", accelerator: shortcuts.forward },
    { label: "Reload", accelerator: shortcuts.reload },
    { label: "Platform home", accelerator: shortcuts.home },
    { label: "Picture in picture", accelerator: shortcuts.pictureInPicture },
  ];
  const theWindow: Shortcut[] = [
    { label: "Full screen", accelerator: shortcuts.fullscreen },
    { label: "Developer tools", accelerator: shortcuts.devTools },
    { label: "Quit", accelerator: shortcuts.quit },
  ];

  const rowsOf = (list: Shortcut[]) =>
    list.map(({ label, accelerator }) => (
      <SettingsRow key={label} title={label} control={<Keys accelerator={accelerator} os={os} />} />
    ));

  return (
    <>
      <SettingsGroup title="Getting around">
        {rowsOf(getAround)}
        {firstPlatform && lastPlatform && (
          <SettingsRow
            title="Open a platform"
            description="By its place in the sidebar. Change the order in Platforms."
            control={
              <>
                <Keys accelerator={firstPlatform} os={os} />
                <span aria-hidden="true">–</span>
                <Keys accelerator={lastPlatform} os={os} />
              </>
            }
          />
        )}
      </SettingsGroup>
      <SettingsGroup title="On a platform">{rowsOf(onAPlatform)}</SettingsGroup>
      <SettingsGroup title="Window">{rowsOf(theWindow)}</SettingsGroup>
    </>
  );
}
