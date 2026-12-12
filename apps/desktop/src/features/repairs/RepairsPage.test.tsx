import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { RepairOffer } from "../../lib/bindings";
import { guides, offer, plan, result } from "./fixtures";
import { newRun } from "./repairView";

let desktop = true;
const repairOffers = vi.fn<() => Promise<RepairOffer[]>>();
vi.mock("../../lib/ipc", () => ({ inDesktopApp: () => desktop }));
vi.mock("../../lib/bindings", () => ({
  commands: {
    repairOffers: () => repairOffers(),
    repairGuides: () => Promise.resolve(guides),
    repairHistory: () => Promise.resolve([result()]),
    startRepair: vi.fn(() => Promise.resolve(true)),
    answerRepair: vi.fn(() => Promise.resolve(true)),
    cancelRepair: vi.fn(() => Promise.resolve(true)),
  },
}));
vi.mock("@tauri-apps/api/core", () => ({ Channel: class { onmessage: unknown = null; } }));

const { default: RepairsPage } = await import("./RepairsPage");
const { useRepairs } = await import("./repairsStore");

afterEach(() => {
  cleanup();
  repairOffers.mockReset();
  desktop = true;
  useRepairs.setState({ offers: { status: "idle" }, guides: [], history: [], confirming: null, run: null, focus: null, startError: null });
});

describe("RepairsPage", () => {
  it("shows a skeleton while loading, then offers, guides and history", async () => {
    let resolve: (o: RepairOffer[]) => void = () => {};
    repairOffers.mockReturnValue(new Promise((r) => (resolve = r)));
    render(<RepairsPage />);
    expect(screen.getByLabelText("Loading repairs").getAttribute("aria-busy")).toBe("true");
    resolve([offer(), offer({ plan: plan({ id: "cleanup", title: "Clean up temporary system files" }), findingId: null })]);
    expect(await screen.findByRole("region", { name: "For your scan's findings" })).toBeTruthy();
    expect(screen.getByRole("region", { name: "Other repairs" })).toBeTruthy();
    expect(screen.getByText("Restart to finish updates")).toBeTruthy();
    expect(screen.getByText("Fixed and verified")).toBeTruthy();
  });

  it("is empty-but-honest when no finding needs a repair", async () => {
    repairOffers.mockResolvedValue([]);
    render(<RepairsPage />);
    expect(await screen.findByText(/No scan findings need a repair/)).toBeTruthy();
  });

  it("shows an error with a retry", async () => {
    repairOffers.mockRejectedValue(new Error("boom"));
    render(<RepairsPage />);
    expect((await screen.findByRole("alert")).textContent).toContain("boom");
    repairOffers.mockResolvedValue([]);
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByText(/No scan findings need a repair/)).toBeTruthy();
  });

  it("marks partial availability: unavailable repairs say why, declined ones need administrator", async () => {
    repairOffers.mockResolvedValue([
      offer({ unavailable: "WLAN AutoConfig isn't installed on this PC." }),
      offer({ plan: plan({ id: "cleanup", title: "Clean up temporary system files" }), findingId: null, requiresAdmin: true }),
    ]);
    render(<RepairsPage />);
    expect(await screen.findByText(/Unavailable: WLAN AutoConfig isn't installed/)).toBeTruthy();
    expect(screen.getByText("Requires administrator")).toBeTruthy();
    const unavailable = screen.getByRole("region", { name: "For your scan's findings" });
    expect((within(unavailable).getByRole("button", { name: /Review fix/ }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("opens the ConfirmSheet, then shows the run and its before/after outcome", async () => {
    repairOffers.mockResolvedValue([offer()]);
    render(<RepairsPage />);
    fireEvent.click(await screen.findByRole("button", { name: "Review fix" }));
    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Start WLAN AutoConfig" })).toBeTruthy();

    const run = { ...newRun(offer()), phase: "finished" as const, result: result() };
    useRepairs.setState({ confirming: null, run });
    const [outcome] = await screen.findAllByRole("group", { name: "Outcome" });
    if (!outcome) throw new Error("no outcome card");
    const before = within(outcome).getByRole("region", { name: "Before" });
    const after = within(outcome).getByRole("region", { name: "After" });
    expect(before.textContent).toContain("Stopped");
    expect(after.textContent).toContain("Running");
  });

  it("explains that repairs need the app in a browser preview", () => {
    desktop = false;
    render(<RepairsPage />);
    expect(screen.getByText("Repairs run in the FixPoint app, not in a browser preview.")).toBeTruthy();
  });
});
