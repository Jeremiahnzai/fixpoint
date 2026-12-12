// Measures one platform's installers and installed size, writes size-report-<label>.json,
// appends a table to the GitHub step summary, and fails if an installer is over budget (§8).
//
// Usage: node scripts/size-report.mjs <label> <bundle-dir> <budget-mb>
//   label       e.g. windows-x64, linux-arm64, macos-arm64
//   bundle-dir  the target's release/bundle folder
//
// "Installed size" is what lands on disk: the app files the NSIS installer writes
// (Windows), the .deb's Installed-Size (Linux; the AppImage is a single file), or the
// .app bundle (macOS).

import { execFileSync } from "node:child_process";
import { appendFileSync, existsSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";

const [label, bundleDir, budgetArg] = process.argv.slice(2);
if (!label || !bundleDir) {
  console.error("usage: size-report.mjs <label> <bundle-dir> <budget-mb>");
  process.exit(2);
}
const budgetMb = Number(budgetArg ?? 15);
const MB = 1024 * 1024;

function files(dir, ext) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((n) => n.endsWith(ext))
    .map((n) => join(dir, n));
}

function dirSize(path) {
  const s = statSync(path);
  if (!s.isDirectory()) return s.size;
  return readdirSync(path).reduce((sum, n) => sum + dirSize(join(path, n)), 0);
}

const installers = [
  ...files(join(bundleDir, "nsis"), ".exe"),
  ...files(join(bundleDir, "deb"), ".deb"),
  ...files(join(bundleDir, "appimage"), ".AppImage"),
  ...files(join(bundleDir, "dmg"), ".dmg"),
].map((p) => ({ name: basename(p), bytes: statSync(p).size }));

if (installers.length === 0) {
  console.error(`No installers found under ${bundleDir}`);
  process.exit(1);
}

const installed = [];
const releaseDir = dirname(bundleDir);
for (const exe of ["fixpoint.exe", "fp-helper.exe"]) {
  const p = join(releaseDir, exe);
  if (existsSync(join(bundleDir, "nsis")) && existsSync(p)) {
    installed.push({ name: exe, bytes: statSync(p).size });
  }
}
for (const deb of files(join(bundleDir, "deb"), ".deb")) {
  const kb = Number(execFileSync("dpkg-deb", ["-f", deb, "Installed-Size"], { encoding: "utf8" }).trim());
  installed.push({ name: `${basename(deb)} (installed)`, bytes: kb * 1024 });
}
const macos = join(bundleDir, "macos");
if (existsSync(macos)) {
  for (const app of readdirSync(macos).filter((n) => n.endsWith(".app"))) {
    installed.push({ name: app, bytes: dirSize(join(macos, app)) });
  }
}

const mb = (b) => Math.round((b / MB) * 100) / 100;
const report = {
  label,
  budgetMb,
  installers: installers.map((i) => ({ ...i, mb: mb(i.bytes) })),
  installed: installed.map((i) => ({ ...i, mb: mb(i.bytes) })),
  installedTotalMb: mb(installed.reduce((s, i) => s + i.bytes, 0)),
  runner: `${process.env.RUNNER_OS ?? "local"}-${process.env.RUNNER_ARCH ?? process.arch}`,
  commit: process.env.GITHUB_SHA ?? null,
};
writeFileSync(`size-report-${label}.json`, JSON.stringify(report, null, 2));

const rows = [
  ...report.installers.map((i) => `| Installer ${i.name} | ${i.mb} MB |`),
  ...report.installed.map((i) => `| Installed ${i.name} | ${i.mb} MB |`),
];
const summary = `### ${label} sizes\n| Item | Size |\n|---|---|\n${rows.join("\n")}\n`;
console.log(summary);
if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary);

const over = report.installers.filter((i) => i.mb > budgetMb);
if (over.length > 0) {
  console.error(`Over the ${budgetMb} MB installer budget: ${over.map((i) => `${i.name} ${i.mb} MB`).join(", ")}`);
  process.exit(1);
}
