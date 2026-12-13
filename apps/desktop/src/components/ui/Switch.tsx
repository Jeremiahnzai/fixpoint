import { useId } from "react";
import * as S from "@radix-ui/react-switch";
import { Tooltip } from "./Tooltip";

interface SwitchFieldProps {
  label: string;
  description?: string;
  checked: boolean;
  onCheckedChange?: (checked: boolean) => void;
  /** Disables the switch and explains why. */
  disabledReason?: string;
}

/** Labelled toggle row (Radix Switch). */
export function SwitchField({ label, description, checked, onCheckedChange, disabledReason }: SwitchFieldProps) {
  const id = useId();
  const control = (
    <S.Root
      id={id}
      checked={checked}
      onCheckedChange={onCheckedChange}
      disabled={Boolean(disabledReason)}
      aria-describedby={description ? `${id}-d` : undefined}
      className="fp-switch relative h-5 w-9 shrink-0 rounded-full border border-border bg-surface-2 data-[disabled]:cursor-not-allowed data-[disabled]:opacity-50 data-[state=checked]:border-accent data-[state=checked]:bg-accent data-[state=checked]:shadow-glow"
    >
      <S.Thumb className="fp-switch-thumb block size-4 translate-x-0.5 rounded-full bg-text shadow-[0_1px_2px_var(--shadow-color)] transition-quick data-[state=checked]:translate-x-[17px] data-[state=checked]:bg-accent-fg" />
    </S.Root>
  );
  return (
    <div className="flex items-start justify-between gap-4 py-2">
      <div className="flex min-w-0 flex-col gap-0.5">
        <label htmlFor={id} className="text-sm text-text">
          {label}
        </label>
        {description && (
          <p id={`${id}-d`} className="text-xs text-text-muted">
            {description}
          </p>
        )}
      </div>
      {disabledReason ? (
        <Tooltip content={disabledReason}>
          <span tabIndex={0} className="inline-flex rounded-full">
            {control}
          </span>
        </Tooltip>
      ) : (
        control
      )}
    </div>
  );
}
