import * as Tabs from "@radix-ui/react-tabs";
import type { ReactNode } from "react";

export interface SlideTab<T extends string> {
  value: T;
  label: string;
  /** A small note after the label: a count, or "Soon". */
  badge?: string | null;
  /** Shown but not yet usable (its badge says why). */
  disabled?: boolean;
  content: ReactNode;
}

interface SlideTabsProps<T extends string> {
  /** The tab list's spoken name. */
  label: string;
  tabs: readonly SlideTab<T>[];
  value: T;
  onChange: (tab: T) => void;
  className?: string;
}

/** A segmented control whose indicator slides between equal-width tabs (transform only). */
export function SlideTabs<T extends string>({ label, tabs, value, onChange, className = "max-w-2xl" }: SlideTabsProps<T>) {
  const index = Math.max(0, tabs.findIndex((t) => t.value === value));
  return (
    <Tabs.Root value={value} onValueChange={(v) => onChange(v as T)} className="flex flex-col gap-4">
      <Tabs.List aria-label={label} className={`fp-segmented fp-slide-tabs w-full self-start ${className}`}>
        <span
          aria-hidden
          className="fp-tab-indicator"
          style={{ width: `calc((100% - 6px) / ${tabs.length})`, transform: `translateX(${index * 100}%)` }}
        />
        {tabs.map((t) => (
          <Tabs.Trigger key={t.value} value={t.value} disabled={t.disabled} className="fp-seg-item h-8 px-3 text-sm">
            <span className="truncate">{t.label}</span>
            {t.badge && <span className="rounded-full border border-border px-1.5 text-[11px] text-text-muted tabular-nums">{t.badge}</span>}
          </Tabs.Trigger>
        ))}
      </Tabs.List>
      {tabs.map((t) => (
        <Tabs.Content key={t.value} value={t.value} className="focus:outline-none">
          {t.content}
        </Tabs.Content>
      ))}
    </Tabs.Root>
  );
}
