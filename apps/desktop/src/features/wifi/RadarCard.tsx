import { Suspense, lazy, useId } from "react";
import * as S from "@radix-ui/react-switch";
import { Info, LoaderCircle } from "lucide-react";
import type { WifiNetwork } from "../../lib/bindings";
import { Tooltip } from "../../components/ui/Tooltip";
import { useSettings } from "../../app/stores/settings";
import { Radar2D } from "./Radar2D";
import { FLAT_TEXT, chooseRadar, probeGpu, useReducedMotion } from "./radarMode";
import { useWifi } from "./wifiStore";
import { QUALITY } from "./wifiView";

/** three.js and React Three Fiber load only when the 3D view is used. */
const Radar3D = lazy(() => import("./radar3d/Radar3D"));

/** R3: shown under the radar at all times, word for word. */
export const RADAR_CAPTION =
  "Closer to the centre = stronger signal. Positions around the circle are for readability. Wi-Fi can't tell where a router physically is.";

const CAPTION_MORE =
  "Distance from the centre is how strongly this PC hears each access point, in dBm: −40 is very strong, −90 is barely there. Walls, floors and a router's own power change it, so a weak signal doesn't always mean far away. The angle comes from each access point's address, so it stays put between scans.";

/** The radar (3D when it will run well, else 2D), its legend and the caption that says what it shows. */
export function RadarCard({ networks, namesHidden, filtered, scanning }: { networks: readonly WifiNetwork[]; namesHidden: boolean; filtered: boolean; scanning: boolean }) {
  const captionId = useId();
  const lowResource = useSettings((s) => s.lowResource);
  const setLowResource = useSettings((s) => s.setLowResource);
  const force3d = useWifi((s) => s.force3d);
  const setForce3d = useWifi((s) => s.setForce3d);
  const failed = useWifi((s) => s.radar3dFailed);
  const fail3d = useWifi((s) => s.fail3d);
  const reducedMotion = useReducedMotion();
  const choice = chooseRadar({ lowResource, gpu: probeGpu(), reducedMotion, force3d, failed });
  const count = networks.reduce((n, net) => n + net.aps.filter((a) => !a.gone).length, 0);
  const flat = <Radar2D networks={networks} namesHidden={namesHidden} filtered={filtered} describedBy={captionId} still={lowResource} />;

  return (
    <section aria-labelledby="wifi-radar-title" className="fp-card fp-radar-card flex min-w-0 flex-col gap-3 p-4">
      <header className="flex flex-wrap items-center justify-between gap-2">
        <h2 id="wifi-radar-title" className="text-base font-semibold tracking-tight text-text">
          Radar{" "}
          <span className="text-sm font-normal text-text-muted tabular-nums">
            {count} access point{count === 1 ? "" : "s"}
          </span>
        </h2>
        <div className="flex items-center gap-3">
          {scanning && (
            <span role="status" className="inline-flex items-center gap-1.5 text-xs text-text-muted">
              <LoaderCircle aria-hidden className="size-3.5 animate-spin" />
              Scanning…
            </span>
          )}
          <LowResourceSwitch checked={lowResource} onChange={setLowResource} />
        </div>
      </header>
      {choice.reason && (
        <p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-text-muted">
          <span>{FLAT_TEXT[choice.reason]}</span>
          {choice.canForce && (
            <button type="button" onClick={() => setForce3d(true)} className="fp-btn rounded-sm px-1 font-medium text-accent hover:underline">
              Use 3D anyway
            </button>
          )}
        </p>
      )}
      {choice.view === "3d" ? (
        <Suspense fallback={flat}>
          <Radar3D networks={networks} namesHidden={namesHidden} filtered={filtered} describedBy={captionId} still={reducedMotion} onFail={fail3d} />
        </Suspense>
      ) : (
        flat
      )}
      <Legend />
      <p className="flex items-start gap-1.5 text-xs text-text-muted">
        <span id={captionId} className="text-pretty">
          {RADAR_CAPTION}
        </span>
        <Tooltip content={CAPTION_MORE}>
          <button type="button" aria-label="How to read the radar" className="fp-btn -m-1 shrink-0 rounded-full p-1 text-text-faint hover:text-text">
            <Info aria-hidden className="size-3.5" />
          </button>
        </Tooltip>
      </p>
    </section>
  );
}

/** The page's copy of Settings → Low-resource mode. */
function LowResourceSwitch({ checked, onChange }: { checked: boolean; onChange: (on: boolean) => void }) {
  const id = useId();
  return (
    <span className="inline-flex items-center gap-2">
      <label htmlFor={id} className="text-xs text-text-muted">
        Low-resource mode
      </label>
      <S.Root
        id={id}
        checked={checked}
        onCheckedChange={onChange}
        className="fp-switch relative h-5 w-9 shrink-0 rounded-full border border-border bg-surface-2 data-[state=checked]:border-accent data-[state=checked]:bg-accent data-[state=checked]:shadow-glow"
      >
        <S.Thumb className="fp-switch-thumb block size-4 translate-x-0.5 rounded-full bg-text shadow-[0_1px_2px_var(--shadow-color)] transition-quick data-[state=checked]:translate-x-[17px] data-[state=checked]:bg-accent-fg" />
      </S.Root>
    </span>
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
