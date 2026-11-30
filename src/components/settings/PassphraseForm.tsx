import { type FormEvent, useId, useState } from "react";

import { ActionButton } from "@/components/ActionButton";
import { classes } from "@/lib/classes";
import { checkPassphrase, type PassphrasePurpose, SHORTEST_PASSPHRASE } from "@/lib/passphrase";

const INPUT =
  "h-8 min-w-0 flex-[1_1_180px] rounded-lg border border-line bg-tile px-2.5 text-[13px] outline-none focus-visible:border-focus";

type Props = {
  purpose: PassphrasePurpose;
  platformName: string;
  onCancel: () => void;
  onSubmit: (passphrase: string) => void;
};

const WORDING: Record<PassphrasePurpose, { label: string; hint: string }> = {
  export: {
    label: "Export",
    hint: `Choose a passphrase of at least ${SHORTEST_PASSPHRASE} characters. You need it to import the file, and it can't be recovered.`,
  },
  import: {
    label: "Import",
    hint: "Give the passphrase the file was exported with.",
  },
};

export function PassphraseForm({ purpose, platformName, onCancel, onSubmit }: Props) {
  const fieldIds = useId();
  const [passphrase, setPassphrase] = useState("");
  const [repeated, setRepeated] = useState("");
  const asksTwice = purpose === "export";
  const check = checkPassphrase(purpose, passphrase, repeated);
  const problem = check.ready ? null : check.problem;
  const showsProblem = problem !== null && (passphrase.length > 0 || repeated.length > 0);
  const { label, hint } = WORDING[purpose];

  const forget = (): void => {
    setPassphrase("");
    setRepeated("");
  };

  const submit = (event: FormEvent): void => {
    event.preventDefault();
    if (!check.ready) return;
    const chosen = passphrase;
    forget();
    onSubmit(chosen);
  };

  const cancel = (): void => {
    forget();
    onCancel();
  };

  return (
    <form className="flex flex-col gap-2" onSubmit={submit}>
      <p id={`${fieldIds}-hint`} className="text-[13px]">
        {hint}
      </p>
      <div className="flex flex-wrap items-center gap-2">
        <input
          className={INPUT}
          type="password"
          autoComplete={asksTwice ? "new-password" : "current-password"}
          aria-label={`Passphrase for ${platformName} data`}
          aria-describedby={`${fieldIds}-hint ${fieldIds}-problem`}
          aria-invalid={showsProblem}
          autoFocus
          value={passphrase}
          onChange={(event) => setPassphrase(event.target.value)}
        />
        {asksTwice && (
          <input
            className={INPUT}
            type="password"
            autoComplete="new-password"
            aria-label="Passphrase again"
            aria-describedby={`${fieldIds}-problem`}
            aria-invalid={showsProblem}
            value={repeated}
            onChange={(event) => setRepeated(event.target.value)}
          />
        )}
        <div className="flex gap-2">
          <ActionButton onClick={cancel}>Cancel</ActionButton>
          <ActionButton
            type="submit"
            aria-label={`${label} ${platformName} data now`}
            disabled={!check.ready}
          >
            {label}
          </ActionButton>
        </div>
      </div>
      <span
        id={`${fieldIds}-problem`}
        className={classes("text-[12px] text-danger", !showsProblem && "sr-only")}
        role="status"
        aria-live="polite"
      >
        {showsProblem ? problem : ""}
      </span>
    </form>
  );
}
