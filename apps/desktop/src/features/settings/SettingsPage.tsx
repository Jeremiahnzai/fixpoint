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
      </Card>
      <ScreenTimeSettings />
      <LogsSettings />
      <NetworkSettings />
      <AboutSection />
    </div>
  );
}
