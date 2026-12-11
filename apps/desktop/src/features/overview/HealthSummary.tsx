import { Card } from "../../components/ui/Card";
import { HealthRing, type RingSegment } from "../../components/ui/HealthRing";
import { ALL_CATEGORIES, CATEGORY_LABEL } from "../../lib/status";

/** No scan engine in this build, so every category is honestly "Not scanned". */
const SEGMENTS: RingSegment[] = ALL_CATEGORIES.map((c) => ({
  id: c,
  label: CATEGORY_LABEL[c],
  grade: null,
  reasons: [],
}));

export function HealthSummary() {
  return (
    <Card title="Health">
      <div className="flex flex-wrap items-center gap-8">
        <HealthRing segments={SEGMENTS} overall={null} />
        <div className="flex min-w-60 flex-1 flex-col gap-2">
          <h3 className="text-sm font-medium text-text">Why this grade</h3>
          <p className="text-sm text-text-muted">
            No scan has run yet, so there's no grade. A grade only ever comes from findings with evidence, and
            each one will be listed here.
          </p>
        </div>
      </div>
    </Card>
  );
}
