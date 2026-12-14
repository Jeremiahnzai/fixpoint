import { Lock, PanelLeftClose, PanelLeftOpen, UserRound } from "lucide-react";
import { cx } from "../lib/cx";
import { Tooltip } from "../components/ui/Tooltip";
import { StatusBadge } from "../components/ui/StatusBadge";
import { Skeleton } from "../components/ui/Skeleton";
import { DEV_ROUTES, NAV_ROUTES, type RouteDef } from "./routes";
import { hrefFor } from "./router";
import { useSettings } from "./stores/settings";
import { useSystem } from "./stores/system";
import { useWifiBadge } from "../features/wifi/wifiBadge";

export function Sidebar({ activePath }: { activePath: string }) {
  const collapsed = useSettings((s) => s.sidebarCollapsed);
  const toggle = useSettings((s) => s.toggleSidebar);
  const Toggle = collapsed ? PanelLeftOpen : PanelLeftClose;

  return (
    <nav
      aria-label="Main"
      className={cx("flex shrink-0 flex-col border-r border-border bg-sidebar", collapsed ? "w-16" : "w-56")}
    >
      <div className={cx("flex h-12 items-center gap-2.5", collapsed ? "justify-center" : "px-4")}>
        <Logo />
        {!collapsed && <span className="font-display text-base font-semibold tracking-tight text-text">FixPoint</span>}
      </div>
      <ul className="flex flex-1 flex-col gap-1 overflow-y-auto px-2 py-3">
        {NAV_ROUTES.map((r) => (
          <NavItem key={r.path} route={r} active={r.path === activePath} collapsed={collapsed} />
        ))}
        {DEV_ROUTES.length > 0 && <li aria-hidden className="my-2 border-t border-border" />}
        {DEV_ROUTES.map((r) => (
          <NavItem key={r.path} route={r} active={r.path === activePath} collapsed={collapsed} />
        ))}
      </ul>
      <div className={cx("flex items-center gap-2 border-t border-border p-2", collapsed ? "flex-col" : "justify-between pl-3")}>
        {!collapsed && <PrivilegeBadge />}
        <button
          type="button"
          onClick={toggle}
          aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          aria-expanded={!collapsed}
          className="fp-btn inline-flex size-8 items-center justify-center rounded-sm text-text-muted hover:text-text"
        >
          <Toggle aria-hidden className="size-4" />
        </button>
      </div>
    </nav>
  );
}

function NavItem({ route, active, collapsed }: { route: RouteDef; active: boolean; collapsed: boolean }) {
  const Icon = route.icon;
  const count = useWifiBadge((s) => (route.badge === "wifi" ? s.count : null));
  const label = count === null ? route.title : `${route.title}, ${count} ${count === 1 ? "network" : "networks"}`;
  const link = (
    <a
      href={hrefFor(route.path)}
      aria-current={active ? "page" : undefined}
      // Collapsed, the name is all a screen reader gets; open, the visible text (and the badge's
      // hidden words) make the name, so what's read starts with what's seen (WCAG 2.5.3).
      aria-label={collapsed ? label : undefined}
      className={cx(
        "fp-btn flex h-9 items-center gap-3 rounded-sm text-sm",
        collapsed ? "justify-center" : "px-3",
        active
          ? "bg-[linear-gradient(90deg,color-mix(in_oklch,var(--accent)_22%,transparent),color-mix(in_oklch,var(--accent)_6%,transparent))] font-medium text-text shadow-[inset_0_0_0_1px_color-mix(in_oklch,var(--accent)_22%,transparent)]"
          : "text-text-muted hover:text-text",
      )}
    >
      {active && <span aria-hidden className="absolute inset-y-1.5 left-0 w-[3px] rounded-r-full bg-accent shadow-[0_0_12px_var(--accent),0_0_4px_var(--accent)]" />}
      <Icon aria-hidden className={cx("size-4 shrink-0", active && "text-accent")} />
      {!collapsed && <span className="truncate">{route.title}</span>}
      {count !== null && (
        <span
          aria-hidden={collapsed || undefined}
          className={cx(
            "rounded-full border border-border bg-surface-2 px-1.5 text-[11px] leading-4 text-text-muted tabular-nums",
            collapsed ? "absolute top-0.5 right-0.5 px-1 text-[10px]" : "ml-auto",
          )}
        >
          <span className="sr-only">, </span>
          {count}
          <span className="sr-only">{count === 1 ? " network" : " networks"}</span>
        </span>
      )}
    </a>
  );
  return <li>{collapsed ? <Tooltip content={route.title} side="right">{link}</Tooltip> : link}</li>;
}

function PrivilegeBadge() {
  const appInfo = useSystem((s) => s.appInfo);
  switch (appInfo.status) {
    case "loading":
      return <Skeleton className="h-5 w-24 rounded-full" />;
    case "preview":
      return <StatusBadge tone="na" label="Browser preview" className="self-start" />;
    case "error":
      return <StatusBadge tone="warn" label="Status unknown" className="self-start" />;
    case "ready":
      return appInfo.info.privilege === "readOnly" ? (
        <PrivilegePill
          readOnly
          label="Read-only"
          tip="This build only reads your system. It can't change settings or run repairs that need administrator rights."
        />
      ) : (
        <PrivilegePill
          label="Standard user"
          tip="FixPoint runs without administrator rights. Anything that needs them asks you first, every time."
        />
      );
  }
}

/** Amber lock pill for read-only builds, quiet pill otherwise; the tooltip says what it means. */
function PrivilegePill({ label, tip, readOnly = false }: { label: string; tip: string; readOnly?: boolean }) {
  const Icon = readOnly ? Lock : UserRound;
  return (
    <Tooltip content={tip} side="top">
      <span
        tabIndex={0}
        className={cx(
          "inline-flex h-6 items-center gap-1.5 rounded-full border px-2.5 text-xs font-medium whitespace-nowrap",
          readOnly
            ? "border-[color-mix(in_oklch,var(--warn)_45%,transparent)] bg-[color-mix(in_oklch,var(--warn)_12%,var(--sidebar))] text-text shadow-[0_0_12px_-4px_var(--warn)]"
            : "border-border bg-surface-2 text-text-muted",
        )}
      >
        <Icon aria-hidden strokeWidth={2} className={cx("size-3", readOnly ? "text-warn" : "text-text-faint")} />
        {label}
        <span className="sr-only">. {tip}</span>
      </span>
    </Tooltip>
  );
}

function Logo() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden className="size-7 shrink-0 drop-shadow-[0_0_10px_var(--accent)]">
      <rect x="1" y="1" width="22" height="22" rx="6" fill="var(--accent-soft)" stroke="var(--accent)" strokeWidth="1.5" />
      <circle cx="12" cy="12" r="3" fill="var(--accent)" />
      <path d="M12 5v3M12 16v3M5 12h3M16 12h3" stroke="var(--accent)" strokeWidth="1.5" strokeLinecap="round" />
    </svg>
  );
}
