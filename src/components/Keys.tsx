import type { Os } from "@/lib/bindings.gen";
import { type Accelerator, keysOf } from "@/lib/shortcuts";

type Props = {
  accelerator: Accelerator;
  os: Os;
};

export function Keys({ accelerator, os }: Props) {
  const keys = keysOf(accelerator, os);
  return (
    <span className="inline-flex flex-none gap-1" aria-label={keys.join(" ")}>
      {keys.map((key) => (
        <kbd
          key={key}
          className="inline-grid h-[22px] min-w-[22px] place-items-center rounded-md border border-b-2 border-line bg-bg px-1.5 font-sans text-[11px] leading-none font-medium text-muted"
          aria-hidden="true"
        >
          {key}
        </kbd>
      ))}
    </span>
  );
}
