import { PanelLeftClose, PanelLeftOpen } from "lucide-react";
import { cx } from "../lib/cx";
import { Tooltip } from "../components/ui/Tooltip";
import { StatusBadge } from "../components/ui/StatusBadge";
import { Skeleton } from "../components/ui/Skeleton";
import { DEV_ROUTES, NAV_ROUTES, type RouteDef } from "./routes";
import { hrefFor } from "./router";
import { useSettings } from "./stores/settings";
import { useSystem } from "./stores/system";

export function Sidebar({ activePath }: { activePath: string }) {
  const collapsed = useSettings((s) => s.sidebarCollapsed);
  const toggle = useSettings((s) => s.toggleSidebar);
  const Toggle = collapsed ? PanelLeftOpen : PanelLeftClose;

  return (
    <nav
      aria-label="Main"
      className={cx("flex shrink-0 flex-col border-r border-border bg-surface-1", collapsed ? "w-16" : "w-56")}
    >
      <div className={cx("flex h-12 items-center gap-2.5 border-b border-border", collapsed ? "justify-center" : "px-4")}>
        <Logo />
        {!collapsed && <span className="text-sm font-semibold text-text">FixPoint</span>}
      </div>
      <ul className="flex flex-1 flex-col gap-0.5 overflow-y-auto p-2">
        {NAV_ROUTES.map((r) => (
          <NavItem key={r.path} route={r} active={r.path === activePath} collapsed={collapsed} />
        ))}
        {DEV_ROUTES.length > 0 && <li aria-hidden className="my-2 border-t border-border" />}
        {DEV_ROUTES.map((r) => (
          <NavItem key={r.path} route={r} active={r.path === activePath} collapsed={collapsed} />
        ))}
      </ul>
      <div className={cx("flex flex-col gap-2 border-t border-border p-2", collapsed && "items-center")}>
        {!collapsed && <PrivilegeBadge />}
        <button
          type="button"
          onClick={toggle}
          aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          aria-expanded={!collapsed}
          className="inline-flex size-8 items-center justify-center rounded-sm text-text-muted hover:bg-surface-2 hover:text-text"
        >
          <Toggle aria-hidden className="size-4" />
        </button>
      </div>
    </nav>
  );
}

function NavItem({ route, active, collapsed }: { route: RouteDef; active: boolean; collapsed: boolean }) {
  const Icon = route.icon;
  const link = (
    <a
      href={hrefFor(route.path)}
      aria-current={active ? "page" : undefined}
      aria-label={collapsed ? route.title : undefined}
      className={cx(
        "relative flex h-9 items-center gap-3 rounded-sm text-sm",
        collapsed ? "justify-center" : "px-3",
        active ? "bg-accent-soft font-medium text-text" : "text-text-muted hover:bg-surface-2 hover:text-text",
      )}
    >
      {active && <span aria-hidden className="absolute inset-y-1.5 left-0 w-[3px] rounded-r-sm bg-accent" />}
      <Icon aria-hidden className={cx("size-4 shrink-0", active && "text-accent")} />
      {!collapsed && <span className="truncate">{route.title}</span>}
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
      return (
        <StatusBadge
          tone="accent"
          label={appInfo.info.privilege === "readOnly" ? "Read-only" : "Standard user"}
          className="self-start"
        />
      );
  }
}

function Logo() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden className="size-6 shrink-0">
      <rect x="1" y="1" width="22" height="22" rx="6" fill="var(--accent-soft)" stroke="var(--accent)" strokeWidth="1.5" />
      <circle cx="12" cy="12" r="3" fill="var(--accent)" />
      <path d="M12 5v3M12 16v3M5 12h3M16 12h3" stroke="var(--accent)" strokeWidth="1.5" strokeLinecap="round" />
    </svg>
  );
}
