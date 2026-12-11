import { NOT_YET } from "../../lib/notYet";
import { Card } from "../../components/ui/Card";
import { SwitchField } from "../../components/ui/Switch";
import { useSettings } from "../../app/stores/settings";
import { AboutSection } from "./AboutSection";
import { ThemePicker } from "./ThemePicker";

export default function SettingsPage() {
  const plainLanguage = useSettings((s) => s.plainLanguage);
  const setPlainLanguage = useSettings((s) => s.setPlainLanguage);

  return (
    <div className="flex max-w-3xl flex-col gap-4">
      <Card title="Appearance">
        <ThemePicker />
        <SwitchField
          label="Plain-language mode"
          description="Shows simple explanations instead of technical detail, and hides internal IDs."
          checked={plainLanguage}
          onCheckedChange={setPlainLanguage}
        />
      </Card>
      <Card title="Screen time">
        <SwitchField
          label="Track foreground app time"
          description="Off by default. Records app names and durations only."
          checked={false}
          disabledReason={NOT_YET.tracking}
        />
      </Card>
      <Card title="Logs">
        <SwitchField
          label="Keep a session log"
          description="Bounded in size, deletable at any time, never uploaded."
          checked={false}
          disabledReason={NOT_YET.logs}
        />
      </Card>
      <Card title="Network">
        <SwitchField
          label="Allow driver lookups"
          description="Only official sources: Windows Update, fwupd/LVFS and your distribution's repositories."
          checked={false}
          disabledReason={NOT_YET.network}
        />
      </Card>
      <AboutSection />
    </div>
  );
}
