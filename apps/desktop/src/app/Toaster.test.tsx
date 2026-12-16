import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { Toaster } from "./Toaster";
import { TOAST_MS, toast, useToasts } from "./stores/toasts";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  useToasts.setState({ toasts: [] });
});

describe("Toaster", () => {
  it("announces toasts politely in a labelled region, and closes them on request", () => {
    render(<Toaster />);
    const region = screen.getByRole("region", { name: "Notifications" });
    const live = within(region).getByRole("status");
    expect(live.getAttribute("aria-live")).toBe("polite");
    act(() => {
      toast({ title: "New network nearby: Bakery" });
    });
    expect(within(live).getByText("New network nearby: Bakery")).toBeTruthy();
    fireEvent.click(within(live).getByRole("button", { name: "Dismiss" }));
    expect(within(live).queryByText("New network nearby: Bakery")).toBeNull();
  });

  it("goes away by itself, but not while pointed at", () => {
    vi.useFakeTimers();
    render(<Toaster />);
    act(() => {
      toast({ title: "Connection is weakening", body: "Signal is down to −72 dBm (Fair).", tone: "warn" });
    });
    const item = screen.getByText("Connection is weakening").closest("li") as HTMLElement;
    fireEvent.pointerEnter(item);
    act(() => vi.advanceTimersByTime(TOAST_MS * 2));
    expect(screen.queryByText("Connection is weakening")).toBeTruthy();
    fireEvent.pointerLeave(item);
    act(() => vi.advanceTimersByTime(TOAST_MS));
    expect(screen.queryByText("Connection is weakening")).toBeNull();
  });

  it("keeps at most three", () => {
    for (const n of [1, 2, 3, 4]) toast({ title: `Toast ${n}` });
    expect(useToasts.getState().toasts.map((t) => t.title)).toEqual(["Toast 2", "Toast 3", "Toast 4"]);
  });
});
