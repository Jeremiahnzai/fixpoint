import { useState } from "react";
import { SlideTabs } from "../../components/ui/SlideTabs";
import { ChannelsTab } from "./ChannelsTab";
import { SignalTab } from "./SignalTab";
import { TrafficTab } from "./TrafficTab";

type WifiTab = "signal" | "traffic" | "channels";

/**
 * Signal · Traffic · Channels, under the radar (§1). Only the open tab is mounted, so only it samples
 * or pings; Channels reads nothing of its own (it shows the last scan).
 */
export function WifiTabs() {
  const [tab, setTab] = useState<WifiTab>("signal");
  return (
    <section aria-label="Connection details" className="fp-wifi-panel p-4">
      <SlideTabs
        label="Connection views"
        className="max-w-md"
        value={tab}
        onChange={setTab}
        tabs={[
          { value: "signal", label: "Signal", content: <SignalTab /> },
          { value: "traffic", label: "Traffic", content: <TrafficTab /> },
          { value: "channels", label: "Channels", content: <ChannelsTab /> },
        ]}
      />
    </section>
  );
}
