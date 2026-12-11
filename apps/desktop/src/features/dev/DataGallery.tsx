import { useEffect, useState } from "react";
import { FindingCard } from "../../components/ui/FindingCard";
import { HealthRing } from "../../components/ui/HealthRing";
import { MetricCard } from "../../components/ui/MetricCard";
import { useSettings } from "../../app/stores/settings";
import { GallerySection } from "./DevUiPage";
import { mockFindings, mockSegments, value, wave } from "./mockData";

/** Shifts a mock series once per second to show that sparklines shift and never tween. */
function useMockSeries(base: number, amp: number) {
  const [series, setSeries] = useState(() => wave(60, base, amp));
  useEffect(() => {
    let t = 60;
    const id = setInterval(() => {
      t += 1;
      setSeries((s) => [...s.slice(1), base + amp * Math.sin(t / 6) + (amp / 3) * Math.sin(t / 2.3)]);
    }, 1000);
    return () => clearInterval(id);
  }, [base, amp]);
  return series;
}

export function DataGallery() {
  const plainLanguage = useSettings((s) => s.plainLanguage);
  const cpu = useMockSeries(38, 22);
  const mem = useMockSeries(8.2, 0.6);
  const latest = (s: number[]) => s[s.length - 1] ?? 0;

  return (
    <>
      <GallerySection title="MetricCard (value · not supported · permission · error)">
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
          <MetricCard label="CPU" reading={value(latest(cpu))} unit="%" history={cpu} historyMax={100} subline="8 cores · 2.9 GHz" />
          <MetricCard
            label="Memory"
            reading={value(latest(mem))}
            unit="GB"
            history={mem}
            historyMax={16}
            tone="ok"
            subline="of 16 GB · 2.1 GB cached"
          />
          <MetricCard label="Temperature" reading={{ kind: "notSupported", data: { reason: "No sensor driver exposes this reading" } }} unit="°C" />
          <MetricCard label="Battery" reading={{ kind: "permissionRequired" }} unit="%" />
        </div>
      </GallerySection>
      <GallerySection title="HealthRing">
        <div className="flex flex-wrap items-center gap-10">
          <HealthRing segments={mockSegments} overall="critical" />
          <HealthRing segments={mockSegments.map((s) => ({ ...s, grade: "healthy" as const, reasons: [] }))} overall="healthy" />
          <HealthRing segments={mockSegments.map((s) => ({ ...s, grade: null, reasons: [] }))} overall={null} />
        </div>
      </GallerySection>
      <GallerySection title={`FindingCard (plain-language mode ${plainLanguage ? "on" : "off"} — toggle in Settings)`}>
        <div className="grid gap-3">
          {mockFindings.map((f) => (
            <FindingCard key={f.id} finding={f} plainLanguage={plainLanguage} />
          ))}
        </div>
      </GallerySection>
    </>
  );
}
