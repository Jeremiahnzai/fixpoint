import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { candidate, lines, status } from "./driverFixtures";

let desktop = true;
const driversCheck = vi.fn(() => Promise.resolve(true));
vi.mock("../../lib/ipc", () => ({ inDesktopApp: () => desktop }));
vi.mock("@tauri-apps/api/core", () => ({ Channel: class { onmessage: unknown = null; } }));
vi.mock("../../lib/bindings", () => ({ commands: { driversCheck: () => driversCheck() } }));

const { DriverUpdates } = await import("./DriverUpdates");
const { useDrivers } = await import("./driversStore");

const search = (candidates = [candidate()]) => ({ source: { kind: "windowsUpdate" as const }, candidates, unmatched: 1, searchedUnixMs: 1.7e12, durationMs: 33_000 });

afterEach(() => {
  cleanup();
  desktop = true;
  driversCheck.mockClear();
  useDrivers.setState({ status: null, searching: false, searchStartedMs: null, searchError: null, check: null });
});

const searchButton = () => screen.getByRole("button", { name: /^Search Windows Update/ }) as HTMLButtonElement;

describe("DriverUpdates", () => {
  it("can't search while lookups are off, and says where to turn them on", () => {
    useDrivers.setState({ status: status({ lookupsAllowed: false }) });
    render(<DriverUpdates />);
    expect(searchButton().disabled).toBe(true);
    expect(screen.getByRole("note").textContent).toMatch(/Driver lookups are off/);
    expect(screen.getByRole("button", { name: "Open Settings" })).toBeTruthy();
  });

  it("shows why driver updates are unavailable on this OS", () => {
    useDrivers.setState({ status: status({ lookupsAllowed: true, unavailable: "Windows only in this version." }) });
    render(<DriverUpdates />);
    expect(searchButton().disabled).toBe(true);
    expect(screen.getByText("Windows only in this version.")).toBeTruthy();
  });

  it("shows an indeterminate search with no made-up percentage", () => {
    useDrivers.setState({ status: status(), searching: true, searchStartedMs: Date.now() });
    render(<DriverUpdates />);
    expect(screen.getByText("Asking Windows Update")).toBeTruthy();
    expect(screen.queryByText(/%/)).toBeNull();
  });

  it("lists candidates by state; only a found one can be downloaded and only a verified one installed", () => {
    const rejected = candidate({ key: "d2", deviceName: "Contoso Camera", state: { kind: "rejected", check: "packageHash", reason: "contoso.sys doesn't match the signed catalog" }, gate: lines("packageHash") });
    const verified = candidate({ key: "d3", deviceName: "Contoso Audio", state: { kind: "verified" }, gate: lines() });
    useDrivers.setState({ status: status({ last: search([candidate(), rejected, verified]) }) });
    render(<DriverUpdates />);
    expect(screen.getByText(/3 updates for this PC's devices/)).toBeTruthy();
    expect(screen.getAllByRole("button", { name: /^Download & check/ })).toHaveLength(1);
    expect(screen.getAllByRole("button", { name: "Review install in Repair Centre" })).toHaveLength(1);
    expect(screen.getByText(/Rejected: contoso.sys doesn't match/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /^Download & check/ }));
    expect(driversCheck).toHaveBeenCalledTimes(1);
  });

  it("says when there is nothing to update", () => {
    useDrivers.setState({ status: status({ last: search([]) }) });
    render(<DriverUpdates />);
    expect(screen.getByText(/has no driver updates/)).toBeTruthy();
  });
});
