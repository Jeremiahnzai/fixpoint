import { Component, useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import { createRoot, events, extend, type ReconcilerRoot, type RenderProps } from "@react-three/fiber";
import { Group, Mesh, Sprite } from "three";
import { Minus, Pause, Play, Plus, RotateCcw, RotateCw, Scan } from "lucide-react";
import type { WifiNetwork } from "../../../lib/bindings";
import { cx } from "../../../lib/cx";
import { Tooltip } from "../../../components/ui/Tooltip";
import { RING_DBM, clockwise, labelKeys, layoutMarkers, networkLinks, radiusFor, step } from "../radarLayout";
import { useWifi } from "../wifiStore";
import { apSummary, displayName, signalText } from "../wifiView";
import { readPalette, type RadarPalette } from "./palette";
import { HOME, Scene, type LabelSlot, type SceneHandle } from "./Scene";
import { WORLD_R, markerWorld } from "./sceneMath";

// Only what the scene's JSX uses: registering all of three.js would ship all of it.
extend({ Group, Mesh, Sprite });

interface Radar3DProps {
  networks: readonly WifiNetwork[];
  namesHidden: boolean;
  filtered: boolean;
  describedBy?: string;
  /** Reduce motion (3D asked for anyway): no sweep, no auto-rotation. */
  still: boolean;
  /** 3D couldn't start or stopped working. */
  onFail: () => void;
}

/** Shown and on screen: the scene draws nothing otherwise. */
function useOnScreen(el: RefObject<HTMLElement | null>): boolean {
  const [shown, setShown] = useState(true);
  const [pageVisible, setPageVisible] = useState(() => typeof document === "undefined" || !document.hidden);
  useEffect(() => {
    const node = el.current;
    const vis = () => setPageVisible(!document.hidden);
    document.addEventListener("visibilitychange", vis);
    const io = typeof IntersectionObserver !== "undefined" && node ? new IntersectionObserver(([e]) => setShown(e?.isIntersecting ?? true)) : null;
    if (io && node) io.observe(node);
    return () => {
      document.removeEventListener("visibilitychange", vis);
      io?.disconnect();
    };
  }, [el]);
  return shown && pageVisible;
}

/** `<html data-ambient>` (src/app/ambient.ts): off while the window is unfocused or idle. */
function useAmbient(): boolean {
  const read = () => typeof document === "undefined" || document.documentElement.dataset.ambient !== "off";
  const [on, setOn] = useState(read);
  useEffect(() => {
    const mo = new MutationObserver(() => setOn(read()));
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ["data-ambient"] });
    return () => mo.disconnect();
  }, []);
  return on;
}

/** The theme's colours, read again when the theme changes. */
function usePalette(el: RefObject<HTMLElement | null>): RadarPalette | null {
  const [palette, setPalette] = useState<RadarPalette | null>(null);
  useLayoutEffect(() => {
    const node = el.current;
    if (!node) return;
    const update = () => setPalette(readPalette(node));
    update();
    const mo = new MutationObserver(update);
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "class", "style"] });
    return () => mo.disconnect();
  }, [el]);
  return palette;
}

/** An error inside the 3D scene ends 3D for the session (the 2D radar takes over). */
class SceneBoundary extends Component<{ onFail: () => void; children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  componentDidCatch() {
    this.props.onFail();
  }
  render() {
    return this.state.failed ? null : this.props.children;
  }
}

/**
 * The 3D radar (§3): React Three Fiber on a canvas, with HTML for every word (labels, the camera
 * buttons) and a hidden button per access point for keyboards and screen readers. The same rules as
 * 2D: distance from the centre is signal in dBm, the angle only comes from the address.
 */
