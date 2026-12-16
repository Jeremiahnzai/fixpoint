import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";

vi.mock("../../lib/ipc", () => ({ inDesktopApp: () => true }));
vi.mock("../../lib/bindings", () => ({ commands: {} }));

const { NetworkSettings } = await import("./NetworkSettings");
const { useSettings, DEFAULT_LATENCY_HOST } = await import("../../app/stores/settings");
const initial = useSettings.getState().internetLatency;

afterEach(() => {
  cleanup();
  useSettings.setState({ internetLatency: initial });
});

describe("Settings → Network: internet latency", () => {
  it("is off by default and pings 1.1.1.1 unless changed", () => {
    expect(initial).toEqual({ enabled: false, host: DEFAULT_LATENCY_HOST });
    expect(DEFAULT_LATENCY_HOST).toBe("1.1.1.1");
    render(<NetworkSettings />);
    expect(screen.getByRole("switch", { name: "Test internet latency" }).getAttribute("aria-checked")).toBe("false");
    expect((screen.getByLabelText("Internet latency host") as HTMLInputElement).value).toBe("1.1.1.1");
  });

  it("saves a valid host on Enter and refuses an invalid one", () => {
    render(<NetworkSettings />);
    const input = screen.getByLabelText("Internet latency host");
    fireEvent.change(input, { target: { value: "-c 9 evil" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(input.getAttribute("aria-invalid")).toBe("true");
    expect(useSettings.getState().internetLatency.host).toBe("1.1.1.1");

    fireEvent.change(input, { target: { value: " dns.quad9.net " } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(useSettings.getState().internetLatency.host).toBe("dns.quad9.net");

    fireEvent.click(screen.getByRole("button", { name: "Reset to 1.1.1.1" }));
    expect(useSettings.getState().internetLatency.host).toBe("1.1.1.1");
    expect((input as HTMLInputElement).value).toBe("1.1.1.1");
  });
});
