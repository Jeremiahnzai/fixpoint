/* eslint-disable react-hooks/immutability -- three.js objects (camera, controls, materials, the
   renderer's canvas) are mutable by design: React Three Fiber's way is to change them in effects and
   in useFrame, never by re-rendering. */
import { useEffect, useMemo, useRef, type RefObject } from "react";
import { useFrame, useThree, type ThreeEvent } from "@react-three/fiber";
import {
  AdditiveBlending,
  BoxGeometry,
  BufferAttribute,
  BufferGeometry,
  CanvasTexture,
  CircleGeometry,
  Color,
  DoubleSide,
  Group,
  Line,
  LineBasicMaterial,
  LineDashedMaterial,
  LineSegments,
  Mesh,
  MeshBasicMaterial,
  NormalBlending,
  QuadraticBezierCurve3,
  RingGeometry,
  SRGBColorSpace,
  ShaderMaterial,
  SphereGeometry,
  SpriteMaterial,
  TorusGeometry,
  Vector3,
  type Camera,
  type Material,
  type Object3D,
} from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import type { SignalQuality } from "../../../lib/bindings";
import { RING_DBM, linkBend, radiusFor, type Marker } from "../radarLayout";
import type { RadarPalette, Rgb } from "./palette";
import {
  MARKER_H,
  WORLD_R,
  advanceSweep,
  circlePoints,
  frameRate,
  labelRect,
  liftLabels,
  markerWorld,
  overlaps,
  pingProgress,
  sweepFan,
  toWorld,
  type LabelBox,
  type ScreenRect,
} from "./sceneMath";

const DEG = Math.PI / 180;
const UP = new Vector3(0, 1, 0);
/**
 * The camera looks at a point a little south of "This PC", which centres the disc on screen (its
 * near half looks bigger). It starts south of that, about 30 units away and 52° up.
 */
const TARGET: [number, number, number] = [0, 0, 1.6];
export const HOME: [number, number, number] = [0, 24, 18.7 + TARGET[2]];
const MIN_DIST = 14;
const MAX_DIST = 52;
const OUTER = radiusFor(-90) * WORLD_R;
const FLAT = -Math.PI / 2;

/** Where the host's HTML labels go: the scene moves them to their projected spot each frame. */
export interface LabelSlot {
  el: HTMLElement;
  pos: [number, number, number];
  /**
   * marker: an access point's name, hung above its point and moved up out of others' way.
   * centre: "This PC", likewise hung above its point; marker labels keep off it.
   * ring: a dBm value, its top-left corner at the point; it hides under a marker label.
   */
  kind: "marker" | "centre" | "ring";
  /** A marker label's line down to its marker, drawn under every label. */
  lead?: HTMLElement;
  /** Its size in CSS pixels, measured after each render. */
  w: number;
  h: number;
  /** What was last written, so an unmoved label isn't written again. */
  at?: string;
  lift?: number;
}

const projected = new Vector3();

/**
 * Moves the HTML labels to their points on screen. Behind the camera, a label hides. Marker labels
 * that would cover each other (or "This PC") move up over their marker, with a line down to it; a
 * dBm ring label under a marker label hides. A label is written only when something changed: with
 * the camera still, the sweep redraws the canvas and not the page.
 */
