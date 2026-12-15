import { describe, expect, it } from "vitest";
import { chooseRadar, probeGpu, resetGpuProbe, type GpuProbe } from "./radarMode";

const good: GpuProbe = { webgl2: true, weak: false, renderer: "ANGLE (Intel UHD Graphics 620, D3D11)" };
const base = { lowResource: false, gpu: good, reducedMotion: false, force3d: false, failed: false };

describe("chooseRadar", () => {
  it("shows 3D when the graphics are up to it and nothing asks otherwise", () => {
    expect(chooseRadar(base)).toEqual({ view: "3d", reason: null, canForce: false });
  });

  it("falls back to 2D for each reason in §3, and says which", () => {
    expect(chooseRadar({ ...base, lowResource: true })).toMatchObject({ view: "2d", reason: "lowResource", canForce: false });
    expect(chooseRadar({ ...base, gpu: { webgl2: false, weak: true, renderer: null } })).toMatchObject({ view: "2d", reason: "noWebgl", canForce: false });
    expect(chooseRadar({ ...base, gpu: { ...good, weak: true } })).toMatchObject({ view: "2d", reason: "weakGpu", canForce: true });
    expect(chooseRadar({ ...base, reducedMotion: true })).toMatchObject({ view: "2d", reason: "reducedMotion", canForce: true });
    expect(chooseRadar({ ...base, failed: true })).toMatchObject({ view: "2d", reason: "failed", canForce: false });
  });

  it("lets the person ask for 3D over software graphics or Reduce motion, never over the rest", () => {
    expect(chooseRadar({ ...base, gpu: { ...good, weak: true }, force3d: true }).view).toBe("3d");
    expect(chooseRadar({ ...base, reducedMotion: true, force3d: true }).view).toBe("3d");
    expect(chooseRadar({ ...base, lowResource: true, force3d: true }).view).toBe("2d");
    expect(chooseRadar({ ...base, failed: true, force3d: true }).view).toBe("2d");
    expect(chooseRadar({ ...base, gpu: { webgl2: false, weak: true, renderer: null }, force3d: true }).view).toBe("2d");
  });
});

describe("probeGpu", () => {
  it("reports no WebGL 2 where there is none (the test DOM), once per session", () => {
    resetGpuProbe();
    const first = probeGpu();
    expect(first.webgl2).toBe(false);
    expect(probeGpu()).toBe(first);
  });
});