export default function Radar3D({ networks, namesHidden, filtered, describedBy, still, onFail }: Radar3DProps) {
  const host = useRef<HTMLDivElement>(null);
  const root = useRef<ReconcilerRoot<HTMLCanvasElement> | null>(null);
  const labels = useRef(new Map<string, LabelSlot>());
  const handle = useRef<SceneHandle | null>(null);
  const buttons = useRef(new Map<string, HTMLButtonElement>());
  const failRef = useRef(onFail);
  const [ready, setReady] = useState(false);
  // Off to start: a still picture is easier to read, and costs about half the CPU (labels hold still).
  const [autoRotate, setAutoRotate] = useState(false);
  const [focusKey, setFocusKey] = useState<string | null>(null);

  const markers = useMemo(() => layoutMarkers(networks), [networks]);
  const links = useMemo(() => networkLinks(markers), [markers]);
  const names = useMemo(() => new Map(networks.map((n) => [n.key, displayName(n.ssid, n.hidden, namesHidden).text])), [networks, namesHidden]);
  const hovered = useWifi((s) => s.hovered);
  const selected = useWifi((s) => s.selected);
  const setHovered = useWifi((s) => s.setHovered);
  const select = useWifi((s) => s.select);
  const visible = useOnScreen(host);
  const ambient = useAmbient();
  const palette = usePalette(host);

  useEffect(() => {
    failRef.current = onFail;
  });

  // The R3F root lives as long as this component; its size follows the box. Each root gets a canvas
  // of its own: R3F frees a root's renderer a moment after unmounting, so one must never be reused.
  useLayoutEffect(() => {
    const box = host.current;
    if (!box) return;
    const el = document.createElement("canvas");
    el.setAttribute("aria-hidden", "true");
    el.className = "absolute inset-0 size-full touch-none";
    box.prepend(el);
    const r = createRoot(el);
    let alive = true;
    const config = (): RenderProps<HTMLCanvasElement> => ({
      events,
      frameloop: "never",
      dpr: [1, 1.5],
      size: { width: box.clientWidth, height: box.clientHeight, top: 0, left: 0 },
      gl: { antialias: true, alpha: true, powerPreference: "high-performance" },
      camera: { fov: 36, near: 0.1, far: 200, position: HOME },
      onCreated: (state) => {
        state.gl.setClearColor(0x000000, 0);
        state.gl.domElement.addEventListener("webglcontextlost", (e) => {
          e.preventDefault();
          // R3F drops the context itself after unmounting (leaving the page, Low-resource mode on):
          // that is a normal goodbye, not a failure.
          if (alive) failRef.current();
        });
      },
    });
    r.configure(config()).then(
      () => {
        if (!alive) return;
        root.current = r;
        setReady(true);
      },
      () => alive && failRef.current(),
    );
    const ro = new ResizeObserver(() => {
      if (alive) void r.configure(config()).catch(() => {});
    });
    ro.observe(box);
    return () => {
      alive = false;
      ro.disconnect();
      root.current = null;
      r.unmount();
      el.remove();
    };
  }, []);

  const has = (k: string | null): k is string => k != null && markers.some((m) => m.key === k);
  const focused = has(focusKey) ? focusKey : null;
  const tabKey = [focusKey, selected].find(has) ?? clockwise(markers)[0]?.key ?? null;
  const labelled = labelKeys(markers, hovered, selected, focused);

  useEffect(() => {
    if (!ready || !root.current || !palette) return;
    try {
      root.current.render(
        <SceneBoundary onFail={() => failRef.current()}>
          <Scene
            markers={markers}
            links={links}
            palette={palette}
            hovered={hovered}
            selected={selected}
            focused={focused}
            autoRotate={autoRotate}
            visible={visible}
            ambient={ambient}
            still={still}
            labels={labels}
            handle={handle}
            onHover={setHovered}
            onSelect={(key) => select(useWifi.getState().selected === key ? null : key)}
            onTakeover={() => setAutoRotate(false)}
          />
        </SceneBoundary>,
      );
    } catch {
      failRef.current();
    }
  });

  const focus = (key: string | null) => {
    if (!key) return;
    setFocusKey(key);
    buttons.current.get(key)?.focus();
  };
  const onKey = (e: KeyboardEvent, key: string) => {
    const order = clockwise(markers);
    switch (e.key) {
      case "ArrowRight":
      case "ArrowDown":
        focus(step(markers, key, 1));
        break;
      case "ArrowLeft":
      case "ArrowUp":
        focus(step(markers, key, -1));
        break;
      case "Home":
        focus(order[0]?.key ?? null);
        break;
      case "End":
        focus(order.at(-1)?.key ?? null);
        break;
      case "Escape":
        if (!selected) return;
        select(null);
        break;
      default:
        return;
    }
    e.preventDefault();
  };
  const live = markers.filter((m) => !m.ap.gone).length;

  return (
    <div ref={host} className="fp-radar fp-radar3d" onPointerLeave={() => setHovered(null)}>
      <div aria-hidden className="fp-radar3d-labels">
        {RING_DBM.map((dbm) => (
          <Slot key={dbm} registry={labels} id={`ring${dbm}`} kind="ring" x={0.15} y={0} z={radiusFor(dbm) * WORLD_R} className="fp-radar3d-ring">
            {`${dbm} dBm`.replace("-", "−")}
          </Slot>
        ))}
        <Slot registry={labels} id="centre" kind="centre" x={0} y={1.05} z={-0.3} className="fp-radar3d-centre">
          This PC
        </Slot>
        {markers
          .filter((m) => labelled.has(m.key))
          .map((m) => {
            const [x, y, z] = markerWorld(m);
            const name = names.get(m.networkKey) ?? "";
            return (
              <Slot key={m.key} registry={labels} id={`m:${m.key}`} kind="marker" x={x} y={y + 0.55} z={z} className="fp-radar3d-label">
                <span className={cx("fp-radar3d-label-name", m.ap.ap.hidden && "italic")}>{name.length > 22 ? `${name.slice(0, 21)}…` : name}</span>
                <span className="fp-radar3d-label-value">{signalText(m.ap)}</span>
              </Slot>
            );
          })}
        {markers.length === 0 && <span className="fp-radar3d-empty">{filtered ? "No access points match these filters" : "No access points heard"}</span>}
      </div>
      <div
        role="group"
        aria-label={`3D radar of nearby Wi-Fi: ${live} access point${live === 1 ? "" : "s"}. Closer to the centre means a stronger signal. Use the arrow keys to move between them.`}
        aria-describedby={describedBy}
      >
        {markers.map((m) => (
          <button
            key={m.key}
            ref={(el) => {
              if (el) buttons.current.set(m.key, el);
              else buttons.current.delete(m.key);
            }}
            type="button"
            tabIndex={m.key === tabKey ? 0 : -1}
            aria-label={apSummary(m.ap, names.get(m.networkKey) ?? "")}
            aria-pressed={m.key === selected}
            className="fp-radar3d-marker sr-only"
            onFocus={() => setFocusKey(m.key)}
            onBlur={() => setFocusKey((k) => (k === m.key ? null : k))}
            onClick={() => select(selected === m.key ? null : m.key)}
            onKeyDown={(e) => onKey(e, m.key)}
          />
        ))}
      </div>
      <div role="toolbar" aria-label="3D view" className="fp-radar3d-tools">
        <ToolButton label="Turn left" onClick={() => handle.current?.turn(-30)}>
          <RotateCcw aria-hidden className="size-3.5" />
        </ToolButton>
        <ToolButton label="Turn right" onClick={() => handle.current?.turn(30)}>
          <RotateCw aria-hidden className="size-3.5" />
        </ToolButton>
        <ToolButton label="Zoom in" onClick={() => handle.current?.zoom(0.8)}>
          <Plus aria-hidden className="size-3.5" />
        </ToolButton>
        <ToolButton label="Zoom out" onClick={() => handle.current?.zoom(1.25)}>
          <Minus aria-hidden className="size-3.5" />
        </ToolButton>
        <ToolButton label="Reset view" onClick={() => handle.current?.reset()}>
          <Scan aria-hidden className="size-3.5" />
        </ToolButton>
        {!still && (
          <ToolButton label="Turn slowly" pressed={autoRotate} onClick={() => setAutoRotate((on) => !on)}>
            {autoRotate ? <Pause aria-hidden className="size-3.5" /> : <Play aria-hidden className="size-3.5" />}
          </ToolButton>
        )}
      </div>
    </div>
  );
}