function placeLabels(slots: Map<string, LabelSlot> | null, camera: Camera, size: { width: number; height: number }) {
  if (!slots) return;
  const at = new Map<LabelSlot, { x: number; y: number; shown: boolean }>();
  for (const slot of slots.values()) {
    projected.set(...slot.pos).project(camera);
    at.set(slot, { x: ((projected.x + 1) / 2) * size.width, y: ((1 - projected.y) / 2) * size.height, shown: projected.z <= 1 });
  }
  const boxes: LabelBox[] = [];
  const keepClear: ScreenRect[] = [];
  for (const [id, slot] of slots) {
    const p = at.get(slot);
    if (!p?.shown || slot.kind === "ring") continue;
    const b = { id, x: p.x, y: p.y, w: slot.w, h: slot.h };
    if (slot.kind === "marker") boxes.push(b);
    else keepClear.push(labelRect(b));
  }
  const lifts = liftLabels(boxes, keepClear);
  // Ring labels hide under marker labels and "This PC".
  const covers = [...boxes.map((b) => labelRect(b, lifts.get(b.id))), ...keepClear];
  for (const [id, slot] of slots) {
    const p = at.get(slot);
    if (!p) continue;
    const lift = lifts.get(id) ?? 0;
    let shown = p.shown;
    if (shown && slot.kind === "ring") {
      // Its box as CSS draws it: top-left at the point, plus the small margin.
      const ring = { left: p.x + 3, top: p.y + 1.5, right: p.x + 3 + slot.w, bottom: p.y + 1.5 + slot.h };
      shown = !covers.some((c) => overlaps(ring, c));
    }
    const transform = `translate(${p.x.toFixed(1)}px, ${(p.y - lift).toFixed(1)}px)`;
    if (slot.at !== transform) {
      slot.el.style.transform = transform;
      slot.at = transform;
    }
    const opacity = shown ? "1" : "0";
    if (slot.el.style.opacity !== opacity) slot.el.style.opacity = opacity;
    if (slot.lead) {
      const line = shown ? Math.round(lift) : 0;
      if (slot.lift !== line) {
        slot.lead.style.height = `${line}px`;
        slot.lift = line;
      }
      if (line > 0 && slot.lead.style.transform !== transform) slot.lead.style.transform = transform;
      if (slot.lead.style.opacity !== opacity) slot.lead.style.opacity = opacity;
    }
  }
}

/** Camera moves for the on-screen buttons. */
export interface SceneHandle {
  turn: (deg: number) => void;
  zoom: (factor: number) => void;
  reset: () => void;
}

export interface SceneProps {
  markers: readonly Marker[];
  links: readonly [Marker, Marker][];
  palette: RadarPalette;
  hovered: string | null;
  selected: string | null;
  focused: string | null;
  autoRotate: boolean;
  /** On screen and the window shown. */
  visible: boolean;
  /** Ambient motion is allowed (the window is in use). */
  ambient: boolean;
  /** Reduce motion: no sweep, no auto-rotation, camera moves jump. */
  still: boolean;
  labels: RefObject<Map<string, LabelSlot>>;
  handle: RefObject<SceneHandle | null>;
  onHover: (key: string | null) => void;
  onSelect: (key: string) => void;
  /** The person took the camera: auto-rotation stops. */
  onTakeover: () => void;
}

const srgb = (c: Rgb) => new Color().setRGB(c[0], c[1], c[2], SRGBColorSpace);

/** Disposes every geometry and material under `root` (textures with their materials). */
function disposeTree(root: Object3D) {
  root.traverse((o) => {
    const m = o as Partial<Mesh>;
    m.geometry?.dispose();
    const mats = m.material ? (Array.isArray(m.material) ? m.material : [m.material]) : [];
    for (const mat of mats as Material[]) {
      (mat as Material & { map?: { dispose: () => void } | null }).map?.dispose();
      mat.dispose();
    }
  });
}

/** A soft round spot, white in the middle: tinted per material, for glows and the disc. */
function radialTexture(stops: [number, number][]): CanvasTexture | null {
  const c = document.createElement("canvas");
  c.width = c.height = 128;
  const ctx = c.getContext("2d");
  if (!ctx) return null;
  const g = ctx.createRadialGradient(64, 64, 0, 64, 64, 64);
  for (const [at, alpha] of stops) g.addColorStop(at, `rgba(255,255,255,${alpha})`);
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, 128, 128);
  const t = new CanvasTexture(c);
  t.colorSpace = SRGBColorSpace;
  return t;
}

