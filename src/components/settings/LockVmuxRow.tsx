import { useState } from "react";

import { SettingsRow } from "@/components/settings/SettingsGroup";
import { Switch } from "@/components/Switch";
import type { Os } from "@/lib/bindings";
import { setLockVmux } from "@/lib/hub";

const ASKS_FOR: Record<Os, string> = {
  windows: "Windows Hello",
  mac: "Touch ID or your Mac password",
};

type Props = {
  locked: boolean;
  os: Os;
};

export function LockVmuxRow({ locked, os }: Props) {
  const [changing, setChanging] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  const change = async (lock: boolean) => {
    setChanging(true);
    setFailure(null);
    try {
      setFailure(await setLockVmux(lock));
    } finally {
      setChanging(false);
    }
  };

  const explanation = locked
    ? `vmux asks for ${ASKS_FOR[os]} each time it starts, before it opens your saved data.`
    : `Ask for ${ASKS_FOR[os]} each time vmux starts, before it opens your saved data.`;

  return (
    <SettingsRow
      title="Lock vmux"
      description={
        <>
          {explanation}
          {failure && <span className="mt-1 block text-danger">{failure}</span>}
        </>
      }
      control={
        <Switch
          on={locked}
          label="Lock vmux"
          className={changing ? "pointer-events-none opacity-60" : undefined}
          onChange={(lock) => void change(lock)}
        />
      }
    />
  );
}
