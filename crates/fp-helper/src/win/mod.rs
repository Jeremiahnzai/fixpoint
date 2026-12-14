//! The actions, Windows only. Each returns the final `Done` event.

mod cleanup;
mod driver;
mod exec;
mod ffi;
mod junk;
mod known;
mod leftover;
mod registry;
mod restore;
mod service;
mod startup;
mod system_files;
mod uninstall;

use fp_model::helper::{HelperEvent, HelperRequest};

use crate::events;

pub(crate) fn done(ok: bool, detail: impl Into<String>, restart: bool) -> HelperEvent {
    HelperEvent::Done { ok, detail: detail.into(), restart }
}

fn network_quick_fix() -> HelperEvent {
    events::step("dns");
    let dns = exec::run_quiet("ipconfig.exe", &["/flushdns"]);
    events::step("renew");
    let renew = exec::run_quiet("ipconfig.exe", &["/renew"]);
    match (dns, renew) {
        (Err(e), _) => done(false, e, false),
        (Ok(0), Ok(0)) => done(true, "DNS cache cleared and network addresses renewed.", false),
        (Ok(0), Ok(code)) => done(
            false,
            format!("DNS cache cleared, but some adapters couldn't renew their address (ipconfig exit code {code}). Disconnected adapters often cause this."),
            false,
        ),
        (Ok(0), Err(e)) => done(false, format!("DNS cache cleared, but addresses couldn't be renewed: {e}"), false),
        (Ok(code), _) => done(false, format!("The DNS cache couldn't be cleared (ipconfig exit code {code})."), false),
    }
}

fn enable_device(instance: &str) -> HelperEvent {
    // Output isn't relayed: it repeats the instance ID, which stays on this machine.
    match exec::run_quiet("pnputil.exe", &["/enable-device", instance]) {
        Ok(0) => done(true, "Windows turned the device on.", false),
        Ok(3010) => done(true, "Windows turned the device on; it finishes after a restart.", true),
        Ok(code) => done(false, format!("Windows couldn't turn the device on (pnputil exit code {code})."), false),
        Err(e) => done(false, e, false),
    }
}

pub fn perform(req: &HelperRequest) -> HelperEvent {
    match req {
        HelperRequest::RestartService { name } => service::restart(name),
        HelperRequest::EnableDevice { instance } => enable_device(instance),
        HelperRequest::CreateRestorePoint { description } => restore::create(description),
        HelperRequest::Cleanup { drive } => cleanup::run(drive),
        HelperRequest::NetworkQuickFix => network_quick_fix(),
        HelperRequest::SystemFiles => system_files::run(),
        HelperRequest::SetStartup { sub, value, enabled, machine } => startup::set(sub, value, *enabled, *machine),
        HelperRequest::DownloadDriver { update_id, instance } => driver::download(update_id, instance),
        HelperRequest::InstallDriver { staging, instance, inf, version } => driver::install(staging, instance, inf, version),
        HelperRequest::RemoveDriver { inf } => driver::remove(inf),
        HelperRequest::UninstallApp { machine, wow64, key } => uninstall::run(*machine, *wow64, key),
        HelperRequest::CleanJunk { drive, kinds } => junk::run(drive, kinds),
        HelperRequest::RecycleLeftovers { paths } => leftover::run(paths),
    }
}