function line(points: Float32Array, material: LineBasicMaterial | LineDashedMaterial, kind: "strip" | "pairs" = "strip"): Line {
  const geo = new BufferGeometry();
  geo.setAttribute("position", new BufferAttribute(points, 3));
  const l = kind === "pairs" ? new LineSegments(geo, material) : new Line(geo, material);
  if (material instanceof LineDashedMaterial) l.computeLineDistances();
  return l;
}

/** The disc, its dBm rings and axes, and "This PC" in the middle. Static: drawn only when asked. */
function buildGrid(p: RadarPalette): Group {
  const g = new Group();
  const disc = new Mesh(
    new CircleGeometry(OUTER + 0.4, 96),
    new MeshBasicMaterial({
      color: srgb(p.radar),
      map: radialTexture([
        [0, 0.3],
        [0.7, 0.1],
        [1, 0.02],
      ]),
      transparent: true,
      opacity: p.dark ? 0.7 : 0.45,
      depthWrite: false,
    }),
  );
  disc.rotation.x = FLAT;
  disc.renderOrder = -2;
  g.add(disc);

  for (const dbm of RING_DBM) {
    const r = radiusFor(dbm) * WORLD_R;
    const outer = dbm === -90;
    const mat = outer
      ? new LineBasicMaterial({ color: srgb(p.radar), transparent: true, opacity: 0.8 })
      : new LineDashedMaterial({ color: srgb(p.border), dashSize: 0.22, gapSize: 0.28, transparent: true, opacity: 0.9 });
    const ring = line(circlePoints(r, 128, 0.005), mat);
    ring.renderOrder = -1;
    g.add(ring);
  }

  const axes: number[] = [];
  for (const a of [0, 45, 90, 135]) {
    const [x, z] = [Math.sin(a * DEG) * OUTER, -Math.cos(a * DEG) * OUTER];
    axes.push(-x, 0.004, -z, x, 0.004, z);
  }
  g.add(line(new Float32Array(axes), new LineBasicMaterial({ color: srgb(p.border), transparent: true, opacity: 0.45 }), "pairs"));

  // "This PC": a small laptop, its screen lit in the radar colour, on a ring.
  const pc = new Group();
  const base = new Mesh(new BoxGeometry(0.9, 0.05, 0.6), new MeshBasicMaterial({ color: srgb(p.muted) }));
  base.position.y = 0.05;
  const screen = new Mesh(new BoxGeometry(0.9, 0.58, 0.04), new MeshBasicMaterial({ color: srgb(p.radar), transparent: true, opacity: 0.85 }));
  screen.position.set(0, 0.36, -0.3);
  screen.rotation.x = -0.25;
  const halo = new Mesh(new TorusGeometry(1.15, 0.035, 6, 64), new MeshBasicMaterial({ color: srgb(p.radar), transparent: true, opacity: 0.8 }));
  halo.rotation.x = FLAT;
  pc.add(base, screen, halo);
  g.add(pc);
  return g;
}

/** The 40° sweep: a fan that fades from its leading edge, plus the edge itself. */
function buildSweep(p: RadarPalette): Group {
  const g = new Group();
  const { positions, t } = sweepFan(OUTER + 0.2, 32);
  const geo = new BufferGeometry();
  geo.setAttribute("position", new BufferAttribute(positions, 3));
  geo.setAttribute("aT", new BufferAttribute(t, 1));
  // Raw sRGB in, raw out: a ShaderMaterial skips three's colour conversion.
  const fan = new Mesh(
    geo,
    new ShaderMaterial({
      uniforms: { uColor: { value: new Color(...p.radar) }, uOpacity: { value: p.dark ? 0.42 : 0.3 } },
      vertexShader:
        "attribute float aT; varying float vT; void main() { vT = aT; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",
      fragmentShader: "uniform vec3 uColor; uniform float uOpacity; varying float vT; void main() { gl_FragColor = vec4(uColor, vT * vT * uOpacity); }",
      transparent: true,
      depthWrite: false,
      side: DoubleSide,
    }),
  );
  fan.position.y = 0.012;
  g.add(fan);
  const edge = line(new Float32Array([0, 0.014, 0, 0, 0.014, -(OUTER + 0.2)]), new LineBasicMaterial({ color: srgb(p.radar), transparent: true, opacity: 0.9 }));
  g.add(edge);
  return g;
}

