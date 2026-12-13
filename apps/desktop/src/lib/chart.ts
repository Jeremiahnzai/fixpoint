export type Point = readonly [x: number, y: number];

const f = (n: number) => n.toFixed(2);

/**
 * A smooth SVG path through the points (monotone cubic, Fritsch–Carlson). Unlike a plain spline it
 * never overshoots: the curve stays between neighbouring samples, so it can't draw a peak or a dip
 * that wasn't measured.
 */
export function smoothPath(pts: readonly Point[]): string {
  const n = pts.length;
  if (n < 2) return "";
  const xs = pts.map((p) => p[0]);
  const ys = pts.map((p) => p[1]);
  const X = (i: number) => xs[i] ?? 0;
  const Y = (i: number) => ys[i] ?? 0;
  // Secant slopes, then tangents limited so each segment stays monotone.
  const m = Array.from({ length: n - 1 }, (_, i) => (X(i + 1) === X(i) ? 0 : (Y(i + 1) - Y(i)) / (X(i + 1) - X(i))));
  const M = (i: number) => m[i] ?? 0;
  const t = Array.from({ length: n }, (_, i) => {
    if (i === 0) return M(0);
    if (i === n - 1) return M(n - 2);
    return M(i - 1) * M(i) <= 0 ? 0 : (M(i - 1) + M(i)) / 2;
  });
  for (let i = 0; i < n - 1; i++) {
    if (M(i) === 0) {
      t[i] = 0;
      t[i + 1] = 0;
      continue;
    }
    const a = (t[i] ?? 0) / M(i);
    const b = (t[i + 1] ?? 0) / M(i);
    const s = a * a + b * b;
    if (s > 9) {
      const tau = 3 / Math.sqrt(s);
      t[i] = tau * a * M(i);
      t[i + 1] = tau * b * M(i);
    }
  }
  const T = (i: number) => t[i] ?? 0;
  let d = `M${f(X(0))},${f(Y(0))}`;
  for (let i = 0; i < n - 1; i++) {
    const h = (X(i + 1) - X(i)) / 3;
    d += `C${f(X(i) + h)},${f(Y(i) + T(i) * h)},${f(X(i + 1) - h)},${f(Y(i + 1) - T(i + 1) * h)},${f(X(i + 1))},${f(Y(i + 1))}`;
  }
  return d;
}
