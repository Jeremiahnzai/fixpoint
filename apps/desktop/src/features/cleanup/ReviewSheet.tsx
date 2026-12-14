import * as D from "@radix-ui/react-dialog";
import { ShieldCheck, TriangleAlert, X } from "lucide-react";
import type { InstalledApp } from "../../lib/bindings";
import { Button } from "../../components/ui/Button";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { appBytes, needsAdmin, size } from "./cleanupView";
import { useApps } from "./appsStore";

/** The last look before uninstalling: each app, its size, who has to approve it, and what may go with it. */
export function ReviewSheet({ apps }: { apps: readonly InstalledApp[] }) {
  const open = useApps((s) => s.reviewing);
  const review = useApps((s) => s.review);
  const start = useApps((s) => s.start);
  const anyAdmin = apps.some(needsAdmin);

  return (
    <D.Root open={open && apps.length > 0} onOpenChange={review}>
      <D.Portal>
        <D.Overlay className="fixed inset-0 z-40 animate-[fp-fade_200ms_var(--ease)_backwards] bg-[var(--scrim)] backdrop-blur-[2px]" />
        <D.Content className="fixed inset-y-0 right-0 z-50 flex w-full max-w-md animate-[fp-sheet_220ms_var(--ease)_backwards] flex-col border-l border-border-strong bg-surface-1 shadow-2 focus:outline-none">
          <div className="flex items-start justify-between gap-3 border-b border-border p-5">
            <D.Title className="text-lg font-semibold text-text">
              Uninstall {apps.length} {apps.length === 1 ? "app" : "apps"}
            </D.Title>
            <D.Close asChild>
              <Button variant="ghost" size="sm" aria-label="Close">
                <X aria-hidden className="size-4" />
              </Button>
            </D.Close>
          </div>
          <div className="flex flex-1 flex-col gap-5 overflow-y-auto p-5">
            <D.Description className="text-sm text-text-muted">
              Each app's own uninstaller runs, one at a time, in its own window. Answer its questions there; FixPoint waits and then checks
              the app is really gone.
            </D.Description>
            <ul aria-label="Apps to uninstall" className="flex flex-col divide-y divide-border rounded-md border border-border">
              {apps.map((a) => {
                const bytes = appBytes(a);
                return (
                  <li key={a.id} className="flex items-center gap-3 px-3 py-2.5">
                    <div className="flex min-w-0 flex-1 flex-col">
                      <span className="truncate text-sm font-medium text-text">{a.name}</span>
                      <span className="text-xs text-text-muted tabular-nums">
                        {bytes !== null ? `${a.size?.source === "reported" ? "~" : ""}${size(bytes)}` : "Size unknown"}
                      </span>
                    </div>
                    <StatusBadge tone={needsAdmin(a) ? "warn" : "na"} label={needsAdmin(a) ? "Needs administrator" : "Just for you"} />
                  </li>
                );
              })}
            </ul>
            <p className="flex gap-2 rounded-md border border-[color-mix(in_oklch,var(--warn)_35%,transparent)] bg-[color-mix(in_oklch,var(--warn)_10%,transparent)] p-3 text-sm text-text">
              <TriangleAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-warn" />
              Settings and data these apps keep may be removed with them. Save anything you need first.
            </p>
            {anyAdmin && (
              <p className="flex gap-2 text-sm text-text-muted">
                <ShieldCheck aria-hidden className="mt-0.5 size-4 shrink-0 text-accent" />
                Some of these were installed for everyone on this PC. FixPoint first makes a restore point, and Windows asks for administrator
                permission. If the restore point can't be made, you'll be asked before anything is removed.
              </p>
            )}
            <p className="text-xs text-text-faint">Folders an uninstaller leaves behind are listed afterwards. Nothing is deleted without you.</p>
          </div>
          <div className="flex justify-end gap-2 border-t border-border p-4">
            <D.Close asChild>
              <Button variant="ghost">Cancel</Button>
            </D.Close>
            <Button variant="primary" onClick={() => void start()}>
              {anyAdmin ? "Create restore point & uninstall" : "Uninstall"}
            </Button>
          </div>
        </D.Content>
      </D.Portal>
    </D.Root>
  );
}
