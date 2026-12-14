import { lazy, type ComponentType, type LazyExoticComponent } from "react";
import {
  AppWindow,
  Cpu,
  FileText,
  LayoutDashboard,
  Palette,
  Radar,
  Settings,
  Sparkles,
  Stethoscope,
  Wrench,
  type LucideIcon,
} from "lucide-react";

export interface RouteDef {
  path: string;
  title: string;
  icon: LucideIcon;
  page: LazyExoticComponent<ComponentType>;
  /** A small count after the title in the sidebar, when the page has one. */
  badge?: "wifi";
}

/** The product routes (§7.3, plus Cleanup and Wi-Fi Radar). Each page is its own lazily loaded chunk (§8). */
export const NAV_ROUTES: readonly RouteDef[] = [
  { path: "/", title: "Overview", icon: LayoutDashboard, page: lazy(() => import("../features/overview/OverviewPage")) },
  { path: "/diagnostics", title: "Diagnostics", icon: Stethoscope, page: lazy(() => import("../features/diagnostics/DiagnosticsPage")) },
  { path: "/apps", title: "Apps & Screen Time", icon: AppWindow, page: lazy(() => import("../features/apps/AppsPage")) },
  { path: "/cleanup", title: "Cleanup & Unused Apps", icon: Sparkles, page: lazy(() => import("../features/cleanup/CleanupPage")) },
  { path: "/devices", title: "Drivers & Devices", icon: Cpu, page: lazy(() => import("../features/devices/DevicesPage")) },
  { path: "/wifi", title: "Wi-Fi Radar", icon: Radar, page: lazy(() => import("../features/wifi/WifiPage")), badge: "wifi" },
  { path: "/repairs", title: "Repair Centre", icon: Wrench, page: lazy(() => import("../features/repairs/RepairsPage")) },
  { path: "/reports", title: "Reports", icon: FileText, page: lazy(() => import("../features/reports/ReportsPage")) },
  { path: "/settings", title: "Settings", icon: Settings, page: lazy(() => import("../features/settings/SettingsPage")) },
];

/** Dev-only routes. `import.meta.env.DEV` is `false` in production, so this chunk is never emitted. */
export const DEV_ROUTES: readonly RouteDef[] = import.meta.env.DEV
  ? [{ path: "/dev/ui", title: "UI gallery", icon: Palette, page: lazy(() => import("../features/dev/DevUiPage")) }]
  : [];

export function findRoute(path: string): RouteDef {
  const all = [...NAV_ROUTES, ...DEV_ROUTES];
  return all.find((r) => r.path === path) ?? (all[0] as RouteDef);
}