/** Materials shared by every marker, per theme. */
function buildKit(p: RadarPalette) {
  const glowMap = radialTexture([
    [0, 0.85],
    [0.25, 0.35],
    [1, 0],
  ]);
  const per = <T,>(make: (c: Rgb) => T) =>
    ({ excellent: make(p.quality.excellent), good: make(p.quality.good), fair: make(p.quality.fair), weak: make(p.quality.weak) }) as Record<SignalQuality, T>;
  return {
    sphere: new SphereGeometry(0.3, 20, 14),
    /** Few lines, so a hidden name reads as hollow rather than as a solid ball. */
    wire: new SphereGeometry(0.3, 8, 6),
    hit: new SphereGeometry(0.75, 8, 6),
    torus: new TorusGeometry(0.62, 0.035, 6, 48),
    ground: new CircleGeometry(0.16, 20),
    ping: new RingGeometry(0.42, 0.52, 40),
    stem: new BufferGeometry().setAttribute("position", new BufferAttribute(new Float32Array([0, -MARKER_H, 0, 0, -0.3, 0]), 3)),
    hitMat: new MeshBasicMaterial({ visible: false }),
    dot: per((c) => new MeshBasicMaterial({ color: srgb(c) })),
    hollow: per((c) => new MeshBasicMaterial({ color: srgb(c), wireframe: true })),
    gone: per((c) => new MeshBasicMaterial({ color: srgb(c), transparent: true, opacity: 0.3, depthWrite: false })),
    glow: per(
      (c) =>
        new SpriteMaterial({
          map: glowMap,
          color: srgb(c),
          transparent: true,
          opacity: p.dark ? 0.9 : 0.55,
          depthWrite: false,
          blending: p.dark ? AdditiveBlending : NormalBlending,
        }),
    ),
    stemMat: per((c) => new LineBasicMaterial({ color: srgb(c), transparent: true, opacity: 0.45 })),
    groundMat: per((c) => new MeshBasicMaterial({ color: srgb(c), transparent: true, opacity: 0.55, depthWrite: false })),
    connected: new MeshBasicMaterial({ color: srgb(p.radar) }),
    selected: new MeshBasicMaterial({ color: srgb(p.text) }),
    focus: new MeshBasicMaterial({ color: srgb(p.radar), transparent: true, opacity: 0.9 }),
    pingColor: per((c) => srgb(c)),
    dispose() {
      glowMap?.dispose();
      for (const v of Object.values(this)) {
        if (v && typeof v === "object" && "dispose" in v && typeof v.dispose === "function") (v as { dispose: () => void }).dispose();
        else if (v && typeof v === "object") for (const inner of Object.values(v)) (inner as { dispose?: () => void }).dispose?.();
      }
    },
  };
}
type Kit = ReturnType<typeof buildKit>;

