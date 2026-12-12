import type {
  Advice,
  Device,
  DeviceGroup,
  DevicesReport,
  DeviceState,
  FeatureGraph,
  FeatureVerdict,
  NodeLayer,
  NodeStatus,
} from "../../lib/bindings";
import { valueOf } from "../../lib/availability";
import type { Tone } from "../../lib/status";
import type { Selection } from "./devicesStore";

type StateKind = DeviceState["kind"];

export const STATE_LABEL: Record<StateKind, string> = {
  ok: "Working",
  driverMissing: "Driver missing",
  driverError: "Driver error",
  disabled: "Turned off",
  possiblyOutdated: "Possibly outdated",
  updateAvailable: "Update available",
  unableToVerify: "Can't verify",
  possibleHardwareFault: "Possible hardware fault",
};

export const STATE_TONE: Record<StateKind, Tone> = {
  ok: "ok",
  driverMissing: "warn",
  driverError: "warn",
  disabled: "na",
  possiblyOutdated: "accent",
  updateAvailable: "accent",
  unableToVerify: "na",
  possibleHardwareFault: "crit",
};

export function stateLabel(s: DeviceState): string {
  return s.kind === "driverError" ? `${STATE_LABEL.driverError} (code ${s.code})` : STATE_LABEL[s.kind];
}

/** States that need the user's attention, in the order the Drivers card lists them. */
export const PROBLEM_STATES: readonly StateKind[] = [
  "possibleHardwareFault",
  "driverError",
  "driverMissing",
  "disabled",
];

export const isProblem = (d: Device): boolean => PROBLEM_STATES.includes(d.state.kind);

export const GROUP_LABEL: Record<DeviceGroup, string> = {
  network: "Network",
  bluetooth: "Bluetooth",
  audio: "Sound",
  camera: "Cameras",
  display: "Display",
  input: "Keyboards, mice and touchpads",
  storage: "Storage",
  usb: "USB",
  power: "Battery and power",
  system: "System devices",
  other: "Other devices",
};

export interface DeviceGroupView {
  group: DeviceGroup;
  label: string;
  devices: Device[];
  problems: number;
}

/** Devices in their groups, keeping the engine's order (grouped, then by name). */
export function groupDevices(devices: readonly Device[], problemsOnly = false): DeviceGroupView[] {
  const out = new Map<DeviceGroup, DeviceGroupView>();
  for (const d of devices) {
    if (problemsOnly && !isProblem(d)) continue;
    let g = out.get(d.group);
    if (!g) {
      g = { group: d.group, label: GROUP_LABEL[d.group], devices: [], problems: 0 };
      out.set(d.group, g);
    }
    g.devices.push(d);
    if (isProblem(d)) g.problems += 1;
  }
  return [...out.values()];
}

/** How many devices are in each state; states with none are left out. */
export function countByState(devices: readonly Device[]): { kind: StateKind; label: string; count: number }[] {
  const counts = new Map<StateKind, number>();
  for (const d of devices) counts.set(d.state.kind, (counts.get(d.state.kind) ?? 0) + 1);
  const order: StateKind[] = [...PROBLEM_STATES, "unableToVerify", "possiblyOutdated", "updateAvailable", "ok"];
  return order.filter((k) => counts.has(k)).map((k) => ({ kind: k, label: STATE_LABEL[k], count: counts.get(k) ?? 0 }));
}

export const VERDICT_LABEL: Record<FeatureVerdict, string> = {
  working: "Working",
  failing: "Not working",
  unverified: "Needs a quick check",
  notPresent: "Not on this PC",
};

export const VERDICT_TONE: Record<FeatureVerdict, Tone> = {
  working: "ok",
  failing: "crit",
  unverified: "na",
  notPresent: "na",
};

export const LAYER_LABEL: Record<NodeLayer, string> = {
  hardware: "Hardware",
  driver: "Driver",
  service: "Service",
  configuration: "Setting",
  test: "Test",
};

export type NodeMark = "ok" | "failed" | "unknown";

export const NODE_MARK: Record<NodeStatus["kind"], NodeMark> = { ok: "ok", failed: "failed", unknown: "unknown" };

export function nodeText(s: NodeStatus): string {
  return s.kind === "unknown" ? s.reason : s.detail;
}

/** One line telling the user what to do. Driver wording only for driver advice. */
export function adviceText(a: Advice): string {
  switch (a.kind) {
    case "noAction":
      return "Nothing needs doing.";
    case "reEnableDevice":
      return "Turn it back on in Device Manager if you didn't turn it off on purpose.";
    case "installDriver":
      return "Install the driver from the PC or device maker.";
    case "reinstallDriver":
      return "Reinstall the driver from the PC or device maker.";
    case "checkHardware":
      return "Reconnect the device or restart the PC. If it keeps happening, have it checked.";
    case "startService":
      return `Start the ${a.service} service.`;
    case "changeSetting":
      return `Change it in ${a.setting}.`;
    case "followGuidedCheck":
      return "Try the short manual check below.";
  }
}

/** Feature graphs that were judged from this device. */
export function featuresUsing(features: readonly FeatureGraph[], key: string): FeatureGraph[] {
  return features.filter((f) => f.nodes.some((n) => n.deviceKeys.includes(key)));
}

/** What to show before the user picks: the first failing feature, else the first problem device. */
export function defaultSelection(r: DevicesReport): Selection {
  const failing = r.features.find((f) => f.verdict === "failing");
  if (failing) return { type: "feature", id: failing.feature };
  const problem = (valueOf(r.devices) ?? []).find(isProblem);
  if (problem) return { type: "device", key: problem.key };
  return r.features[0] ? { type: "feature", id: r.features[0].feature } : null;
}
