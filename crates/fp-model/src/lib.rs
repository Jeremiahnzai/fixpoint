//! Shared FixPoint data model (spec §5).
//!
//! Every type derives `serde` and `specta` so the TypeScript bindings in
//! `apps/desktop/src/lib/bindings.ts` are generated from this one source.

mod availability;
mod cleanup;
mod device;
mod drivers;
mod files;
mod finding;
pub mod helper;
mod live;
mod process;
mod repair;
mod repair_run;
mod scan;
mod system;
pub mod uninstall;
mod usage;
pub mod wifi;

pub use availability::Availability;
pub use cleanup::{
    exit_code_cancelled, exit_code_restart, exit_code_text, AppIconSource, AppInventory, AppKind, AppSize, InstalledApp,
    LastUsed, LastUsedSource, LeftoverFolder, ProtectKind, Protection, QueueState, RestoreState, SizeSource, SourceNote,
    UninstallMessage, UninstallOutcome, UninstallSupport,
};
pub use device::{
    Advice, Device, DeviceGroup, DeviceState, DevicesReport, DriverDetails, FeatureGraph, FeatureId,
    FeatureVerdict, GraphNode, GuidedCheck, NodeLayer, NodeStatus,
};
pub use drivers::{
    CandidateState, DriverCandidate, DriverMessage, DriverSearch, DriverSource, DriverStatus, FirmwareOutcome,
    FirmwareSearch, FirmwareStatus, FirmwareUpdate, GateLine, PackageFacts, SearchOutcome, TrustCheck, TrustedSource,
};
pub use files::{
    CleanMessage, CleanResult, CleanState, DriveSpace, FileKind, JunkCategory, JunkKind, JunkReport, LargeFile,
    LargeScanMessage, RecycleBinInfo, RecycleOutcome, RecycleResult, UserFolder,
};
pub use finding::{ActionKind, Category, Evidence, Finding, Grade, Severity};
pub use live::{
    BatteryHealth, BatteryReading, DeviceInfo, LiveMessage, MemoryReading, MetricsSample,
    NetworkAdapter, NetworkKind, NetworkThroughput, PowerSource, StorageReading,
};
pub use process::{EndOutcome, EndPolicy, ProcessInfo, ProcessKind, ProcessMessage};
pub use repair::{
    Check, Outcome, RepairPlan, RepairPlanId, RestartNeed, Risk, RollbackMethod, Step,
    VerificationSpec,
};
pub use repair_run::{
    LogConfig, LogLine, LogStatus, PlanKind, RepairEnd, RepairGuide, RepairMessage, RepairOffer, RepairPhase,
    RepairResult, StepState,
};
pub use scan::{
    Bottleneck, CategoryResult, CategoryStatus, CheckResult, CheckStatus, ExportOutcome, Redaction,
    ReportFormat, ScanKind, ScanMessage, ScanReport, ScanStage,
};
pub use system::{AppInfo, BuildKind, Capability, CapabilityLevel, Os, PrivilegeMode};
pub use usage::{
    AppUsage, LocalDate, TrackingSupport, UsageConfig, UsageRange, UsageStatus, UsageSummary,
    RETENTION_CHOICES,
};
pub use wifi::{
    AccessPoint, ApChannel, BandSurvey, ChannelAdvice, ChannelLoad, ChannelSpan, ChannelSurvey, Congestion, OtherBand,
    PingResult, PingTarget, SignalQuality, SignalTrend, TrackedAp, WifiBand, WifiLink, WifiLinkState,
    WifiNetwork, WifiProblem, WifiScan,
    WifiSecurity, WifiSignal, WifiStandard, WifiView,
};