/** The scene inside the R3F root: everything the 3D radar draws, and when it draws. */
export function Scene(props: SceneProps) {
  const { markers, links, palette, hovered, selected, focused } = props;
  const camera = useThree((s) => s.camera);
  const gl = useThree((s) => s.gl);
  const advance = useThree((s) => s.advance);
  const size = useThree((s) => s.size);
  const controls = useMemo(() => new OrbitControls(camera, gl.domElement), [camera, gl]);
  const live = useRef(props);
  const sweep = useRef(0);
  const fastUntil = useRef(0);
  const goal = useRef<Vector3 | null>(null);
  const kick = useRef<() => void>(() => {});
  const pending = useRef(0);
  const sweepGroup = useRef<Group>(null);

  useEffect(() => {
    live.current = props;
  });

  const grid = useMemo(() => buildGrid(palette), [palette]);
  const sweepObj = useMemo(() => buildSweep(palette), [palette]);
  const kit = useMemo(() => buildKit(palette), [palette]);
  useEffect(() => () => disposeTree(grid), [grid]);
  useEffect(() => () => disposeTree(sweepObj), [sweepObj]);
  useEffect(() => () => kit.dispose(), [kit]);

  const chosen = markers.find((m) => m.key === selected) ?? null;
  const hotNet = markers.find((m) => m.key === hovered)?.networkKey ?? hovered;
  const linkObj = useMemo(() => {
    const g = new Group();
    for (const [a, b] of links) {
      const c = linkBend(a, b);
      const hot = a.networkKey === hotNet || a.networkKey === chosen?.networkKey;
      const curve = new QuadraticBezierCurve3(new Vector3(...markerWorld(a)), new Vector3(...toWorld(c.x, c.y, MARKER_H)), new Vector3(...markerWorld(b)));
      const pts = curve.getPoints(32).flatMap((v) => [v.x, v.y, v.z]);
      g.add(line(new Float32Array(pts), new LineDashedMaterial({ color: srgb(palette.radar), dashSize: 0.3, gapSize: 0.22, transparent: true, opacity: hot ? 0.95 : 0.4 })));
    }
    return g;
  }, [links, palette, hotNet, chosen?.networkKey]);
  useEffect(() => () => disposeTree(linkObj), [linkObj]);

  // The selected access point's ring on the disc (its signal level) and the line out to it.
  const chosenObj = useMemo(() => {
    const g = new Group();
    if (!chosen) return g;
    const mat = new LineDashedMaterial({ color: srgb(palette.radar), dashSize: 0.18, gapSize: 0.24, transparent: true, opacity: 0.85 });
    g.add(line(circlePoints(chosen.r * WORLD_R, 128, 0.02), mat));
    const [x, , z] = toWorld(chosen.x, chosen.y);
    g.add(line(new Float32Array([0, 0.02, 0, x, 0.02, z]), new LineBasicMaterial({ color: srgb(palette.radar), transparent: true, opacity: 0.7 })));
    return g;
  }, [chosen, palette]);
  useEffect(() => () => disposeTree(chosenObj), [chosenObj]);

  // The camera: orbit and zoom, no panning; damping settles a drag.
  useEffect(() => {
    controls.target.set(...TARGET);
    controls.update();
    controls.enablePan = false;
    controls.enableDamping = true;
    controls.dampingFactor = 0.08;
    controls.minDistance = MIN_DIST;
    controls.maxDistance = MAX_DIST;
    controls.minPolarAngle = 0.12;
    controls.maxPolarAngle = 1.3;
    controls.rotateSpeed = 0.6;
    controls.zoomSpeed = 0.8;
    controls.autoRotateSpeed = 0.6;
    let dragging = false;
    const fast = () => {
      fastUntil.current = performance.now() + 900;
      kick.current();
    };
    const start = () => {
      dragging = true;
      goal.current = null;
      live.current.onTakeover();
      fast();
    };
    const change = () => {
      if (dragging) fast();
    };
    const end = () => {
      dragging = false;
      fast();
    };
    controls.addEventListener("start", start);
    controls.addEventListener("change", change);
    controls.addEventListener("end", end);
    return () => {
      controls.removeEventListener("start", start);
      controls.removeEventListener("change", change);
      controls.removeEventListener("end", end);
      controls.dispose();
    };
  }, [controls]);

  // The root runs with frameloop "never": a frame is drawn only here, at most once per display frame.
  const draw = useRef(() => {});
  const requestDraw = useRef(() => {});
  useEffect(() => {
    draw.current = () => advance(performance.now() / 1000);
    requestDraw.current = () => {
      if (pending.current) return;
      pending.current = requestAnimationFrame(() => {
        pending.current = 0;
        draw.current();
      });
    };
    return () => {
      cancelAnimationFrame(pending.current);
      pending.current = 0;
      requestDraw.current = () => {};
    };
  }, [advance]);

  // Frame pacing (§3): 30 fps for the sweep, 60 while the camera moves, nothing when hidden or idle.
  useEffect(() => {
    let raf = 0;
    let timer = 0;
    let running = false;
    let last = 0;
    const loop = () => {
      raf = 0;
      timer = 0;
      const s = live.current;
      const now = performance.now();
      const rate = frameRate({ visible: s.visible, ambient: s.ambient, interacting: now < fastUntil.current || goal.current != null, still: s.still });
      if (rate === 0) {
        running = false;
        return;
      }
      running = true;
      if (rate === 30) requestDraw.current();
      // Animation frames come at the display's rate (120 Hz and more on some screens): 60 is the cap.
      else if (now - last >= 1000 / 60 - 2) {
        last = now;
        cancelAnimationFrame(pending.current);
        pending.current = 0;
        draw.current();
      }
      if (rate === 60) raf = requestAnimationFrame(loop);
      else timer = window.setTimeout(loop, 1000 / 30);
    };
    kick.current = () => {
      if (!running) loop();
      else if (timer && (performance.now() < fastUntil.current || goal.current)) {
        window.clearTimeout(timer);
        loop();
      }
    };
    loop();
    return () => {
      cancelAnimationFrame(raf);
      window.clearTimeout(timer);
      kick.current = () => {};
    };
  }, []);

  // Anything that changes what's drawn asks for a frame (a still scene draws only then), and so does
  // a new size: the canvas is blank after a resize until drawn again.
  useEffect(() => {
    kick.current();
    requestDraw.current();
  });
  useEffect(() => requestDraw.current(), [size]);

  // The buttons' camera moves: a short glide, or a jump under Reduce motion.
  useEffect(() => {
    const move = (to: Vector3) => {
      if (live.current.still) {
        camera.position.copy(to);
        controls.update();
        requestDraw.current();
        return;
      }
      goal.current = to;
      fastUntil.current = performance.now() + 900;
      kick.current();
    };
    props.handle.current = {
      turn: (deg) => {
        live.current.onTakeover();
        const off = camera.position.clone().sub(controls.target).applyAxisAngle(UP, deg * DEG);
        move(controls.target.clone().add(off));
      },
      zoom: (factor) => {
        const off = camera.position.clone().sub(controls.target);
        off.setLength(Math.min(MAX_DIST, Math.max(MIN_DIST, off.length() * factor)));
        move(controls.target.clone().add(off));
      },
      reset: () => {
        controls.target.set(...TARGET);
        move(new Vector3(...HOME));
      },
    };
    return () => {
      props.handle.current = null;
    };
  }, [camera, controls, props.handle]);

  useFrame((state, dt) => {
    const s = live.current;
    const moving = s.visible && s.ambient && !s.still;
    if (moving) sweep.current = advanceSweep(sweep.current, dt);
    if (sweepGroup.current) {
      sweepGroup.current.rotation.y = -sweep.current * DEG;
      sweepGroup.current.visible = !s.still;
    }
    controls.autoRotate = s.autoRotate && moving;
    if (goal.current) {
      camera.position.lerp(goal.current, 1 - Math.exp(-Math.min(dt, 0.1) * 10));
      if (camera.position.distanceTo(goal.current) < 0.02) {
        camera.position.copy(goal.current);
        goal.current = null;
      }
    }
    controls.update(Math.min(dt, 0.1));
    placeLabels(s.labels.current, camera, state.size);
  });

  return (
    <>
      <primitive object={grid} />
      <group ref={sweepGroup}>
        <primitive object={sweepObj} />
      </group>
      <primitive object={linkObj} />
      <primitive object={chosenObj} />
      {markers.map((m) => (
        <MarkerNode
          key={m.key}
          marker={m}
          kit={kit}
          hot={m.key === hovered || m.networkKey === hovered}
          selected={m.key === selected}
          focused={m.key === focused}
          sweep={sweep}
          live={live}
          onHover={props.onHover}
          onSelect={props.onSelect}
        />
      ))}
    </>
  );
}

