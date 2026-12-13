import { gradeLabel } from "../../lib/status";
import type { RingSegment } from "./HealthRing";

/** A light beam circling the ring while a scan runs: a conic gradient masked to the ring's band. */
export function ScanBeam() {
  return (
    <div
      aria-hidden
      className="fp-beam pointer-events-none absolute inset-0 rounded-full"
      style={{
        background:
          "conic-gradient(from 0deg, transparent 0 72%, color-mix(in oklch, var(--accent) 55%, transparent) 94%, oklch(1 0 0 / 0.9) 99%, transparent 100%)",
        mask: "radial-gradient(circle closest-side, transparent 69%, black 72%, black 89%, transparent 92%)",
      }}
    />
  );
}

export function SegmentTip({ segment, scanning }: { segment: RingSegment; scanning: boolean }) {
  if (scanning) {
    return (
      <span className="font-medium">
        {segment.label} · {segment.scan === "checked" ? "Checked, graded when the scan ends" : "Checking…"}
      </span>
    );
  }
  return (
    <div className="flex flex-col gap-1">
      <span className="font-medium">
        {segment.label} · {gradeLabel(segment.grade)}
      </span>
      {segment.reasons.length === 0 ? (
        <span className="text-text-muted">{segment.grade ? "No findings in this category." : "Run a scan to grade this category."}</span>
      ) : (
        <ul className="list-disc pl-4 text-text-muted">
          {segment.reasons.slice(0, 3).map((r) => (
            <li key={r}>{r}</li>
          ))}
        </ul>
      )}
    </div>
  );
}
