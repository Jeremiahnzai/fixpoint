import { useState } from "react";
import { SlideTabs } from "../../components/ui/SlideTabs";
import { SignalTab } from "./SignalTab";
import { TrafficTab } from "./TrafficTab";

type WifiTab = "signal" | "traffic" | "channels";

/**
 * Signal · Traffic · Channels, under the radar (§1). Channels comes in a later step: it shows as
 * "Soon" rather than as an empty tab. Only the open tab is mounted, so only it samples or pings.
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
          { value: "channels", label: "Channels", badge: "Soon", disabled: true, content: null },
        ]}
      />
    </section>
  );
}
