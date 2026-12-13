import { TriangleAlert, type LucideIcon } from "lucide-react";
import { cx } from "../../lib/cx";
import { Button } from "./Button";

export interface StateAction {
  label: string;
  onClick?: () => void;
  /** Disables the action and explains why. */
  disabledReason?: string;
  /** The page's main next step: drawn as the glowing call-to-action button. */
  primary?: boolean;
  icon?: LucideIcon;
}

/** Which line drawing frames the icon. */
export type EmptyArt = "rings" | "radar" | "clear";

interface EmptyStateProps {
  icon: LucideIcon;
  /** One sentence. */
  message: string;
  action?: StateAction;
  art?: EmptyArt;
  /** Optional bolder first line above the message. */
  title?: string;
  className?: string;
}

/** A designed empty state: a small line illustration around the icon, one sentence, at most one action. */
export function EmptyState({ icon, message, action, art = "rings", title, className }: EmptyStateProps) {
  return (
    <div className={cx("flex flex-col items-center justify-center gap-4 px-6 py-10 text-center", className)}>
      {art === "rings" ? <Illustration icon={icon} /> : <Scene icon={icon} art={art} />}
      <div className="flex flex-col gap-1">
        {title && <p className="font-display text-base font-semibold text-text">{title}</p>}
        <p className="max-w-sm text-sm text-text-muted">{message}</p>
      </div>
      {action && (
        <Button
          size={action.primary ? "lg" : "sm"}
          variant={action.primary ? "cta" : "secondary"}
          icon={action.icon}
          onClick={action.onClick}
          disabledReason={action.disabledReason}
        >
          {action.label}
        </Button>
      )}
    </div>
  );
}

/**
 * A larger line drawing: "radar" (nothing scanned yet: rings, a soft sweep and a few faint blips) or
 * "clear" (all good: rings in the ok colour with small sparkles). Pure SVG, painted once.
 */
function Scene({ icon: Icon, art }: { icon: LucideIcon; art: Exclude<EmptyArt, "rings"> }) {
  const c = art === "clear" ? "var(--ok)" : "var(--accent)";
  return (
    <div aria-hidden className="relative flex size-36 items-center justify-center">
      <div className="absolute inset-4 rounded-full" style={{ background: `radial-gradient(circle, color-mix(in oklch, ${c} 18%, transparent), transparent 70%)` }} />
      <svg viewBox="0 0 144 144" className="absolute inset-0 size-full" fill="none">
        <circle cx="72" cy="72" r="70" stroke="var(--border-strong)" strokeOpacity="0.35" strokeDasharray="2 6" />
        <circle cx="72" cy="72" r="54" stroke="var(--border-strong)" strokeOpacity="0.6" />
        <circle cx="72" cy="72" r="38" stroke={c} strokeOpacity="0.35" />
        {art === "radar" ? (
          <>
            <path d="M72 72 L72 18 A54 54 0 0 1 118.8 45 Z" fill={c} fillOpacity="0.12" />
            <path d="M72 72 L72 18" stroke={c} strokeOpacity="0.7" strokeLinecap="round" />
            <circle cx="104" cy="40" r="3" fill={c} />
            <circle cx="104" cy="40" r="7" fill={c} fillOpacity="0.2" />
            <circle cx="36" cy="96" r="2" fill="var(--text-faint)" />
            <circle cx="112" cy="100" r="2" fill="var(--text-faint)" />
          </>
        ) : (
          <>
            <path d="M118 28 l2 5 5 2 -5 2 -2 5 -2 -5 -5 -2 5 -2z" fill={c} fillOpacity="0.8" />
            <path d="M28 104 l1.5 3.5 3.5 1.5 -3.5 1.5 -1.5 3.5 -1.5 -3.5 -3.5 -1.5 3.5 -1.5z" fill={c} fillOpacity="0.6" />
            <circle cx="30" cy="40" r="2" fill="var(--text-faint)" />
            <circle cx="118" cy="104" r="2" fill="var(--text-faint)" />
          </>
        )}
      </svg>
      <span
        className="fp-card relative flex size-14 items-center justify-center rounded-full"
        style={{ boxShadow: `var(--shadow-1), 0 0 24px -6px ${c}` }}
      >
        <Icon strokeWidth={1.75} className="size-6" style={{ color: c }} />
      </span>
    </div>
  );
}

/** Concentric line rings with three orbit dots, the icon in a raised tile at the centre. Pure SVG + CSS. */
function Illustration({ icon: Icon }: { icon: LucideIcon }) {
  return (
    <div aria-hidden className="relative flex size-24 items-center justify-center">
      <svg viewBox="0 0 96 96" className="absolute inset-0 size-full text-border-strong" fill="none">
        <circle cx="48" cy="48" r="46" stroke="currentColor" strokeOpacity="0.35" strokeDasharray="2 5" />
        <circle cx="48" cy="48" r="34" stroke="currentColor" strokeOpacity="0.6" />
        <circle cx="48" cy="2" r="2" fill="var(--accent)" fillOpacity="0.7" />
        <circle cx="14" cy="48" r="1.5" fill="currentColor" />
        <circle cx="82" cy="60" r="1.5" fill="currentColor" />
      </svg>
      <span className="fp-card relative flex size-12 items-center justify-center rounded-md">
        <Icon strokeWidth={1.5} className="size-5 text-text-muted" />
      </span>
    </div>
  );
}

export function ErrorState({ message, onRetry, className }: { message: string; onRetry?: () => void; className?: string }) {
  return (
    <div
      role="alert"
      className={cx(
        "flex flex-col items-center justify-center gap-3 rounded-md border border-crit/40 bg-crit/5 px-6 py-10 text-center",
        className,
      )}
    >
      <span className="flex size-10 items-center justify-center rounded-full bg-crit/10">
        <TriangleAlert aria-hidden strokeWidth={1.5} className="size-5 text-crit" />
      </span>
      <p className="max-w-sm text-sm text-text">{message}</p>
      {onRetry && (
        <Button size="sm" onClick={onRetry}>
          Try again
        </Button>
      )}
    </div>
  );
}
