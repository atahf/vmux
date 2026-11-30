import type { ReactNode } from "react";

import { classes } from "@/lib/classes";

const TITLE = "px-1 text-[12px] font-medium text-muted";

type GroupProps = {
  title?: string;
  description?: string;
  action?: ReactNode;
  rowsAreTheirOwnCards?: boolean;
  children: ReactNode;
};

export function SettingsGroup({
  title,
  description,
  action,
  rowsAreTheirOwnCards = false,
  children,
}: GroupProps) {
  return (
    <section data-settings-group className="[[data-settings-group]+&]:mt-6">
      {action ? (
        <div className="mb-2 flex items-center justify-between gap-3">
          {title && <h3 className={TITLE}>{title}</h3>}
          {action}
        </div>
      ) : (
        title && <h3 className={classes(TITLE, "mb-2")}>{title}</h3>
      )}
      {description && <p className="-mt-1 mb-3 px-1 text-[12px] text-muted">{description}</p>}
      {rowsAreTheirOwnCards ? (
        children
      ) : (
        <div className="overflow-hidden rounded-xl border border-line bg-panel [&>*+*]:border-t [&>*+*]:border-line">
          {children}
        </div>
      )}
    </section>
  );
}

type RowProps = {
  title: ReactNode;
  description?: ReactNode;
  control?: ReactNode;
};

export function SettingsRow({ title, description, control }: RowProps) {
  return (
    <div className="flex min-h-[52px] flex-wrap items-center gap-x-6 gap-y-2 px-4 py-2.5">
      <div className="min-w-0 flex-[1_1_220px]">
        <div className="text-[13px] font-medium">{title}</div>
        {description && <div className="mt-0.5 text-[12px] text-muted">{description}</div>}
      </div>
      {control && <div className="ml-auto flex flex-none items-center gap-2">{control}</div>}
    </div>
  );
}
