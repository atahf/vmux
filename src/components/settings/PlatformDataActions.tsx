import { useMutation } from "@tanstack/react-query";
import { useRef, useState } from "react";

import { ActionButton } from "@/components/ActionButton";
import { PassphraseForm } from "@/components/settings/PassphraseForm";
import type { PlatformDataOutcome } from "@/lib/bindings";
import { classes } from "@/lib/classes";
import { platformData } from "@/lib/hub";
import type { ShownPlatform } from "@/lib/platforms";

const ACTION_BAR = "flex flex-wrap items-center gap-x-3 gap-y-2";
const BUTTON_ROW = "flex gap-2";

type Report = {
  text: string;
  failed: boolean;
};

type Action = "export" | "import" | "reset" | "remove";
type ActionAskedAboutFirst = Extract<Action, "reset" | "remove">;
type ActionWithAPassphrase = Extract<Action, "export" | "import">;

type Props = {
  platform: ShownPlatform;
};

const ACTIONS: Record<
  Action,
  {
    run: (platformId: string, passphrase: string) => Promise<PlatformDataOutcome | null>;
    whenDone: (platformName: string) => string;
  }
> = {
  export: {
    run: (platformId, passphrase) => platformData({ type: "export", platformId, passphrase }),
    whenDone: () => "Saved to the file.",
  },
  import: {
    run: (platformId, passphrase) => platformData({ type: "import", platformId, passphrase }),
    whenDone: (platformName) => `Imported. Open ${platformName} to use it.`,
  },
  reset: {
    run: (platformId) => platformData({ type: "reset", platformId }),
    whenDone: (platformName) => `Reset. ${platformName} is signed out.`,
  },
  remove: {
    run: (platformId) => platformData({ type: "remove", platformId }),
    whenDone: (platformName) => `${platformName} is removed.`,
  },
};

const QUESTIONS: Record<ActionAskedAboutFirst, (platformName: string) => string> = {
  reset: (platformName) =>
    `Reset ${platformName}? You will be signed out of it in vmux, and the page to go back to is forgotten.`,
  remove: (platformName) =>
    `Remove ${platformName}? You will be signed out of it, and it leaves the sidebar. Add its address again to bring it back.`,
};

function reportOf(
  platformName: string,
  action: Action | undefined,
  outcome: PlatformDataOutcome | null | undefined,
  error: Error | null,
): Report | null {
  if (error) return { text: error.message, failed: true };
  if (!action || !outcome || outcome.status === "cancelled") return null;
  if (outcome.status === "failed") return { text: outcome.reason, failed: true };
  return { text: outcome.note ?? ACTIONS[action].whenDone(platformName), failed: false };
}

export function PlatformDataActions({ platform }: Props) {
  const [askingBefore, setAskingBefore] = useState<ActionAskedAboutFirst | null>(null);
  const [askingForPassphrase, setAskingForPassphrase] = useState<ActionWithAPassphrase | null>(
    null,
  );
  const passphraseToSend = useRef("");
  const action = useMutation({
    mutationFn: (chosen: Action) => {
      const passphrase = passphraseToSend.current;
      passphraseToSend.current = "";
      return ACTIONS[chosen].run(platform.id, passphrase);
    },
  });
  const isWorking = action.isPending;
  const report = reportOf(platform.name, action.variables, action.data, action.error);

  const run = (chosen: Action): void => {
    setAskingBefore(null);
    action.mutate(chosen);
  };

  const runWithPassphrase = (chosen: ActionWithAPassphrase, passphrase: string): void => {
    setAskingForPassphrase(null);
    passphraseToSend.current = passphrase;
    run(chosen);
  };

  if (askingForPassphrase) {
    return (
      <PassphraseForm
        purpose={askingForPassphrase}
        platformName={platform.name}
        onCancel={() => setAskingForPassphrase(null)}
        onSubmit={(passphrase) => runWithPassphrase(askingForPassphrase, passphrase)}
      />
    );
  }

  if (askingBefore) {
    const label = askingBefore === "reset" ? "Reset" : "Remove";
    return (
      <div className={classes(ACTION_BAR, "justify-between")} role="group">
        <p className="flex-[1_1_260px] text-[13px]">{QUESTIONS[askingBefore](platform.name)}</p>
        <div className={BUTTON_ROW}>
          <ActionButton onClick={() => setAskingBefore(null)}>Cancel</ActionButton>
          <ActionButton
            look="danger"
            aria-label={`${label} ${platform.name} now`}
            onClick={() => run(askingBefore)}
          >
            {label}
          </ActionButton>
        </div>
      </div>
    );
  }

  return (
    <div className={ACTION_BAR}>
      <div className={BUTTON_ROW}>
        <ActionButton
          aria-label={`Export ${platform.name} data`}
          title="Save this platform's sign-in and data to a file locked with a passphrase"
          disabled={isWorking}
          onClick={() => setAskingForPassphrase("export")}
        >
          Export
        </ActionButton>
        <ActionButton
          aria-label={`Import ${platform.name} data`}
          title="Replace this platform's sign-in and data with a file's"
          disabled={isWorking}
          onClick={() => setAskingForPassphrase("import")}
        >
          Import
        </ActionButton>
        <ActionButton
          look="danger"
          aria-label={`Reset ${platform.name} data`}
          title="Sign out and forget this platform's data"
          disabled={isWorking}
          onClick={() => setAskingBefore("reset")}
        >
          Reset
        </ActionButton>
        <ActionButton
          look="danger"
          aria-label={`Remove ${platform.name}`}
          title="Sign out and take this platform out of vmux"
          disabled={isWorking}
          onClick={() => setAskingBefore("remove")}
        >
          Remove
        </ActionButton>
      </div>
      <span
        className={classes("text-[12px]", report?.failed ? "text-danger" : "text-muted")}
        role="status"
        aria-live="polite"
      >
        {isWorking ? "Working…" : report?.text}
      </span>
    </div>
  );
}
