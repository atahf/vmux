import { ActionButton } from "@/components/ActionButton";
import { commands, type UpdateState } from "@/lib/bindings.gen";
import { classes } from "@/lib/classes";
import { tell } from "@/lib/hub";

type Shown = {
  report: string;
  button: string;
  isButtonDisabled?: boolean;
  hasFailed?: boolean;
  press?: () => void;
};

const checkForUpdates = () => tell(commands.checkForUpdates());
const downloadUpdate = () => tell(commands.downloadUpdate());
const restartToUpdate = () => tell(commands.restartToUpdate());

function shownFor(update: UpdateState): Shown {
  switch (update.status) {
    case "unavailable":
      return {
        report: "This build can't update itself.",
        button: "Check for updates",
        isButtonDisabled: true,
      };
    case "notCheckedYet":
      return { report: "", button: "Check for updates", press: checkForUpdates };
    case "checking":
      return {
        report: "Checking for updates…",
        button: "Check for updates",
        isButtonDisabled: true,
      };
    case "upToDate":
      return { report: "vmux is up to date.", button: "Check for updates", press: checkForUpdates };
    case "available":
      return {
        report: `Version ${update.version} is available.`,
        button: "Download",
        press: downloadUpdate,
      };
    case "downloading":
      return {
        report: `Downloading version ${update.version}… ${update.percent}%`,
        button: "Check for updates",
        isButtonDisabled: true,
      };
    case "ready":
      return {
        report: update.automatically
          ? `Version ${update.version} installs when vmux quits.`
          : `Version ${update.version} is ready to install.`,
        button: "Restart to update",
        press: restartToUpdate,
      };
    case "failed":
      return {
        report: update.reason,
        button: "Try again",
        hasFailed: true,
        press: checkForUpdates,
      };
  }
}

type Props = {
  update: UpdateState;
};

export function UpdateStatus({ update }: Props) {
  const shown = shownFor(update);
  return (
    <div className="flex flex-row-reverse flex-wrap items-center gap-x-3 gap-y-2">
      <ActionButton disabled={shown.isButtonDisabled} onClick={shown.press}>
        {shown.button}
      </ActionButton>
      <span
        className={classes(
          "text-[12px] tabular-nums",
          shown.hasFailed ? "text-danger" : "text-muted",
        )}
        role="status"
        aria-live="polite"
      >
        {shown.report}
      </span>
    </div>
  );
}