/** A piece of HTML pinned to a point in the scene: the scene moves it there every frame. */
function Slot(props: {
  registry: RefObject<Map<string, LabelSlot>>;
  id: string;
  kind: LabelSlot["kind"];
  x: number;
  y: number;
  z: number;
  className: string;
  children: ReactNode;
}) {
  const { registry, id, kind, x, y, z } = props;
  const el = useRef<HTMLSpanElement>(null);
  const lead = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const node = el.current;
    const map = registry.current;
    if (!node) return;
    map.set(id, { el: node, lead: lead.current ?? undefined, pos: [x, y, z], kind, w: node.offsetWidth, h: node.offsetHeight });
    return () => {
      map.delete(id);
    };
  }, [registry, id, kind, x, y, z]);
  // Its text can change (a new signal reading): the scene keeps labels apart by their size.
  useLayoutEffect(() => {
    const node = el.current;
    const map = registry.current;
    const slot = map.get(id);
    if (node && slot) map.set(id, { ...slot, w: node.offsetWidth, h: node.offsetHeight });
  });
  return (
    <>
      {kind === "marker" && <span ref={lead} className="fp-radar3d-lead" />}
      <span ref={el} className={props.className}>
        {props.children}
      </span>
    </>
  );
}

function ToolButton({ label, pressed, onClick, children }: { label: string; pressed?: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <Tooltip content={label}>
      <button
        type="button"
        aria-label={label}
        aria-pressed={pressed}
        onClick={onClick}
        className="fp-btn fp-glass-btn inline-flex size-7 items-center justify-center rounded-full text-text-muted hover:text-text"
      >
        {children}
      </button>
    </Tooltip>
  );
}
