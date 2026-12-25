import { useEffect, useState } from "react";

/** What the graphics can do, probed once per session. */
export interface GpuProbe {
  /** WebGL 2 (what three.js needs) is available at all. */
  webgl2: boolean;
  /** It is software-only or the browser flags a major performance caveat. */
  weak: boolean;
  /** The renderer's name when the browser gives it, for the explanation. */
  renderer: string | null;
}

/** Why the radar is 2D. */
export type Flat = "lowResource" | "noWebgl" | "weakGpu" | "reducedMotion" | "failed";

export interface RadarChoice {
  view: "3d" | "2d";
  reason: Flat | null;
  /** The person may ask for 3D anyway (not when WebGL is missing or Low-resource mode is on). */
  canForce: boolean;
}

const SOFTWARE = /swiftshader|llvmpipe|softpipe|software|basic render|microsoft basic/i;

let probed: GpuProbe | null = null;

/** Creates (and frees) tiny WebGL contexts once, to see whether 3D will run well. */
export function probeGpu(): GpuProbe {
  if (probed) return probed;
  probed = { webgl2: false, weak: true, renderer: null };
  if (typeof document === "undefined") return probed;
  try {
    const free = (gl: WebGL2RenderingContext | null) => gl?.getExtension("WEBGL_lose_context")?.loseContext();
    const fast = document.createElement("canvas").getContext("webgl2", { failIfMajorPerformanceCaveat: true });
    const gl = fast ?? document.createElement("canvas").getContext("webgl2");
    if (gl) {
      const info = gl.getExtension("WEBGL_debug_renderer_info");
      const renderer = info ? String(gl.getParameter(info.UNMASKED_RENDERER_WEBGL)) : null;
      probed = { webgl2: true, weak: !fast || (renderer != null && SOFTWARE.test(renderer)), renderer };
    }
    free(fast);
    if (gl !== fast) free(gl);
  } catch {
    /* no WebGL: stays 2D */
  }
  return probed;
}

/** Test hook: forget the probe. */
export function resetGpuProbe(value: GpuProbe | null = null) {
  probed = value;
}

/**
 * 3D only when it will run well and is wanted (§3): Low-resource mode, missing WebGL 2, software
 * graphics, Reduce motion and a 3D view that has failed all mean 2D. Software graphics and Reduce
 * motion can be overridden for the session; the 3D view then drops its auto-rotation and sweep for
 * Reduce motion.
 */
export function chooseRadar(o: { lowResource: boolean; gpu: GpuProbe; reducedMotion: boolean; force3d: boolean; failed: boolean }): RadarChoice {
  if (o.lowResource) return { view: "2d", reason: "lowResource", canForce: false };
  if (!o.gpu.webgl2) return { view: "2d", reason: "noWebgl", canForce: false };
  if (o.failed) return { view: "2d", reason: "failed", canForce: false };
  if (o.force3d) return { view: "3d", reason: null, canForce: false };
  if (o.gpu.weak) return { view: "2d", reason: "weakGpu", canForce: true };
  if (o.reducedMotion) return { view: "2d", reason: "reducedMotion", canForce: true };
  return { view: "3d", reason: null, canForce: false };
}

/** One sentence for the 2D note. */
export const FLAT_TEXT: Record<Flat, string> = {
  lowResource: "2D view: Low-resource mode is on.",
  noWebgl: "2D view: 3D graphics (WebGL 2) aren't available here.",
  weakGpu: "2D view: this PC seems to draw graphics in software, so 3D would be slow.",
  reducedMotion: "2D view: Reduce motion is on in your system settings.",
  failed: "2D view: the 3D view stopped working, so FixPoint switched to 2D.",
};

/** Follows the system's Reduce motion setting. */
export function useReducedMotion(): boolean {
  const query = "(prefers-reduced-motion: reduce)";
  const [on, setOn] = useState(() => typeof window !== "undefined" && window.matchMedia?.(query).matches === true);
  useEffect(() => {
    const m = window.matchMedia?.(query);
    if (!m) return;
    const update = () => setOn(m.matches);
    m.addEventListener("change", update);
    return () => m.removeEventListener("change", update);
  }, []);
  return on;
}
