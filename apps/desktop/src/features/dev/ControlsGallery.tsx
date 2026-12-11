import { useState } from "react";
import { AlertCircle, ScanSearch } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { CapabilityNote } from "../../components/ui/CapabilityNote";
import { ConfirmSheet } from "../../components/ui/ConfirmSheet";
import { EmptyState, ErrorState } from "../../components/ui/EmptyState";
import { ProgressRow } from "../../components/ui/ProgressRow";
import { RiskTag } from "../../components/ui/RiskTag";
import { Skeleton } from "../../components/ui/Skeleton";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { SwitchField } from "../../components/ui/Switch";
import { GallerySection } from "./DevUiPage";
import { mockPlan } from "./mockData";

export function ControlsGallery() {
  const [sheet, setSheet] = useState(false);
  const [on, setOn] = useState(true);
  return (
    <>
      <GallerySection title="Buttons">
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="primary" icon={ScanSearch}>
            Quick scan
          </Button>
          <Button>Full scan</Button>
          <Button variant="ghost">Cancel</Button>
          <Button size="sm" variant="primary">
            Fix
          </Button>
          <Button disabledReason="Explains why it's disabled">Disabled with reason</Button>
          <Button variant="primary" onClick={() => setSheet(true)}>
            Open ConfirmSheet
          </Button>
        </div>
      </GallerySection>
      <GallerySection title="StatusBadge · RiskTag">
        <div className="flex flex-wrap items-center gap-2">
          <StatusBadge tone="ok" label="Healthy" />
          <StatusBadge tone="warn" label="Attention" />
          <StatusBadge tone="crit" label="Critical" />
          <StatusBadge tone="na" label="Not available" />
          <StatusBadge tone="accent" label="Standard user" />
          <RiskTag risk="low" />
          <RiskTag risk="medium" />
          <RiskTag risk="high" />
        </div>
      </GallerySection>
      <GallerySection title="Switch">
        <div className="max-w-md">
          <SwitchField label="Interactive switch" description="Mock toggle." checked={on} onCheckedChange={setOn} />
          <SwitchField label="Disabled switch" checked={false} disabledReason="Explains why it's disabled" />
        </div>
      </GallerySection>
      <ConfirmSheet
        open={sheet}
        onOpenChange={setSheet}
        plan={mockPlan}
        reason="The Wi-Fi adapter reports problem code 10 and Windows Update offers a newer signed driver. (Mock.)"
        primaryLabel="Create restore point & update driver"
        onConfirm={() => setSheet(false)}
      />
    </>
  );
}

export function FeedbackGallery() {
  return (
    <>
      <GallerySection title="ProgressRow">
        <div className="grid max-w-2xl gap-4">
          <ProgressRow stage="Sampling performance" percent={42} elapsedS={4.2} counter="3 findings so far" />
          <ProgressRow stage="Checking drivers" percent={null} elapsedS={75} />
        </div>
      </GallerySection>
      <GallerySection title="EmptyState · ErrorState · CapabilityNote · Skeleton">
        <div className="grid gap-4 md:grid-cols-2">
          <EmptyState icon={AlertCircle} message="Nothing here yet." action={{ label: "Do the thing", onClick: () => {} }} />
          <ErrorState message="Couldn't read battery information." onRetry={() => {}} />
        </div>
        <CapabilityNote action={<Button size="sm">Show me how</Button>}>
          Keyboard backlight can't be checked automatically on this device. Here's a 30-second manual check.
        </CapabilityNote>
        <div className="flex gap-3">
          <Skeleton className="h-16 flex-1 rounded-lg" />
          <Skeleton className="h-16 flex-1 rounded-lg" />
        </div>
      </GallerySection>
    </>
  );
}
