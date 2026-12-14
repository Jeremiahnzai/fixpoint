import { useId } from "react";
import { Info, LoaderCircle } from "lucide-react";
import type { WifiNetwork } from "../../lib/bindings";
import { Tooltip } from "../../components/ui/Tooltip";
import { Radar2D } from "./Radar2D";
import { QUALITY } from "./wifiView";

/** R3: shown under the radar at all times, word for word. */
export const RADAR_CAPTION =
  "Closer to the centre = stronger signal. Positions around the circle are for readability. Wi-Fi can't tell where a router physically is.";

const CAPTION_MORE =
  "Distance from the centre is how strongly this PC hears each access point, in dBm: −40 is very strong, −90 is barely there. Walls, floors and a router's own power change it, so a weak signal doesn't always mean far away. The angle comes from each access point's address, so it stays put between scans.";

/** The radar, its legend and the caption that says what it does and doesn't show. */
export function RadarCard({ networks, namesHidden, filtered, scanning }: { networks: readonly WifiNetwork[]; namesHidden: boolean; filtered: boolean; scanning: boolean }) {
  const captionId = useId();
  const count = networks.reduce((n, net) => n + net.aps.filter((a) => !a.gone).length, 0);
  return (
    <section aria-labelledby="wifi-radar-title" className="fp-card fp-radar-card flex min-w-0 flex-col gap-3 p-4">
      <header className="flex flex-wrap items-center justify-between gap-2">
        <h2 id="wifi-radar-title" className="text-base font-semibold tracking-tight text-text">
          Radar{" "}
          <span className="text-sm font-normal text-text-muted tabular-nums">
            {count} access point{count === 1 ? "" : "s"}
          </span>
        </h2>
        {scanning && (
          <span role="status" className="inline-flex items-center gap-1.5 text-xs text-text-muted">
            <LoaderCircle aria-hidden className="size-3.5 animate-spin" />
            Scanning…
          </span>
        )}
      </header>
      <Radar2D networks={networks} namesHidden={namesHidden} filtered={filtered} describedBy={captionId} />
      <Legend />
      <p className="flex items-start gap-1.5 text-xs text-text-muted">
        <span id={captionId} className="text-pretty">{RADAR_CAPTION}</span>
        <Tooltip content={CAPTION_MORE}>
          <button type="button" aria-label="How to read the radar" className="fp-btn -m-1 shrink-0 rounded-full p-1 text-text-faint hover:text-text">
            <Info aria-hidden className="size-3.5" />
          </button>
        </Tooltip>
      </p>
    </section>
  );
}

function Legend() {
  return (
    <ul aria-label="Legend" className="flex flex-wrap items-center justify-center gap-x-4 gap-y-1.5 text-[11px] text-text-muted">
      {(Object.keys(QUALITY) as (keyof typeof QUALITY)[]).map((q) => (
        <li key={q} className="inline-flex items-center gap-1.5">
          <span aria-hidden className="size-2 rounded-full" style={{ background: QUALITY[q].color }} />
          {QUALITY[q].label}
        </li>
      ))}
      <li className="inline-flex items-center gap-1.5">
        <svg aria-hidden viewBox="0 0 12 12" className="size-3">
          <circle cx="6" cy="6" r="2.4" fill="var(--sig-excellent)" />
          <circle cx="6" cy="6" r="5" fill="none" stroke="var(--radar)" strokeWidth="1.2" />
        </svg>
        Connected
      </li>
      <li className="inline-flex items-center gap-1.5">
        <svg aria-hidden viewBox="0 0 12 12" className="size-3">
          <circle cx="6" cy="6" r="3.6" fill="none" stroke="var(--text-muted)" strokeWidth="1.4" />
        </svg>
        Hidden name
      </li>
      <li className="inline-flex items-center gap-1.5">
        <svg aria-hidden viewBox="0 0 12 12" className="size-3">
          <circle cx="6" cy="6" r="3.6" fill="none" stroke="var(--text-muted)" strokeWidth="1.4" strokeDasharray="1.6 1.4" />
        </svg>
        Not seen recently
      </li>
      <li className="inline-flex items-center gap-1.5">
        <svg aria-hidden viewBox="0 0 16 12" className="h-3 w-4">
          <line x1="1" y1="6" x2="15" y2="6" stroke="var(--radar)" strokeWidth="1.2" strokeDasharray="2 1.6" />
        </svg>
        Same network
      </li>
    </ul>
  );
}
