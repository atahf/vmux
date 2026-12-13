import { useMutation } from "@tanstack/react-query";
import { type FormEvent, useEffect, useId, useRef, useState } from "react";

import { ActionButton } from "@/components/ActionButton";
import { usePlatformIds } from "@/hooks/useShownPlatforms";
import type { AddPlatformOutcome } from "@/lib/bindings";
import { classes } from "@/lib/classes";
import { addPlatform } from "@/lib/hub";
import {
  homeUrlFrom,
  MAX_PLATFORM_ID_LENGTH,
  platformIdProblem,
  suggestedPlatformId,
} from "@/lib/platform";

const FIELD = "flex min-w-0 flex-col gap-1.5";
const LABEL = "text-[13px] font-medium";
const HINT = "text-[12px] text-muted";

function inputLook(invalid: boolean): string {
  return classes(
    "h-9 w-full rounded-lg border bg-tile px-3 text-[13px] outline-none transition-[border-color] duration-120 ease-[ease] placeholder:text-muted",
    invalid ? "border-danger" : "border-line hover:border-line-hover focus-visible:border-focus",
  );
}

type Props = {
  onAdded: (platformId: string) => void;
  onCancel: () => void;
};

type Wanted = { home: string; id: string };

const ADDRESS_PROBLEM = "Enter a web address, such as example.com.";

function failureOf(
  outcome: AddPlatformOutcome | null | undefined,
  error: Error | null,
): string | undefined {
  if (error) return error.message;
  if (outcome === null) return "vmux could not add it. Try again.";
  return outcome?.status === "failed" ? outcome.reason : undefined;
}

export function AddPlatformForm({ onAdded, onCancel }: Props) {
  const fieldIds = useId();
  const takenIds = usePlatformIds();
  const [address, setAddress] = useState("");
  const [typedId, setTypedId] = useState<string | null>(null);
  const [triedToAdd, setTriedToAdd] = useState(false);
  const addressInput = useRef<HTMLInputElement>(null);

  useEffect(() => {
    addressInput.current?.focus();
  }, []);

  const home = homeUrlFrom(address);
  const suggestedId = home ? suggestedPlatformId(home, takenIds) : "";
  const id = typedId ?? suggestedId;
  const addressProblem = home ? undefined : ADDRESS_PROBLEM;
  const idProblem = platformIdProblem(id, takenIds);
  const showsAddressProblem = triedToAdd && addressProblem !== undefined;
  const showsIdProblem = (triedToAdd || typedId !== null) && id !== "" && idProblem !== undefined;

  const add = useMutation({
    mutationFn: (wanted: Wanted) => addPlatform(wanted.home, wanted.id),
    onSuccess: (outcome) => {
      if (outcome?.status === "added") onAdded(outcome.platformId);
    },
  });
  const failure = failureOf(add.data, add.error);
  const isAdded = add.data?.status === "added";

  const submit = (event: FormEvent): void => {
    event.preventDefault();
    setTriedToAdd(true);
    if (!home || idProblem !== undefined || add.isPending || isAdded) return;
    add.mutate({ home, id });
  };

  const problem = showsAddressProblem
    ? addressProblem
    : showsIdProblem || (triedToAdd && id === "")
      ? (idProblem ?? "Enter an ID.")
      : failure;

  return (
    <form className="flex flex-col" onSubmit={submit} noValidate>
      <div className="flex flex-col gap-[18px] px-6 pt-5 pb-6">
        <div className={FIELD}>
          <label className={LABEL} htmlFor={`${fieldIds}-address`}>
            Address
          </label>
          <input
            ref={addressInput}
            id={`${fieldIds}-address`}
            className={inputLook(showsAddressProblem)}
            type="text"
            inputMode="url"
            placeholder="example.com"
            autoComplete="off"
            spellCheck={false}
            aria-invalid={showsAddressProblem}
            aria-describedby={`${fieldIds}-address-hint`}
            value={address}
            onChange={(event) => {
              setAddress(event.target.value);
              add.reset();
            }}
          />
          <p id={`${fieldIds}-address-hint`} className={HINT}>
            The page the platform opens on. Its name and icon are read from the site.
          </p>
        </div>
        <div className={FIELD}>
          <label className={LABEL} htmlFor={`${fieldIds}-id`}>
            ID
          </label>
          <input
            id={`${fieldIds}-id`}
            className={classes(inputLook(showsIdProblem), "font-mono")}
            type="text"
            placeholder={suggestedId || "example"}
            autoComplete="off"
            autoCapitalize="off"
            spellCheck={false}
            maxLength={MAX_PLATFORM_ID_LENGTH}
            aria-invalid={showsIdProblem}
            aria-describedby={`${fieldIds}-id-hint`}
            value={id}
            onChange={(event) => {
              const next = event.target.value.toLowerCase();
              setTypedId(next === "" ? null : next);
              add.reset();
            }}
          />
          <p id={`${fieldIds}-id-hint`} className={HINT}>
            Keeps this account's sign-in apart, and can't be changed later. Add the same address
            again under another ID to use a second account.
          </p>
        </div>
      </div>
      <footer className="flex items-center gap-2 border-t border-line bg-panel py-3 pr-4 pl-6">
        <p className="min-w-0 flex-1 text-[12px] text-danger" role="status" aria-live="polite">
          {problem}
        </p>
        <ActionButton look="plain" onClick={onCancel}>
          Cancel
        </ActionButton>
        <ActionButton type="submit" disabled={add.isPending || isAdded}>
          {add.isPending ? "Adding…" : "Add platform"}
        </ActionButton>
      </footer>
    </form>
  );
}
