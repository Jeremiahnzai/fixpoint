import { Card } from "../../components/ui/Card";
import { SwitchField } from "../../components/ui/Switch";
import { useSettings } from "../../app/stores/settings";
import { AboutSection } from "./AboutSection";
import { ThemePicker } from "./ThemePicker";
import { ScreenTimeSettings } from "../screentime/ScreenTimeSettings";
import { LogsSettings } from "./LogsSettings";
import { NetworkSettings } from "./NetworkSettings";

export default function SettingsPage() {
  const plainLanguage = useSettings((s) => s.plainLanguage);
  const setPlainLanguage = useSettings((s) => s.setPlainLanguage);
  const lowResource = useSettings((s) => s.lowResource);
  const setLowResource = useSettings((s) => s.setLowResource);
  const wifiAlerts = useSettings((s) => s.wifiAlerts);
  const setWifiAlerts = useSettings((s) => s.setWifiAlerts);

  return (
    <div className="fp-stagger mx-auto flex w-full max-w-3xl flex-col gap-4">
      <Card title="Appearance">
        <ThemePicker />
        <SwitchField
          label="Plain-language mode"
          description="Shows simple explanations instead of technical detail, and hides internal IDs."
          checked={plainLanguage}
          onCheckedChange={setPlainLanguage}
        />
        <SwitchField
          label="Low-resource mode"
          description="Wi-Fi Radar uses the flat 2D view instead of the 3D one, and its sweep stays still. For older or battery-powered PCs."
          checked={lowResource}
          onCheckedChange={setLowResource}
        />
      </Card>
      <Card title="Wi-Fi alerts">
        <SwitchField
          label="New networks nearby"
          description="While Wi-Fi Radar is open, a short notice when a network appears that wasn't there before (one per scan at most)."
          checked={wifiAlerts.newNetworks}
          onCheckedChange={(newNetworks) => setWifiAlerts({ newNetworks })}
        />
        <SwitchField
          label="Connection is weakening"
          description="While Wi-Fi Radar is open, a notice when your own signal keeps falling and is already Fair or weaker (at most every 5 minutes)."
          checked={wifiAlerts.weakening}
          onCheckedChange={(weakening) => setWifiAlerts({ weakening })}
        />
      </Card>
      <ScreenTimeSettings />
      <LogsSettings />
      <NetworkSettings />
      <AboutSection />
    </div>
  );
}
