import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { FirmwareUpdate } from "../../lib/bindings";
import { status } from "./driverFixtures";

let desktop = true;
const firmwareSearch = vi.fn(() => Promise.resolve({ kind: "done", search: { updates: [], searchedUnixMs: 1, durationMs: 1 } }));
const driversStatus = vi.fn(() => Promise.resolve(status()));
vi.mock("../../lib/ipc", () => ({ inDesktopApp: () => desktop }));
vi.mock("../../lib/bindings", () => ({ commands: { firmwareSearch: () => firmwareSearch(), driversStatus: () => driversStatus() } }));

const { FirmwareUpdates, urgencyBadge } = await import("./FirmwareUpdates");
const { useDrivers } = await import("./driversStore");

const update = (over: Partial<FirmwareUpdate> = {}): FirmwareUpdate => ({
  device: "System Firmware",
  vendor: "Contoso",
  installedVersion: "1.2",
  version: "1.3",
  summary: "Contoso laptop firmware",
  urgency: "high",
  releaseDate: "2026-11-02",
  remote: "lvfs",
  needsRestart: true,
  ...over,
});

const fw = (over = {}) => ({ firmware: { unavailable: null, last: null, ...over } });
const askButton = () => screen.getByRole("button", { name: /^Ask fwupd/ }) as HTMLButtonElement;

afterEach(() => {
  cleanup();
  desktop = true;
  firmwareSearch.mockClear();
  useDrivers.setState({ status: null, firmwareSearching: false, firmwareStartedMs: null, firmwareError: null });
});

describe("FirmwareUpdates", () => {
  it("isn't shown on an OS without a firmware source", () => {
    useDrivers.setState({ status: status() });
    const { container } = render(<FirmwareUpdates />);
    expect(container.textContent).toBe("");
  });

  it("can't ask while lookups are off, and says where to turn them on", () => {
    useDrivers.setState({ status: status({ lookupsAllowed: false, ...fw() }) });
    render(<FirmwareUpdates />);
    expect(askButton().disabled).toBe(true);
    expect(screen.getByRole("note").textContent).toMatch(/doesn't download or install firmware/);
  });

  it("shows why fwupd can't be asked", () => {
    useDrivers.setState({ status: status(fw({ unavailable: "Firmware updates need fwupd (package fwupd), which isn't installed." })) });
    render(<FirmwareUpdates />);
    expect(askButton().disabled).toBe(true);
    expect(screen.getByRole("note").textContent).toMatch(/which isn.t installed/);
  });

  it("lists updates with versions and urgency, and says how to install them", () => {
    useDrivers.setState({ status: status(fw({ last: { updates: [update(), update({ device: "Receiver", urgency: null, needsRestart: false })], searchedUnixMs: 1, durationMs: 1 } })) });
    render(<FirmwareUpdates />);
    expect(screen.getByText("System Firmware")).toBeTruthy();
    expect(screen.getAllByText(/1\.2 → 1\.3/)[0]?.textContent).toMatch(/needs a restart/);
    expect(screen.getByText("Urgency: high")).toBeTruthy();
    expect(screen.getByText(/FixPoint only lists them/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: /install/i })).toBeNull();
  });

  it("says when fwupd has nothing, and asks fwupd on click", async () => {
    useDrivers.setState({ status: status(fw({ last: { updates: [], searchedUnixMs: 1, durationMs: 1 } })) });
    render(<FirmwareUpdates />);
    expect(screen.getByText(/has no firmware updates/)).toBeTruthy();
    fireEvent.click(askButton());
    expect(firmwareSearch).toHaveBeenCalledTimes(1);
  });

  it("maps urgency to a tone, with unknown values neutral", () => {
    expect(urgencyBadge("critical")?.tone).toBe("crit");
    expect(urgencyBadge("whatever")?.tone).toBe("na");
    expect(urgencyBadge(null)).toBeNull();
  });
});
