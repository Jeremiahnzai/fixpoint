import type { DriverCandidate, DriverStatus, GateLine, TrustCheck } from "../../lib/bindings";
import { CHECK_ORDER } from "./driverView";

export function lines(fail?: TrustCheck): GateLine[] {
  const failAt = fail ? CHECK_ORDER.indexOf(fail) : -1;
  return CHECK_ORDER.map((check, i) => ({
    check,
    passed: failAt < 0 || i < failAt ? true : i === failAt ? false : null,
    detail: i === failAt ? "contoso.sys doesn't match the signed catalog" : "ok",
  }));
}

export function candidate(over: Partial<DriverCandidate> = {}): DriverCandidate {
  return {
    key: "d0123456789abcdef",
    deviceKey: "k1",
    deviceName: "Contoso Bluetooth",
    title: "Contoso - Bluetooth - 2.0.0.0",
    source: { kind: "windowsUpdate" },
    provider: "Contoso",
    listedVersion: "2.0.0.0",
    listedDate: "2025-01-01",
    installed: { version: "1.2.3.4", date: "2024-05-01", provider: "Contoso" },
    sizeBytes: 60_000,
    state: { kind: "found" },
    gate: [
      { check: "source", passed: true, detail: "Windows Update is an official source" },
      { check: "transport", passed: null, detail: "Checked after the download" },
    ],
    package: null,
    ...over,
  };
}

export function status(over: Partial<DriverStatus> = {}): DriverStatus {
  return {
    lookupsAllowed: true,
    unavailable: null,
    sources: [{ name: "Windows Update", detail: "Microsoft's driver catalogue.", available: true }],
    last: null,
    firmware: null,
    ...over,
  };
}
