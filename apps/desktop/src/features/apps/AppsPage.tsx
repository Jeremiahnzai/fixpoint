import * as Tabs from "@radix-ui/react-tabs";
import { ScreenTimeTab } from "../screentime/ScreenTimeTab";
import { RunningTab } from "./RunningTab";

const TAB = "fp-seg-item h-8 px-3.5 text-sm";

export default function AppsPage() {
  return (
    <Tabs.Root defaultValue="running" className="flex flex-col gap-4">
      <Tabs.List aria-label="Apps views" className="fp-segmented self-start">
        <Tabs.Trigger value="running" className={TAB}>
          Running
        </Tabs.Trigger>
        <Tabs.Trigger value="screen-time" className={TAB}>
          Screen time
        </Tabs.Trigger>
      </Tabs.List>
      <Tabs.Content value="running" className="focus:outline-none">
        <RunningTab />
      </Tabs.Content>
      <Tabs.Content value="screen-time" className="focus:outline-none">
        <ScreenTimeTab />
      </Tabs.Content>
    </Tabs.Root>
  );
}
