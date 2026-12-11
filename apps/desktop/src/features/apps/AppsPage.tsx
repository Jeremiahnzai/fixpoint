import * as Tabs from "@radix-ui/react-tabs";
import { AppWindow } from "lucide-react";
import { NOT_YET } from "../../lib/notYet";
import { Card } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { ScreenTimeOptIn } from "./ScreenTimeOptIn";

const TAB =
  "h-8 rounded-sm px-3 text-sm text-text-muted hover:text-text data-[state=active]:bg-surface-2 data-[state=active]:font-medium data-[state=active]:text-text";

export default function AppsPage() {
  return (
    <Tabs.Root defaultValue="running" className="flex flex-col gap-4">
      <Tabs.List aria-label="Apps views" className="flex gap-1 self-start rounded-md border border-border bg-surface-1 p-1">
        <Tabs.Trigger value="running" className={TAB}>
          Running
        </Tabs.Trigger>
        <Tabs.Trigger value="screen-time" className={TAB}>
          Screen time
        </Tabs.Trigger>
      </Tabs.List>
      <Tabs.Content value="running" className="focus:outline-none">
        <Card title="Running apps">
          <EmptyState icon={AppWindow} message={NOT_YET.processes} />
        </Card>
      </Tabs.Content>
      <Tabs.Content value="screen-time" className="focus:outline-none">
        <ScreenTimeOptIn />
      </Tabs.Content>
    </Tabs.Root>
  );
}
