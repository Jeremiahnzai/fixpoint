import * as Tabs from "@radix-ui/react-tabs";
import type { ReactNode } from "react";
import type { CleanupTab } from "./cleanupNav";

export interface TabDef {
  value: CleanupTab;
  label: string;
  /** A small count after the label, when known. */
  badge?: string | null;
  content: ReactNode;
}

interface CleanupTabsProps {
  tabs: readonly TabDef[];
  value: CleanupTab;
  onChange: (tab: CleanupTab) => void;
}

/** A segmented control whose indicator slides between equal-width tabs (transform only). */
export function CleanupTabs({ tabs, value, onChange }: CleanupTabsProps) {
  const index = Math.max(0, tabs.findIndex((t) => t.value === value));
  return (
    <Tabs.Root value={value} onValueChange={(v) => onChange(v as CleanupTab)} className="flex flex-col gap-4">
      <Tabs.List aria-label="Cleanup views" className="fp-segmented fp-slide-tabs w-full max-w-2xl self-start">
        <span
          aria-hidden
          className="fp-tab-indicator"
          style={{ width: `calc((100% - 6px) / ${tabs.length})`, transform: `translateX(${index * 100}%)` }}
        />
        {tabs.map((t) => (
          <Tabs.Trigger key={t.value} value={t.value} className="fp-seg-item h-8 px-3 text-sm">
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
