import iconUrl from "@/assets/icon.png";
import { LockVmuxRow } from "@/components/settings/LockVmuxRow";
import { SettingsGroup, SettingsRow } from "@/components/settings/SettingsGroup";
import { UpdateStatus } from "@/components/settings/UpdateStatus";
import { Switch } from "@/components/Switch";
import { commands, type HubState } from "@/lib/bindings.gen";
import { tell } from "@/lib/hub";

const CARD_BACKGROUND =
  "[background:radial-gradient(circle_at_0%_0%,color-mix(in_srgb,var(--color-text)_6%,transparent),transparent_60%),var(--color-panel)]";

type Props = {
  state: HubState;
};

export function AboutTab({ state }: Props) {
  return (
    <>
      <section
        className={`mb-6 flex items-center gap-[18px] rounded-xl border border-line p-5 ${CARD_BACKGROUND}`}
        aria-label="About vmux"
      >
        <img
          className="flex-none rounded-[14px]"
          src={iconUrl}
          alt=""
          width="56"
          height="56"
          draggable={false}
        />
        <div>
          <h2 className="text-[18px] font-semibold">vmux</h2>
          <p className="mt-0.5 text-[13px] text-muted">
            Your streaming platforms in one window, each account signed in on its own.
          </p>
          <p className="mt-2 text-[12px] text-muted tabular-nums">Version {state.appVersion}</p>
        </div>
      </section>
      <SettingsGroup>
        <SettingsRow
          title="Update automatically"
          description={
            state.update.automatically
              ? "vmux checks every 6 hours, downloads new versions on its own and installs them when it quits."
              : "vmux only checks when you ask, and downloads and installs only when you say so."
          }
          control={
            <Switch
              on={state.update.automatically}
              label="Update automatically"
              onChange={(automatically) => tell(commands.setUpdateAutomatically(automatically))}
            />
          }
        />
        <SettingsRow title="Updates" control={<UpdateStatus update={state.update} />} />
      </SettingsGroup>
      <SettingsGroup title="Privacy">
        <LockVmuxRow locked={state.lockVmux} os={state.window.os} />
      </SettingsGroup>
    </>
  );
}
