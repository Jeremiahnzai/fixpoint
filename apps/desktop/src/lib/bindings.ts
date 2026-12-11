// @ts-nocheck
/* eslint-disable */
// PLACEHOLDER written by hand in M1 because the Rust toolchain is not installed locally.
// CI regenerates this file from Rust (tauri-specta) and fails if it drifts; the generated
// version replaces this one. Do not edit by hand.

/** user-defined commands **/

export const commands = {
  async appInfo(): Promise<AppInfo> {
    return await TAURI_INVOKE("app_info");
  },
  async startupElapsedMs(): Promise<number | null> {
    return await TAURI_INVOKE("startup_elapsed_ms");
  },
};

/** user-defined types **/

export type ActionKind = "automatic" | "confirm" | "manual";
export type AppInfo = { name: string; version: string; os: Os; arch: string; privilege: PrivilegeMode; build: BuildKind };
export type Availability<T> =
  | { kind: "value"; data: T }
  | { kind: "notSupported"; data: { reason: string } }
  | { kind: "permissionRequired" }
  | { kind: "error"; data: string };
export type BuildKind = "debug" | "release";
export type Capability = { feature: string; platform: Os; level: CapabilityLevel; note: string };
export type CapabilityLevel = "full" | "partial" | "readOnly" | "unsupported";
export type Category = "performance" | "storage" | "memory" | "cpuGpu" | "power" | "driversDevices" | "securityPosture";
export type Check = { id: string; description: string };
export type DeviceState =
  | { kind: "ok" }
  | { kind: "driverMissing" }
  | { kind: "driverError"; code: number }
  | { kind: "disabled" }
  | { kind: "possiblyOutdated" }
  | { kind: "updateAvailable" }
  | { kind: "unableToVerify" }
  | { kind: "possibleHardwareFault" };
export type Evidence = { signal: string; observed: string; threshold: string | null; durationS: number | null; source: string };
export type Finding = {
  id: string;
  category: Category;
  title: string;
  plainSummary: string;
  technicalDetail: string;
  severity: Severity;
  confidence: number;
  priority: number;
  evidence: Evidence[];
  impact: string;
  recommended: RepairPlanId[];
  actionKind: ActionKind;
};
export type Grade = "healthy" | "attention" | "critical";
export type Os = "windows" | "linux" | "macos" | "other";
export type Outcome = "verifiedFixed" | "improved" | "restartRequired" | "failed" | "unableToVerify" | "hardwareOrVendorNeeded";
export type PrivilegeMode = "standardUser" | "readOnly";
export type RepairPlan = {
  id: RepairPlanId;
  title: string;
  risk: Risk;
  needsElevation: boolean;
  prerequisites: Check[];
  steps: Step[];
  sideEffects: string[];
  restart: RestartNeed;
  rollback: RollbackMethod;
  verify: VerificationSpec;
};
export type RepairPlanId = string;
export type RestartNeed = "none" | "recommended" | "required";
export type Risk = "low" | "medium" | "high";
export type RollbackMethod =
  | { kind: "none" }
  | { kind: "restorePoint" }
  | { kind: "reversible"; description: string }
  | { kind: "manual"; instructions: string };
export type Severity = "info" | "low" | "medium" | "high" | "critical";
export type Step = { id: string; title: string; cancelSafe: boolean };
export type VerificationSpec = { diagnosticId: string; expectation: string };

/** tauri-specta globals **/

import { invoke as TAURI_INVOKE } from "@tauri-apps/api/core";