interface MarkerNodeProps {
  marker: Marker;
  kit: Kit;
  hot: boolean;
  selected: boolean;
  focused: boolean;
  sweep: RefObject<number>;
  live: RefObject<SceneProps>;
  onHover: (key: string | null) => void;
  onSelect: (key: string) => void;
}

/** One access point: a glowing dot on a stem over the spot on the disc that shows its signal. */
function MarkerNode({ marker: m, kit, hot, selected, focused, sweep, live, onHover, onSelect }: MarkerNodeProps) {
  const q = m.ap.ap.signal.quality;
  const gone = m.ap.gone;
  const hollow = m.ap.ap.hidden;
  const connected = m.ap.ap.connected;
  const gl = useThree((s) => s.gl);
  const ping = useRef<Mesh>(null);
  const glow = useRef<Object3D>(null);
  const born = useRef<number | null>(null);
  const pingMat = useMemo(() => new MeshBasicMaterial({ color: kit.pingColor[q], transparent: true, opacity: 0, depthWrite: false, side: DoubleSide }), [kit, q]);
  useEffect(() => () => pingMat.dispose(), [pingMat]);
  const stem = useMemo(() => new Line(kit.stem, kit.stemMat[q]), [kit, q]);

  useFrame((state) => {
    const s = live.current;
    const moving = s ? s.visible && s.ambient && !s.still : false;
    if (ping.current) {
      const p = moving && !gone ? pingProgress(sweep.current ?? 0, m.angle) : null;
      ping.current.visible = p != null;
      if (p != null) {
        ping.current.scale.setScalar(1 + p * 1.6);
        pingMat.opacity = 0.75 * (1 - p);
      }
    }
    // A new access point's glow swells a few times, then settles.
    if (glow.current) {
      const t = state.clock.elapsedTime;
      if (born.current == null) born.current = t;
      const age = t - born.current;
      const pulse = m.ap.isNew && !gone && moving && age < 4.2 ? 1 + 0.6 * Math.sin((age / 1.4) * Math.PI) ** 2 : 1;
      glow.current.scale.setScalar((hot || focused ? 1.7 : 1.3) * pulse);
    }
  });

  const over = (e: ThreeEvent<PointerEvent>) => {
    e.stopPropagation();
    gl.domElement.style.cursor = "pointer";
    onHover(m.key);
  };
  const out = () => {
    gl.domElement.style.cursor = "";
    onHover(null);
  };
  const click = (e: ThreeEvent<MouseEvent>) => {
    e.stopPropagation();
    // A drag that ends over a marker turns the view; it doesn't select.
    if (e.delta > 6) return;
    onSelect(m.key);
  };

  const dotMat = gone ? kit.gone[q] : hollow ? kit.hollow[q] : kit.dot[q];
  const scale = (connected ? 1.25 : 1) * (hot || selected || focused ? 1.35 : 1);
  return (
    <group position={markerWorld(m)}>
      <mesh geometry={kit.hit} material={kit.hitMat} onPointerOver={over} onPointerOut={out} onClick={click} />
      <mesh geometry={hollow && !gone ? kit.wire : kit.sphere} material={dotMat} scale={scale} />
      {!gone && <sprite ref={glow} material={kit.glow[q]} />}
      <primitive object={stem} />
      <mesh geometry={kit.ground} material={kit.groundMat[q]} position={[0, -MARKER_H + 0.01, 0]} rotation-x={FLAT} />
      <mesh ref={ping} geometry={kit.ping} material={pingMat} position={[0, -MARKER_H + 0.02, 0]} rotation-x={FLAT} visible={false} />
      {connected && <mesh geometry={kit.torus} material={kit.connected} rotation-x={FLAT} />}
      {selected && <mesh geometry={kit.torus} material={kit.selected} rotation-x={FLAT} scale={1.35} />}
      {focused && <mesh geometry={kit.torus} material={kit.focus} rotation-x={FLAT} scale={1.75} />}
    </group>
  );
}
