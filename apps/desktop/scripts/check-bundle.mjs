// Measures the initial JS (entry + modulepreloads in dist/index.html) gzipped, and every chunk.
// Fails if the initial bundle exceeds the §8 budget, or Wi-Fi Radar's lazy 3D chunk its own. Writes dist/bundle-size.json for SIZE_REPORT.md.
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { gzipSync } from "node:zlib";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const BUDGET_KB = 250;
/** Wi-Fi Radar's 3D view (three.js + React Three Fiber), loaded only when used (§3). */
const RADAR3D_BUDGET_KB = 220;
const dist = fileURLToPath(new URL("../dist/", import.meta.url));
const html = readFileSync(join(dist, "index.html"), "utf8");

const initial = new Set(
  [...html.matchAll(/(?:src|href)="\/?(assets\/[^"]+\.(?:js|css))"/g)].map((m) => m[1]),
);

const gz = (file) => gzipSync(readFileSync(join(dist, file)), { level: 9 }).length;
const kb = (b) => Math.round((b / 1024) * 10) / 10;

const chunks = readdirSync(join(dist, "assets"))
  .filter((f) => /\.(js|css)$/.test(f))
  .map((f) => ({ file: `assets/${f}`, gzipKb: kb(gz(`assets/${f}`)), initial: initial.has(`assets/${f}`) }))
  .sort((a, b) => b.gzipKb - a.gzipKb);

const initialJs = chunks.filter((c) => c.initial && c.file.endsWith(".js")).reduce((s, c) => s + c.gzipKb, 0);
const initialCss = chunks.filter((c) => c.initial && c.file.endsWith(".css")).reduce((s, c) => s + c.gzipKb, 0);
const devChunk = chunks.some((c) => /DevUi|Gallery|mockData/i.test(c.file));

console.table(chunks);
console.log(`Initial JS (gzip): ${initialJs.toFixed(1)} KB / budget ${BUDGET_KB} KB`);
console.log(`Initial CSS (gzip): ${initialCss.toFixed(1)} KB`);
writeFileSync(join(dist, "bundle-size.json"), JSON.stringify({ initialJsGzipKb: initialJs, initialCssGzipKb: initialCss, chunks }, null, 2));

const radar3d = chunks.find((c) => /\/Radar3D-[^/]+\.js$/.test(c.file));
if (radar3d) console.log(`Wi-Fi Radar 3D chunk (gzip): ${radar3d.gzipKb.toFixed(1)} KB / budget ${RADAR3D_BUDGET_KB} KB`);

let failed = false;
if (!radar3d) {
  console.error("FAIL: the Wi-Fi Radar 3D chunk wasn't found (is it still lazy-loaded?)");
  failed = true;
} else if (radar3d.initial) {
  console.error("FAIL: the Wi-Fi Radar 3D chunk is loaded at startup; it must load only when used");
  failed = true;
} else if (radar3d.gzipKb > RADAR3D_BUDGET_KB) {
  console.error(`FAIL: the Wi-Fi Radar 3D chunk is ${radar3d.gzipKb.toFixed(1)} KB, over ${RADAR3D_BUDGET_KB} KB`);
  failed = true;
}
if (initialJs > BUDGET_KB) {
  console.error(`FAIL: initial JS ${initialJs.toFixed(1)} KB exceeds ${BUDGET_KB} KB`);
  failed = true;
}
if (devChunk) {
  console.error("FAIL: the dev-only UI gallery leaked into the production build");
  failed = true;
}
process.exit(failed ? 1 : 0);
