import type { ButtonHTMLAttributes } from "react";
import type { LucideIcon } from "lucide-react";
import { cx } from "../../lib/cx";
import { Tooltip } from "./Tooltip";

type Variant = "primary" | "secondary" | "ghost" | "cta" | "glass";
type Size = "sm" | "md" | "lg";

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant;
  size?: Size;
  icon?: LucideIcon;
  /** When set, the button is disabled and this explains why (no silent dead buttons). */
  disabledReason?: string;
}

// The hover wash (`fp-btn::before`) fades in by opacity; `--btn-wash` picks its colour per variant.
const VARIANTS: Record<Variant, string> = {
  primary:
    "bg-accent text-accent-fg font-semibold shadow-glow [--btn-wash:white] [--btn-wash-opacity:0.14] disabled:shadow-none",
  secondary: "border border-border-strong bg-surface-2 text-text font-medium shadow-1",
  ghost: "text-text-muted hover:text-text",
  // The page's main action: gradient, outer glow, a light sweep on hover (index.css).
  cta: "fp-cta font-semibold [--btn-wash:white] [--btn-wash-opacity:0.12]",
  // Translucent, for use over the hero's mesh.
  glass: "fp-glass-btn text-text font-medium",
};

const SIZES: Record<Size, string> = {
  sm: "h-7 gap-1.5 rounded-sm px-2.5 text-xs",
  md: "h-8 gap-2 rounded-sm px-3.5 text-sm",
  lg: "h-11 gap-2 rounded-md px-5 text-sm",
};

export function Button({
  variant = "secondary",
  size = "md",
  icon: Icon,
  disabledReason,
  className,
  children,
  type = "button",
  disabled,
  ...rest
}: ButtonProps) {
  const button = (
    <button
      {...rest}
      type={type}
      disabled={disabled || Boolean(disabledReason)}
      className={cx(
        "fp-btn inline-flex shrink-0 items-center justify-center whitespace-nowrap select-none",
        "disabled:cursor-not-allowed disabled:opacity-50",
        VARIANTS[variant],
        SIZES[size],
        className,
      )}
    >
      {Icon && <Icon aria-hidden className={size === "sm" ? "size-3.5" : "size-4"} />}
      {children}
      {disabledReason && <span className="sr-only"> (unavailable: {disabledReason})</span>}
    </button>
  );
  if (!disabledReason) return button;
  // Disabled buttons don't receive pointer or focus events, so the tooltip hangs off a focusable wrapper.
  return (
    <Tooltip content={disabledReason}>
      <span tabIndex={0} className="inline-flex rounded-sm">
        {button}
      </span>
    </Tooltip>
  );
}
