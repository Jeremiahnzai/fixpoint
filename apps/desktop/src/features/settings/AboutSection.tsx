import { Card } from "../../components/ui/Card";
import { Skeleton } from "../../components/ui/Skeleton";
import { useStartup } from "../../app/stores/startup";
import { useSystem } from "../../app/stores/system";

export function AboutSection() {
  const appInfo = useSystem((s) => s.appInfo);
  const firstPaintMs = useStartup((s) => s.firstPaintMs);

  const version =
    appInfo.status === "ready" ? `${appInfo.info.version} (${appInfo.info.build} build)` : appInfo.status === "loading" ? null : "—";
  const startup =
    firstPaintMs === undefined ? null : firstPaintMs === null ? "— Not measured in the browser preview" : `${firstPaintMs} ms`;

  return (
    <Card title="About">
      <dl className="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-2 text-sm">
        <dt className="text-text-muted">Version</dt>
        <dd className="text-text">{version ?? <Skeleton className="h-4 w-24" />}</dd>
        <dt className="text-text-muted">Startup to first paint</dt>
        <dd className="text-text">{startup ?? <Skeleton className="h-4 w-16" />}</dd>
        <dt className="text-text-muted">Licence</dt>
        <dd className="text-text">MIT (placeholder)</dd>
        <dt className="text-text-muted">Third-party notices</dt>
        <dd className="text-text">Listed in docs/DEPENDENCIES.md in the source repository.</dd>
        <dt className="text-text-muted">Privacy</dt>
        <dd className="text-text">No account, no cloud, no telemetry. Everything stays on this PC.</dd>
      </dl>
    </Card>
  );
}
