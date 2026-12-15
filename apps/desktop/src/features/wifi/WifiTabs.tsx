import { useState } from "react";
import { SlideTabs } from "../../components/ui/SlideTabs";
import { SignalTab } from "./SignalTab";

type WifiTab = "signal" | "traffic" | "channels";

/**
 * Signal · Traffic · Channels, under the radar (§1). Traffic and Channels come in later steps: they
 * show as "Soon" rather than as empty tabs.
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
          { value: "traffic", label: "Traffic", badge: "Soon", disabled: true, content: null },
          { value: "channels", label: "Channels", badge: "Soon", disabled: true, content: null },
        ]}
      />
    </section>
  );
}
