import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { DevicesReport } from "../../lib/bindings";
import { devicesReport } from "./fixtures";

let desktop = true;
const devicesReportCmd = vi.fn<() => Promise<DevicesReport>>();
vi.mock("../../lib/ipc", () => ({ inDesktopApp: () => desktop }));
vi.mock("../../lib/bindings", () => ({ commands: { devicesReport: () => devicesReportCmd() } }));

const { default: DevicesPage } = await import("./DevicesPage");
const { DriversCard } = await import("../overview/DriversCard");
const { useDevices } = await import("./devicesStore");

afterEach(() => {
  cleanup();
  devicesReportCmd.mockReset();
  desktop = true;
  useDevices.setState({ load: { status: "idle" }, selection: null, problemsOnly: false });
});

describe("DevicesPage", () => {
  it("shows skeletons while loading, then the failing feature's chain", async () => {
    let resolve: (r: DevicesReport) => void = () => {};
    devicesReportCmd.mockReturnValue(new Promise((r) => (resolve = r)));
    render(<DevicesPage />);
    expect(screen.getAllByRole("status", { name: "Loading devices" }).length).toBeGreaterThan(0);

    resolve(devicesReport());
    const chain = await screen.findByRole("list", { name: "What Wi-Fi depends on" });
    const steps = within(chain).getAllByRole("listitem");
    expect(steps).toHaveLength(5);
    // The lowest failed node is marked; the service failure above it isn't.
    const marked = steps.map((li) => li.textContent?.includes("Lowest failure, start here") ?? false);
    expect(marked).toEqual([false, true, false, false, false]);
    expect(screen.getByText(/Turn it back on in Device Manager/)).toBeTruthy();
    expect(screen.getByText(/30-second manual check/)).toBeTruthy();
    expect(devicesReportCmd).toHaveBeenCalledTimes(1);
    // What's shown is highlighted in the list.
    expect(screen.getByRole("button", { name: /^Wi-Fi/ }).getAttribute("aria-current")).toBe("true");
  });

  it("shows a device's driver details and masked hardware ID", async () => {
    devicesReportCmd.mockResolvedValue(devicesReport());
    render(<DevicesPage />);
    fireEvent.click(await screen.findByRole("button", { name: /Integrated Camera/ }));
    expect(screen.getByRole("heading", { name: "Integrated Camera" })).toBeTruthy();
    expect(screen.getAllByText("Driver error (code 10)").length).toBe(2);
    expect(screen.getByText("22.250.1.2")).toBeTruthy();
    expect(screen.getByText(/PCI\\VEN_8086&DEV_9DF0&…/)).toBeTruthy();
  });

  it("can show only devices with problems", async () => {
    devicesReportCmd.mockResolvedValue(devicesReport());
    render(<DevicesPage />);
    await screen.findByRole("list", { name: "Sound" });
    fireEvent.click(screen.getByRole("switch", { name: "Only devices with problems" }));
    expect(screen.queryByRole("list", { name: "Sound" })).toBeNull();
    expect(screen.getByRole("list", { name: "Cameras" })).toBeTruthy();
  });

  it("explains a device list that couldn't be read, and still shows the features", async () => {
    devicesReportCmd.mockResolvedValue(devicesReport({ devices: { kind: "error", data: "access denied" } }));
    render(<DevicesPage />);
    expect(await screen.findByText(/The device list couldn't be read: Couldn't read this value: access denied/)).toBeTruthy();
    expect(screen.getByRole("list", { name: "Features" })).toBeTruthy();
  });

  it("offers a retry when the command fails", async () => {
    devicesReportCmd.mockRejectedValue(new Error("ipc down"));
    render(<DevicesPage />);
    expect(await screen.findByText(/The device list couldn't be read: ipc down/)).toBeTruthy();
    devicesReportCmd.mockResolvedValue(devicesReport());
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("list", { name: "Features" })).toBeTruthy();
  });

  it("says why there's nothing in the browser preview", async () => {
    desktop = false;
    render(<DevicesPage />);
    expect(await screen.findByText(/Only available in the FixPoint app/)).toBeTruthy();
    expect(devicesReportCmd).not.toHaveBeenCalled();
  });

  it("says so when no device reports a problem", async () => {
    devicesReportCmd.mockResolvedValue(devicesReport({ devices: { kind: "value", data: [] }, features: [] }));
    render(<DevicesPage />);
    expect(await screen.findByText("The system listed no devices.")).toBeTruthy();
  });
});

describe("DriversCard", () => {
  it("counts devices by state", async () => {
    devicesReportCmd.mockResolvedValue(devicesReport());
    render(<DriversCard />);
    const list = await screen.findByRole("list", { name: "Devices by state" });
    const rows = within(list).getAllByRole("listitem").map((li) => li.textContent);
    expect(rows).toEqual(["Driver error1", "Turned off1", "Working1"]);
    expect(screen.getByText("1 feature isn't working.")).toBeTruthy();
  });
});
