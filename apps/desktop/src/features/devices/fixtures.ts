import type { Device, DevicesReport, FeatureGraph, GraphNode } from "../../lib/bindings";

export function device(over: Partial<Device> = {}): Device {
  return {
    key: "d0000000000000001",
    name: "Intel(R) Wireless-AC 9560",
    className: "Net",
    group: "network",
    state: { kind: "ok" },
    problemCode: null,
    explanation: "Working.",
    advice: { kind: "noAction" },
    driver: { kind: "value", data: { version: "22.250.1.2", date: "2023-08-01", provider: "Intel" } },
    hardwareId: { kind: "value", data: "PCI\\VEN_8086&DEV_9DF0&…" },
    ...over,
  };
}

const node = (over: Partial<GraphNode>): GraphNode => ({
  layer: "hardware",
  label: "Wi-Fi adapter",
  status: { kind: "ok", detail: "Intel(R) Wireless-AC 9560" },
  deviceKeys: [],
  ...over,
});

/** Wi-Fi with the adapter turned off and the service stopped: the driver node is lowest. */
export function failingWifi(): FeatureGraph {
  return {
    feature: "wifi",
    title: "Wi-Fi",
    nodes: [
      node({ deviceKeys: ["d0000000000000001"] }),
      node({
        layer: "driver",
        label: "Wi-Fi driver",
        status: { kind: "failed", detail: "Intel(R) Wireless-AC 9560: Turned off in Device Manager." },
        deviceKeys: ["d0000000000000001"],
      }),
      node({ layer: "service", label: "System service", status: { kind: "failed", detail: "WLAN AutoConfig isn't running" } }),
      node({ layer: "configuration", label: "Wi-Fi switched on", status: { kind: "unknown", reason: "Can't be read" } }),
      node({ layer: "test", label: "Connected to a network", status: { kind: "unknown", reason: "Not connected" } }),
    ],
    lowestFailed: 1,
    verdict: "failing",
    summary: "Wi-Fi can't work: Intel(R) Wireless-AC 9560: Turned off in Device Manager.",
    advice: { kind: "reEnableDevice" },
    guided: { title: "Check Wi-Fi in 30 seconds", seconds: 30, steps: ["Turn Airplane mode off.", "Connect."] },
  };
}

export function backlight(): FeatureGraph {
  return {
    feature: "keyboardBacklight",
    title: "Keyboard Fn keys and backlight",
    nodes: [
      node({ label: "Keyboard", status: { kind: "ok", detail: "Standard PS/2 Keyboard" } }),
      node({ layer: "configuration", label: "Fn keys and backlight", status: { kind: "unknown", reason: "Run by firmware" } }),
    ],
    lowestFailed: null,
    verdict: "unverified",
    summary: "Nothing FixPoint can check is wrong. The rest needs a quick check by you.",
    advice: { kind: "followGuidedCheck" },
    guided: { title: "Check the Fn keys", seconds: 30, steps: ["Press the backlight key."] },
  };
}

export function devicesReport(over: Partial<DevicesReport> = {}): DevicesReport {
  return {
    devices: {
      kind: "value",
      data: [
        device({ state: { kind: "disabled" }, problemCode: 22, explanation: "Turned off in Device Manager.", advice: { kind: "reEnableDevice" } }),
        device({ key: "d0000000000000002", name: "Realtek Audio", className: "MEDIA", group: "audio" }),
        device({
          key: "d0000000000000003",
          name: "Integrated Camera",
          className: "Camera",
          group: "camera",
          state: { kind: "driverError", code: 10 },
          problemCode: 10,
          advice: { kind: "reinstallDriver" },
        }),
      ],
    },
    features: [failingWifi(), backlight()],
    collectedUnixMs: 1,
    ...over,
  };
}
