import { Icon } from "@/components/Icon";
import { classes } from "@/lib/classes";

type Props = {
  label: string;
  onClick: () => void;
  className?: string;
};

export function CloseButton({ label, onClick, className }: Props) {
  return (
    <button
      type="button"
      className={classes(
        "grid size-8 cursor-pointer place-items-center rounded-lg text-muted transition-[background-color,color] duration-120 ease-[ease] [--icon-size:18px] hover:bg-tile hover:text-text",
        className,
      )}
      title="Close (Esc)"
      aria-label={label}
      onClick={onClick}
    >
      <Icon id="close" />
    </button>
  );
}
