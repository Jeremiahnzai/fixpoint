import { cx } from "../../lib/cx";
import { TONE_BG, type Tone } from "../../lib/status";

interface StatusBadgeProps {
  tone: Tone;
  label: string;
  className?: string;
}

/** Dot + label. Always carries text, because colour is never the only signal (§7.4). */
export function StatusBadge({ tone, label, className }: StatusBadgeProps) {
  return (
    <span
      className={cx(
        "inline-flex h-5 items-center gap-1.5 rounded-full border border-border bg-surface-2 px-2 text-xs font-medium whitespace-nowrap text-text-muted",
        className,
      )}
    >
      <span aria-hidden className="relative flex size-1.5 shrink-0">
        {tone !== "na" && <span className={cx("absolute -inset-[3px] rounded-full opacity-25", TONE_BG[tone])} />}
        <span className={cx("relative size-1.5 rounded-full", TONE_BG[tone])} />
      </span>
      {label}
    </span>
  );
}
