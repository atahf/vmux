import { classes } from "@/lib/classes";

type Props = {
  on: boolean;
  label: string;
  title?: string;
  className?: string;
  onChange: (on: boolean) => void;
};

export function Switch({ on, label, title, className, onChange }: Props) {
  return (
    <button
      type="button"
      role="switch"
      className={classes(
        "relative h-5 w-[34px] flex-none cursor-pointer rounded-[10px] border transition-[background-color,border-color] duration-120 ease-[ease] motion-reduce:transition-none",
        on ? "border-transparent bg-ok" : "border-line bg-tile hover:border-line-hover",
        className,
      )}
      title={title}
      aria-label={label}
      aria-checked={on}
      onClick={() => onChange(!on)}
    >
      <span
        className={classes(
          "absolute top-0.5 left-0.5 size-3.5 rounded-full [transition:translate_150ms_ease,background-color_120ms_ease] motion-reduce:transition-none",
          on ? "translate-x-3.5 bg-bg" : "bg-muted",
        )}
      />
    </button>
  );
}
