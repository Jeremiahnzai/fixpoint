import { Card } from "../../components/ui/Card";
import { SwitchField } from "../../components/ui/Switch";
import { useSettings } from "../../app/stores/settings";

/** Screen time is opt-in and off by default (H9). */
export function ScreenTimeOptIn({ disabledReason }: { disabledReason?: string }) {
  const setScreenTime = useSettings((s) => s.setScreenTime);
  return (
    <Card title="Screen time is off">
      <div className="flex max-w-2xl flex-col gap-3 text-sm text-text-muted">
        <p>
          When you turn this on, FixPoint records which app is in the foreground and for how long. That's all it
          records.
        </p>
        <ul className="list-disc space-y-1 pl-5">
          <li>Never window titles, web addresses, document names, keystrokes or screenshots.</li>
          <li>Kept in memory by default. Saving a daily summary is a separate choice you can clear at any time.</li>
          <li>Foreground time isn't the same as attention.</li>
        </ul>
        <SwitchField
          label="Track foreground app time"
          checked={false}
          onCheckedChange={(on) => setScreenTime({ enabled: on })}
          disabledReason={disabledReason}
        />
      </div>
    </Card>
  );
}
