import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { UninstallMessage } from "../../lib/bindings";
import { inventory, junkReport, NOW_S } from "./fixtures";

const GiB = 1024 ** 3;
let desktop = true;
let free = 4.3 * GiB;
let uninstallSink: { onmessage: (m: UninstallMessage) => void } | null = null;
const startUninstall = vi.fn((_ids: string[], ch: { onmessage: (m: UninstallMessage) => void }) => {
  uninstallSink = ch;
  return Promise.resolve(true);
});
const emptyRecycleBin = vi.fn(() => Promise.resolve({ before: { kind: "value" }, after: { kind: "value" }, freedBytes: 2 * GiB, skippedInUse: 0, notes: [] }));

vi.mock("../../lib/ipc", () => ({ inDesktopApp: () => desktop }));
vi.mock("../../lib/bindings", () => ({
  commands: {
    cleanupApps: () => Promise.resolve({ kind: "value", data: inventory() }),
    cleanupSpace: () => Promise.resolve({ kind: "value", data: { mount: "C:", totalBytes: 237 * GiB, freeBytes: free } }),
    junkReport: () => Promise.resolve(junkReport()),
    scanLargeFiles: () => Promise.resolve(true),
    startUninstall: (ids: string[], ch: { onmessage: (m: UninstallMessage) => void }) => startUninstall(ids, ch),
    answerUninstall: () => Promise.resolve(true),
    cancelUninstall: () => Promise.resolve(true),
    emptyRecycleBin: () => emptyRecycleBin(),
  },
}));
vi.mock("@tauri-apps/api/core", () => ({ Channel: class { onmessage: unknown = null; } }));

const { default: CleanupPage } = await import("./CleanupPage");
const { useApps } = await import("./appsStore");
const { useFiles } = await import("./filesStore");
const { useCleanupTab } = await import("./cleanupNav");

const initialApps = useApps.getState();
const initialFiles = useFiles.getState();

beforeEach(() => {
  vi.spyOn(Date, "now").mockReturnValue(NOW_S * 1000);
  // Count-ups show their final value at once, as with reduced motion.
  window.matchMedia = ((q: string) => ({ matches: q.includes("reduce"), media: q, addEventListener() {}, removeEventListener() {} })) as never;
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  startUninstall.mockClear();
  desktop = true;
  free = 4.3 * GiB;
  useApps.setState(initialApps, true);
  useFiles.setState(initialFiles, true);
  useCleanupTab.setState({ tab: "unused" });
});

describe("CleanupPage", () => {
  it("lists unused apps largest first, keeps protected ones out, and sets apart apps with no record", async () => {
    render(<CleanupPage />);
    const list = await screen.findByRole("list", { name: "Apps not opened in 90 or more days" });
    const names = within(list).getAllByRole("checkbox").map((c) => c.getAttribute("aria-label"));
    expect(names).toEqual(["Select Racer 2 to uninstall", "Select Contoso Studio to uninstall"]);
    expect(screen.queryByText(/Visual C\+\+/)).toBeNull();
    expect(screen.getByText(/Last opened about 5 months ago · from Windows launch history/)).toBeTruthy();
    expect(screen.getByRole("button", { name: /No record of use \(1/ })).toBeTruthy();
    expect(screen.queryByText(/bloatware|junk app/i)).toBeNull();

    fireEvent.click(screen.getByRole("radio", { name: "180+ days" }));
    const longer = await screen.findByRole("list", { name: "Apps not opened in 180 or more days" });
    expect(within(longer).getAllByRole("checkbox")).toHaveLength(1);
  });

  it("disables protected apps with the reason", async () => {
    useCleanupTab.setState({ tab: "all" });
    render(<CleanupPage />);
    const box = await screen.findByRole("checkbox", { name: /HP Hotkey Support can't be uninstalled here: Your Fn keys/ });
    expect((box as HTMLInputElement).disabled).toBe(true);
    expect(screen.getByText("Pre-installed by HP", { exact: false })).toBeTruthy();
  });

  it("reviews, uninstalls one at a time, and reports freed space from a measurement", async () => {
    render(<CleanupPage />);
    fireEvent.click(await screen.findByRole("checkbox", { name: "Select Contoso Studio to uninstall" }));
    const bar = screen.getByRole("region", { name: "Selected apps" });
    expect(bar.textContent).toContain("1 app selected");
    fireEvent.click(within(bar).getByRole("button", { name: /Review uninstall/ }));

    const sheet = await screen.findByRole("dialog");
    expect(within(sheet).getByText("Needs administrator")).toBeTruthy();
    expect(within(sheet).getByText(/Settings and data these apps keep may be removed/)).toBeTruthy();
    fireEvent.click(within(sheet).getByRole("button", { name: "Create restore point & uninstall" }));

    await vi.waitFor(() => expect(startUninstall).toHaveBeenCalled());
    expect(startUninstall.mock.calls[0]?.[0]).toEqual(["d|m|64|{11111111-2222-3333-4444-555555555555}"]);
    free = 6.7 * GiB;
    act(() => {
      uninstallSink?.onmessage({ kind: "restore", state: "created", detail: null });
      uninstallSink?.onmessage({ kind: "app", id: "d|m|64|{11111111-2222-3333-4444-555555555555}", state: "running" });
      uninstallSink?.onmessage({
        kind: "done",
        id: "d|m|64|{11111111-2222-3333-4444-555555555555}",
        outcome: { kind: "removed", restart: false },
        leftovers: [{ path: "C:\\Program Files\\Contoso", bytes: 50 * 1024 ** 2, needsAdmin: true, location: "Program Files" }],
      });
      uninstallSink?.onmessage({ kind: "finished", cancelled: false });
    });
    expect(await screen.findByText("Freed 2.4 GB")).toBeTruthy();
    expect(screen.getByText("Restore point created.")).toBeTruthy();
    expect(screen.getByText("Removed")).toBeTruthy();
    expect(screen.getByRole("checkbox", { name: "Select leftover folder C:\\Program Files\\Contoso" })).toBeTruthy();
    expect((screen.getByRole("checkbox", { name: /leftover/ }) as HTMLInputElement).checked).toBe(false);
  });

  it("asks before emptying the Recycle Bin", async () => {
    useCleanupTab.setState({ tab: "junk" });
    render(<CleanupPage />);
    expect(await screen.findByText("Your temporary files")).toBeTruthy();
    const update = screen.getByText("Windows Update cleanup").closest("label");
    expect((update?.querySelector("input") as HTMLInputElement).checked).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "Empty Recycle Bin" }));
    expect(emptyRecycleBin).not.toHaveBeenCalled();
    const dialog = await screen.findByRole("dialog", { name: "Empty the Recycle Bin?" });
    fireEvent.click(within(dialog).getByRole("button", { name: "Empty permanently" }));
    await vi.waitFor(() => expect(emptyRecycleBin).toHaveBeenCalledTimes(1));
    expect(await screen.findByText("Freed 2.0 GB")).toBeTruthy();
  });

  it("shows honest empty states in the browser preview, never zeros", async () => {
    desktop = false;
    render(<CleanupPage />);
    expect(await screen.findByText(/installed apps can't be listed here/)).toBeTruthy();
    expect(screen.queryByText(/^0 (KB|MB|GB)$/)).toBeNull();
    expect(screen.getAllByText("—").length).toBeGreaterThan(0);
  });
});
